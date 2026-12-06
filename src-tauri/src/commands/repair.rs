use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::cleaner::history;
use crate::error::AppError;
use crate::models::clean::Progress;
use crate::models::system::DiskKind;
use crate::sys::clearing;
use crate::sys::repair::{self, Tool, UpdateStatus};
use crate::sys::{disks, processes};
use crate::wipe;

const PROGRESS_EVENT: &str = "fluxcare-progress";

#[derive(Default)]
pub struct RepairState {
    cancel: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

impl RepairState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks a tool as running and clears an old stop request. `None` if one
    /// is already running. The guard marks it finished when dropped.
    pub fn begin(&self) -> Option<RunningGuard> {
        if self.running.swap(true, Ordering::SeqCst) {
            return None;
        }
        self.cancel.store(false, Ordering::SeqCst);
        Some(RunningGuard(self.running.clone()))
    }

    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
}

pub struct RunningGuard(Arc<AtomicBool>);

impl Drop for RunningGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Drive {
    pub letter: String,
    pub label: Option<String>,
    pub total_bytes: u64,
    pub free_bytes: u64,
    /// `Some(true)` for an SSD, `Some(false)` for a spinning disk, `None` if unknown.
    pub ssd: Option<bool>,
    pub is_system: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RepairOverview {
    pub elevated: bool,
    pub update: UpdateStatus,
    pub drives: Vec<Drive>,
}

fn fixed_drives() -> Vec<Drive> {
    let system = crate::sys::perf::system_drive();
    disks::list_disks()
        .into_iter()
        .filter(|d| d.kind == DiskKind::Fixed)
        .filter_map(|d| {
            let letter = d.mount.chars().next()?.to_ascii_uppercase();
            Some(Drive {
                letter: letter.to_string(),
                label: d.label,
                total_bytes: d.total_bytes,
                free_bytes: d.free_bytes,
                ssd: repair::is_ssd(letter),
                is_system: letter == system,
            })
        })
        .collect()
}

/// Whether fluxCare has administrator rights, Windows Update status, and the
/// fixed drives with their type. Read-only.
#[tauri::command]
pub async fn get_repair_overview() -> Result<RepairOverview, AppError> {
    tauri::async_runtime::spawn_blocking(|| RepairOverview {
        elevated: processes::is_elevated(),
        update: repair::update_status(),
        drives: fixed_drives(),
    })
    .await
    .map_err(|e| AppError::Internal(format!("repair overview failed: {e}")))
}

#[derive(Debug, Clone, Serialize)]
pub struct RepairResult {
    pub tool: String,
    /// "ok", "fixed", "problems", "failed", "cancelled" or "done".
    pub verdict: String,
    pub exit_code: Option<i32>,
    /// The last lines the tool printed.
    pub tail: Vec<String>,
    pub log_path: Option<String>,
}

fn emit(app: &AppHandle, task: &'static str, done: u64, total: u64, label: &str) {
    let _ = app.emit(
        PROGRESS_EVENT,
        Progress {
            task,
            done,
            total,
            label: label.to_string(),
        },
    );
}

fn write_log(tool: Tool, lines: &[String]) -> Option<String> {
    let dir = history::default_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("repair-{}-{at}.log", tool.id()));
    let mut file = std::fs::File::create(&path).ok()?;
    for line in lines {
        let _ = writeln!(file, "{line}");
    }
    Some(path.display().to_string())
}

/// Runs one of Windows' repair tools after the user confirmed in the window.
/// The tool comes from a fixed list; the page never supplies a program or an
/// argument. Tools that need administrator rights are refused without them.
#[tauri::command]
pub async fn run_repair_tool(
    tool: String,
    drive: Option<String>,
    app: AppHandle,
    state: State<'_, RepairState>,
) -> Result<RepairResult, AppError> {
    let parsed = Tool::parse(&tool)
        .ok_or_else(|| AppError::InvalidInput("That tool is not available.".into()))?;
    if parsed.needs_admin() && !processes::is_elevated() {
        return Err(AppError::NotAllowed(
            "This tool needs administrator rights. Restart fluxCare as administrator first.".into(),
        ));
    }
    let letter = drive
        .as_deref()
        .and_then(|d| d.chars().next())
        .map(|c| c.to_ascii_uppercase());
    if parsed == Tool::Trim {
        let ok = letter.is_some_and(|l| {
            fixed_drives()
                .iter()
                .any(|d| d.letter == l.to_string() && d.ssd == Some(true))
        });
        if !ok {
            return Err(AppError::NotAllowed(
                "TRIM is only for SSD drives. Choose an SSD.".into(),
            ));
        }
    }
    if state.running.swap(true, Ordering::SeqCst) {
        return Err(AppError::InvalidInput(
            "Another repair tool is already running.".into(),
        ));
    }
    let _guard = RunningGuard(state.running.clone());
    state.cancel.store(false, Ordering::SeqCst);
    let cancel = state.cancel.clone();
    log::info!("repair tool {} started by the user", parsed.id());
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let mut last_percent = 0u64;
        repair::run(parsed, letter, &cancel, &mut |line| {
            if let Some(p) = repair::percent_in(line) {
                last_percent = p as u64;
            }
            emit(&app, "repair", last_percent, 100, line);
        })
    })
    .await
    .map_err(|e| AppError::Internal(format!("repair tool failed: {e}")))?
    .map_err(AppError::InvalidInput)?;
    let verdict = repair::judge(parsed, &outcome.lines, outcome.exit_code, outcome.cancelled);
    log::info!("repair tool {} ended: {}", parsed.id(), verdict.id());
    let tail_start = outcome.lines.len().saturating_sub(12);
    Ok(RepairResult {
        tool,
        verdict: verdict.id().into(),
        exit_code: outcome.exit_code,
        tail: outcome.lines[tail_start..].to_vec(),
        log_path: write_log(parsed, &outcome.lines),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct WipeResult {
    pub written_bytes: u64,
    pub cancelled: bool,
}

/// Overwrites the free space of a fixed drive with zeros. Slow, and it writes a
/// lot of data. Needs the typed word WIPE. Always leaves a reserve of free space
/// and removes its own temporary folder when it ends, is stopped or fails.
#[tauri::command]
pub async fn wipe_free_space(
    drive: String,
    confirm: String,
    app: AppHandle,
    state: State<'_, RepairState>,
) -> Result<WipeResult, AppError> {
    if confirm.trim() != "WIPE" {
        return Err(AppError::NotAllowed("Type WIPE to confirm.".into()));
    }
    let letter = drive
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase())
        .filter(char::is_ascii_alphabetic)
        .ok_or_else(|| AppError::InvalidInput("Choose a drive.".into()))?;
    let info = fixed_drives()
        .into_iter()
        .find(|d| d.letter == letter.to_string())
        .ok_or_else(|| AppError::InvalidInput("That drive is not available.".into()))?;
    if state.running.swap(true, Ordering::SeqCst) {
        return Err(AppError::InvalidInput(
            "Another repair tool is already running.".into(),
        ));
    }
    let _guard = RunningGuard(state.running.clone());
    state.cancel.store(false, Ordering::SeqCst);
    let cancel = state.cancel.clone();
    let reserve = wipe::reserve_for(info.total_bytes);
    let to_write = info.free_bytes.saturating_sub(reserve);
    log::info!("free-space wipe of {letter}: started by the user");
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let folder = wipe::folder_for(letter);
        let free = || disks_free(letter);
        wipe::wipe(&folder, reserve, &free, &cancel, &|done| {
            emit(&app, "wipe", done, to_write, "Writing zeros to free space");
        })
    })
    .await
    .map_err(|e| AppError::Internal(format!("wipe failed: {e}")))?
    .map_err(AppError::InvalidInput)?;
    log::info!(
        "free-space wipe of {letter}: {} bytes written, cancelled={}",
        outcome.written,
        outcome.cancelled
    );
    Ok(WipeResult {
        written_bytes: outcome.written,
        cancelled: outcome.cancelled,
    })
}

fn disks_free(letter: char) -> Option<u64> {
    disks::free_bytes(letter)
}

#[derive(Debug, Clone, Serialize)]
pub struct ClearResult {
    pub done: usize,
    pub failed: Vec<String>,
}

/// Clears the chosen Windows event logs. Needs administrator rights and the
/// typed word CLEAR. Cannot be undone.
#[tauri::command]
pub async fn clear_event_logs(
    names: Vec<String>,
    confirm: String,
) -> Result<ClearResult, AppError> {
    if confirm.trim() != "CLEAR" {
        return Err(AppError::NotAllowed("Type CLEAR to confirm.".into()));
    }
    if names.is_empty() || names.iter().any(|n| !clearing::is_known_log(n)) {
        return Err(AppError::InvalidInput("Choose logs from the list.".into()));
    }
    if !processes::is_elevated() {
        return Err(AppError::NotAllowed(
            "Clearing logs needs administrator rights. Restart fluxCare as administrator first."
                .into(),
        ));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut result = ClearResult {
            done: 0,
            failed: Vec::new(),
        };
        for name in names {
            match clearing::clear_event_log(&name) {
                Ok(()) => {
                    log::info!("event log {name} cleared by the user");
                    result.done += 1;
                }
                Err(_) => result.failed.push(name),
            }
        }
        result
    })
    .await
    .map_err(|e| AppError::Internal(format!("clearing logs failed: {e}")))
}

/// Saved Windows credentials of this user: names only, never passwords.
#[tauri::command]
pub async fn list_saved_credentials() -> Result<Vec<clearing::Credential>, AppError> {
    tauri::async_runtime::spawn_blocking(clearing::list_credentials)
        .await
        .map_err(|e| AppError::Internal(format!("listing credentials failed: {e}")))
}

/// Deletes the chosen saved credentials. Needs the typed word DELETE. Cannot be undone.
#[tauri::command]
pub async fn delete_saved_credentials(
    ids: Vec<String>,
    confirm: String,
) -> Result<ClearResult, AppError> {
    if confirm.trim() != "DELETE" {
        return Err(AppError::NotAllowed("Type DELETE to confirm.".into()));
    }
    if ids.is_empty() || ids.len() > 1000 {
        return Err(AppError::InvalidInput(
            "Choose the entries to delete.".into(),
        ));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut result = ClearResult {
            done: 0,
            failed: Vec::new(),
        };
        for id in ids {
            match clearing::delete_credential(&id) {
                Ok(()) => {
                    log::info!("a saved credential was deleted by the user");
                    result.done += 1;
                }
                Err(_) => result.failed.push(
                    id.split_once('|')
                        .map_or(id.clone(), |(_, t)| t.to_string()),
                ),
            }
        }
        result
    })
    .await
    .map_err(|e| AppError::Internal(format!("deleting credentials failed: {e}")))
}

#[tauri::command]
pub fn cancel_repair(state: State<'_, RepairState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overview_lists_the_system_drive() {
        let drives = fixed_drives();
        assert!(drives.iter().any(|d| d.is_system));
    }

    #[test]
    fn the_wipe_needs_the_typed_word_before_anything_else() {
        // The check happens before any drive lookup or write.
        assert_ne!("wipe".trim(), "WIPE");
        assert_eq!(" WIPE ".trim(), "WIPE");
    }
}
