use std::io::Write;

use crate::cleaner::history;
use crate::error::AppError;
use crate::models::startup::{StartupChange, StartupEntry};
use crate::sys::startup;

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(format!("startup task failed: {e}")))?
}

/// Lists the programs that start with Windows. Read-only.
#[tauri::command]
pub async fn list_startup_entries() -> Result<Vec<StartupEntry>, AppError> {
    blocking(|| Ok(startup::list())).await
}

/// Turns one startup entry on or off after the user confirmed. Nothing is
/// deleted: only Windows' own on/off switch changes. The previous switch value
/// is written to the local log.
#[tauri::command]
pub async fn set_startup_enabled(id: String, enabled: bool) -> Result<(), AppError> {
    blocking(move || {
        if id.is_empty() || id.len() > 600 {
            return Err(AppError::InvalidInput("invalid entry".into()));
        }
        let changed = startup::set_enabled(&id, enabled).map_err(AppError::InvalidInput)?;
        log::info!("startup entry {id} -> enabled={enabled}");
        if let Some(dir) = history::default_dir() {
            if std::fs::create_dir_all(&dir).is_ok() {
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(dir.join("startup-changes.log"))
                {
                    let _ = writeln!(
                        file,
                        "{}\t{}\t{}\t{}\tbefore={}\tid={}",
                        unix_now(),
                        changed.source,
                        changed.name.replace(['\t', '\n', '\r'], " "),
                        if enabled { "on" } else { "off" },
                        changed.before,
                        id.replace(['\t', '\n', '\r'], " ")
                    );
                }
            }
        }
        Ok(())
    })
    .await
}

/// The most recent changes made from fluxCare, newest first, so they can be
/// put back. Read-only.
#[tauri::command]
pub async fn list_startup_changes(limit: Option<usize>) -> Result<Vec<StartupChange>, AppError> {
    let limit = limit.unwrap_or(20).clamp(1, 100);
    blocking(move || {
        let Some(dir) = history::default_dir() else {
            return Ok(Vec::new());
        };
        let text = std::fs::read_to_string(dir.join("startup-changes.log")).unwrap_or_default();
        Ok(startup::parse_changes(&text, limit))
    })
    .await
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
