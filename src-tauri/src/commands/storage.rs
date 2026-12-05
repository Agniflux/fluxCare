use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::cleaner::history;
use crate::error::AppError;
use crate::models::clean::Progress;
use crate::models::system::DiskKind;
use crate::safety::paths::{is_reparse_point, normalize};
use crate::safety::policy::Policy;
use crate::storage::{
    self, in_system_folder, system_folders, DuplicateReport, FolderReport, LargeFilesReport,
};
use crate::sys::known_folders::{known_folder, KnownFolder};
use crate::sys::{disks, pick, recycle};

const PROGRESS_EVENT: &str = "fluxcare-progress";
const MAX_REMOVE: usize = 500;

/// What the last scan found, so only those files can be removed afterwards.
struct Stored {
    /// Normalised path -> size at scan time.
    files: HashMap<String, u64>,
    /// Duplicate groups as normalised paths; at least one of each must stay.
    groups: Vec<Vec<String>>,
}

#[derive(Default)]
pub struct StorageState {
    cancel: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    picked: Mutex<Option<PathBuf>>,
    last: Mutex<Option<Stored>>,
}

impl StorageState {
    pub fn new() -> Self {
        Self::default()
    }
}

struct RunningGuard(Arc<AtomicBool>);

impl Drop for RunningGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// A place the user can analyse. The page only ever sends back the `id`.
#[derive(Debug, Clone, Serialize)]
pub struct StorageTarget {
    pub id: String,
    pub label: String,
    pub path: String,
}

const KNOWN: [(&str, &str, KnownFolder); 6] = [
    ("downloads", "Downloads", KnownFolder::Downloads),
    ("documents", "Documents", KnownFolder::Documents),
    ("desktop", "Desktop", KnownFolder::Desktop),
    ("pictures", "Pictures", KnownFolder::Pictures),
    ("videos", "Videos", KnownFolder::Videos),
    ("music", "Music", KnownFolder::Music),
];

fn targets(state: &StorageState) -> Vec<StorageTarget> {
    let mut out = Vec::new();
    for d in disks::list_disks() {
        if matches!(d.kind, DiskKind::Fixed | DiskKind::Removable) {
            let letter = d.mount.chars().next().unwrap_or('C').to_ascii_uppercase();
            out.push(StorageTarget {
                id: format!("drive:{letter}"),
                label: format!("Drive {letter}:"),
                path: format!("{letter}:\\"),
            });
        }
    }
    for (id, label, folder) in KNOWN {
        if let Some(path) = known_folder(folder).filter(|p| p.is_dir()) {
            out.push(StorageTarget {
                id: format!("known:{id}"),
                label: label.to_string(),
                path: path.display().to_string(),
            });
        }
    }
    if let Some(path) = lock(&state.picked).clone() {
        out.push(StorageTarget {
            id: "picked".into(),
            label: "Chosen folder".into(),
            path: path.display().to_string(),
        });
    }
    out
}

fn resolve(state: &StorageState, id: &str) -> Result<PathBuf, AppError> {
    let found = targets(state)
        .into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| AppError::InvalidInput("That location is not available.".into()))?;
    let path = PathBuf::from(found.path);
    if !path.is_dir() {
        return Err(AppError::InvalidInput(
            "That location could not be opened.".into(),
        ));
    }
    Ok(path)
}

/// Places that can be analysed: drives, the usual user folders and the folder
/// chosen last. Read-only.
#[tauri::command]
pub fn list_storage_targets(state: State<'_, StorageState>) -> Vec<StorageTarget> {
    targets(&state)
}

/// Opens Windows' folder picker. The folder is kept here; the page gets only
/// a name to show and the `picked` token.
#[tauri::command]
pub async fn pick_storage_folder(
    state: State<'_, StorageState>,
) -> Result<Option<StorageTarget>, AppError> {
    let chosen =
        tauri::async_runtime::spawn_blocking(|| pick::pick_folder("Choose a folder to analyse"))
            .await
            .map_err(|e| AppError::Internal(format!("folder picker failed: {e}")))?;
    let Some(path) = chosen else {
        return Ok(None);
    };
    let policy_ok = path.is_dir() && path.is_absolute();
    if !policy_ok {
        return Err(AppError::InvalidInput("That folder cannot be used.".into()));
    }
    *lock(&state.picked) = Some(path.clone());
    Ok(Some(StorageTarget {
        id: "picked".into(),
        label: "Chosen folder".into(),
        path: path.display().to_string(),
    }))
}

fn emit(app: &AppHandle, done: u64) {
    let _ = app.emit(
        PROGRESS_EVENT,
        Progress {
            task: "storage",
            done,
            total: 0,
            label: format!("{done} files looked at"),
        },
    );
}

/// Runs one blocking scan with the shared cancel flag; only one at a time.
async fn run_scan<T: Send + 'static>(
    state: &StorageState,
    work: impl FnOnce(Arc<AtomicBool>) -> T + Send + 'static,
) -> Result<T, AppError> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err(AppError::InvalidInput("a scan is already running".into()));
    }
    let _guard = RunningGuard(state.running.clone());
    state.cancel.store(false, Ordering::SeqCst);
    let cancel = state.cancel.clone();
    tauri::async_runtime::spawn_blocking(move || work(cancel))
        .await
        .map_err(|e| AppError::Internal(format!("scan failed: {e}")))
}

/// Sizes of what is directly inside a location. Read-only.
#[tauri::command]
pub async fn storage_folder_sizes(
    target: String,
    app: AppHandle,
    state: State<'_, StorageState>,
) -> Result<FolderReport, AppError> {
    let root = resolve(&state, &target)?;
    run_scan(&state, move |cancel| {
        storage::folder_sizes(&root, &cancel, &|n| emit(&app, n))
    })
    .await
}

/// The biggest files under a location. Read-only. Remembers them so they can
/// be sent to the Recycle Bin afterwards.
#[tauri::command]
pub async fn storage_large_files(
    target: String,
    min_mb: u64,
    app: AppHandle,
    state: State<'_, StorageState>,
) -> Result<LargeFilesReport, AppError> {
    let root = resolve(&state, &target)?;
    let min = min_mb.clamp(1, 100_000) * 1_048_576;
    let report = run_scan(&state, move |cancel| {
        storage::large_files(&root, min, 200, &cancel, &|n| emit(&app, n))
    })
    .await?;
    *lock(&state.last) = Some(Stored {
        files: report
            .files
            .iter()
            .map(|f| (normalize(Path::new(&f.path)), f.size))
            .collect(),
        groups: Vec::new(),
    });
    Ok(report)
}

/// Groups of identical files under a location. Read-only. Remembers them so
/// the extra copies can be sent to the Recycle Bin afterwards.
#[tauri::command]
pub async fn storage_duplicates(
    target: String,
    min_kb: u64,
    app: AppHandle,
    state: State<'_, StorageState>,
) -> Result<DuplicateReport, AppError> {
    let root = resolve(&state, &target)?;
    let min = min_kb.clamp(1, 10_000_000) * 1024;
    let mut report = run_scan(&state, move |cancel| {
        storage::find_duplicates(&root, min, &cancel, &|n| emit(&app, n))
    })
    .await?;
    // A page of thousands of groups helps nobody; keep the biggest savings.
    report.groups.truncate(500);
    *lock(&state.last) = Some(Stored {
        files: report
            .groups
            .iter()
            .flat_map(|g| g.files.iter())
            .map(|f| (normalize(Path::new(&f.path)), f.size))
            .collect(),
        groups: report
            .groups
            .iter()
            .map(|g| {
                g.files
                    .iter()
                    .map(|f| normalize(Path::new(&f.path)))
                    .collect()
            })
            .collect(),
    });
    Ok(report)
}

#[tauri::command]
pub fn cancel_storage_scan(state: State<'_, StorageState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoveFailure {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct RemoveReport {
    pub moved: u64,
    pub bytes: u64,
    pub failed: Vec<RemoveFailure>,
}

/// Why a file from the last scan may not be removed now, if it may not.
fn refuse(path: &Path, size: u64, policy: &Policy, system: &[String]) -> Option<&'static str> {
    if policy.check_item(path).is_err() || in_system_folder(path, system) {
        return Some("This file is in a protected or system folder.");
    }
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Some("The file is already gone.");
    };
    if is_reparse_point(&meta) || !meta.is_file() {
        return Some("This is not a regular file any more.");
    }
    if meta.len() != size {
        return Some("The file changed since the scan. Scan again.");
    }
    None
}

/// Sends files from the last scan to the Recycle Bin after the user confirmed.
/// Only files that scan found are accepted, protected and system folders are
/// refused, a changed file is refused, and at least one copy of every
/// duplicate group always stays.
#[tauri::command]
pub async fn remove_storage_files(
    paths: Vec<String>,
    state: State<'_, StorageState>,
) -> Result<RemoveReport, AppError> {
    if paths.is_empty() || paths.len() > MAX_REMOVE {
        return Err(AppError::InvalidInput(format!(
            "Choose between 1 and {MAX_REMOVE} files."
        )));
    }
    if state.running.load(Ordering::SeqCst) {
        return Err(AppError::InvalidInput("a scan is still running".into()));
    }
    let requested: Vec<(PathBuf, String)> = paths
        .iter()
        .map(|p| (PathBuf::from(p), normalize(Path::new(p))))
        .collect();
    let (sizes, groups) = {
        let guard = lock(&state.last);
        let stored = guard.as_ref().ok_or_else(|| {
            AppError::InvalidInput("Scan first. There is nothing to remove yet.".into())
        })?;
        let mut sizes = Vec::new();
        for (_, key) in &requested {
            let size = stored.files.get(key).copied().ok_or_else(|| {
                AppError::NotAllowed("That file was not found by the last scan.".into())
            })?;
            sizes.push(size);
        }
        (sizes, stored.groups.clone())
    };
    let chosen: HashSet<&str> = requested.iter().map(|(_, k)| k.as_str()).collect();
    for group in &groups {
        let touched = group.iter().any(|k| chosen.contains(k.as_str()));
        if touched && group.iter().all(|k| chosen.contains(k.as_str())) {
            return Err(AppError::NotAllowed(
                "Keep at least one copy of every group of identical files.".into(),
            ));
        }
    }

    tauri::async_runtime::spawn_blocking(move || {
        let policy = Policy::system();
        let system = system_folders();
        let mut report = RemoveReport::default();
        let mut log = history::default_dir().and_then(|dir| {
            std::fs::create_dir_all(&dir).ok()?;
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("storage-removed.log"))
                .ok()
        });
        let mut moved_keys = Vec::new();
        for ((path, key), size) in requested.iter().zip(sizes) {
            if let Some(reason) = refuse(path, size, &policy, &system) {
                report.failed.push(RemoveFailure {
                    path: path.display().to_string(),
                    reason: reason.into(),
                });
                continue;
            }
            match recycle::move_to_recycle_bin(&[path.as_path()]) {
                Ok(()) => {
                    report.moved += 1;
                    report.bytes += size;
                    moved_keys.push(key.clone());
                    if let Some(file) = log.as_mut() {
                        let _ = writeln!(
                            file,
                            "{}\t{}\t{}",
                            unix_now(),
                            size,
                            path.display().to_string().replace(['\t', '\n', '\r'], " ")
                        );
                    }
                }
                Err(reason) => report.failed.push(RemoveFailure {
                    path: path.display().to_string(),
                    reason,
                }),
            }
        }
        (report, moved_keys)
    })
    .await
    .map_err(|e| AppError::Internal(format!("removing files failed: {e}")))
    .map(|(report, moved)| {
        if let Some(stored) = lock(&state.last).as_mut() {
            for key in &moved {
                stored.files.remove(key);
            }
        }
        log::info!("storage: {} files moved to the Recycle Bin", report.moved);
        report
    })
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_locations_are_refused() {
        let state = StorageState::new();
        assert!(resolve(&state, "drive:Q:\\evil").is_err());
        assert!(resolve(&state, r"C:\Windows").is_err());
        assert!(resolve(&state, "picked").is_err());
    }

    #[test]
    fn real_machine_has_drive_targets() {
        let state = StorageState::new();
        assert!(targets(&state).iter().any(|t| t.id.starts_with("drive:")));
    }

    #[test]
    fn protected_and_changed_files_are_refused() {
        let policy = Policy::system();
        let system = system_folders();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.bin");
        std::fs::write(&file, [0u8; 10]).unwrap();
        assert_eq!(refuse(&file, 10, &policy, &system), None);
        assert!(refuse(&file, 11, &policy, &system).is_some());
        assert!(refuse(&dir.path().join("missing"), 1, &policy, &system).is_some());
        let windows = known_folder(KnownFolder::Windows).unwrap();
        assert!(refuse(&windows.join("notepad.exe"), 1, &policy, &system).is_some());
    }
}
