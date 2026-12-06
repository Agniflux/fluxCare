use std::io::Write;

use serde::Serialize;

use crate::cleaner::history;
use crate::error::AppError;
use crate::sys::processes::is_elevated;
use crate::sys::registry_clean::{self as clean, Backup, Item};

const CONFIRM_WORD: &str = "REGISTRY";
const MAX_IDS: usize = 5000;

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(format!("registry task failed: {e}")))?
}

fn base_dir() -> Result<std::path::PathBuf, AppError> {
    history::default_dir()
        .ok_or_else(|| AppError::Internal("The log folder is not available.".into()))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
pub struct RegistryScan {
    pub items: Vec<Item>,
    pub elevated: bool,
}

/// Looks for registry entries that point at files that are gone. Read-only.
#[tauri::command]
pub async fn scan_registry(checks: Vec<String>) -> Result<RegistryScan, AppError> {
    blocking(move || {
        Ok(RegistryScan {
            items: clean::scan(&checks),
            elevated: is_elevated(),
        })
    })
    .await
}

#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RegistryResult {
    pub removed: usize,
    pub failed: Vec<Failure>,
    /// Chosen entries that no longer qualified when re-checked.
    pub changed_since_scan: usize,
    /// Chosen entries that need administrator rights, which fluxCare does not have.
    pub skipped_admin: usize,
    pub backup_id: Option<String>,
}

fn log_line(text: &str) {
    let Ok(dir) = base_dir() else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("registry-changes.log"))
    {
        let _ = writeln!(file, "{}\t{}", unix_now(), text.replace(['\n', '\r'], " "));
    }
}

/// Removes the chosen entries. The typed word REGISTRY is required. Each entry is
/// checked again right now, a `.reg` backup of every key involved is written
/// first, and the change stops if the backup fails.
#[tauri::command]
pub async fn clean_registry(ids: Vec<String>, confirm: String) -> Result<RegistryResult, AppError> {
    if confirm.trim() != CONFIRM_WORD {
        return Err(AppError::NotAllowed("Type REGISTRY to confirm.".into()));
    }
    if ids.is_empty() || ids.len() > MAX_IDS {
        return Err(AppError::InvalidInput(
            "Choose the entries to remove.".into(),
        ));
    }
    blocking(move || {
        let base = base_dir()?;
        let all: Vec<String> = clean::CHECKS.iter().map(|c| c.to_string()).collect();
        let fresh = clean::scan(&all);
        let elevated = is_elevated();
        let mut chosen: Vec<Item> = Vec::new();
        let mut changed = 0;
        let mut skipped_admin = 0;
        for id in &ids {
            match fresh.iter().find(|i| &i.id == id) {
                None => changed += 1,
                Some(item) if item.needs_admin && !elevated => skipped_admin += 1,
                Some(item) => chosen.push(item.clone()),
            }
        }
        if chosen.is_empty() {
            return Ok(RegistryResult {
                removed: 0,
                failed: Vec::new(),
                changed_since_scan: changed,
                skipped_admin,
                backup_id: None,
            });
        }
        let backup = clean::make_backup(&base, unix_now(), &chosen).map_err(AppError::Internal)?;
        log::info!(
            "registry backup {} made for {} entries",
            backup.id,
            chosen.len()
        );
        let mut removed = 0;
        let mut failed = Vec::new();
        for item in &chosen {
            match clean::remove(item) {
                Ok(()) => {
                    removed += 1;
                    log_line(&format!(
                        "removed\t{}\t{}\\{}\t{}\tbackup={}",
                        item.check,
                        item.hive,
                        item.key,
                        item.value.as_deref().unwrap_or(""),
                        backup.id
                    ));
                }
                Err(reason) => failed.push(Failure {
                    name: item.name.clone(),
                    reason,
                }),
            }
        }
        clean::prune(&base, clean::KEEP_BACKUPS);
        Ok(RegistryResult {
            removed,
            failed,
            changed_since_scan: changed,
            skipped_admin,
            backup_id: Some(backup.id),
        })
    })
    .await
}

/// Backup sets made by fluxCare, newest first. Read-only.
#[tauri::command]
pub async fn list_registry_backups() -> Result<Vec<Backup>, AppError> {
    blocking(|| Ok(clean::list_backups(&base_dir()?))).await
}

/// Puts one backup set back with Windows' own import. Adds entries back; it
/// never removes anything.
#[tauri::command]
pub async fn restore_registry_backup(id: String) -> Result<usize, AppError> {
    blocking(move || {
        let count = clean::restore(&base_dir()?, &id).map_err(AppError::InvalidInput)?;
        log_line(&format!("restored\tbackup={id}"));
        log::info!("registry backup {id} restored");
        Ok(count)
    })
    .await
}
