use std::io::Write;

use crate::cleaner::history;
use crate::error::AppError;
use crate::models::startup::StartupEntry;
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
                        "{}\t{}\t{}\t{}\tbefore={}",
                        unix_now(),
                        changed.source,
                        changed.name.replace(['\t', '\n', '\r'], " "),
                        if enabled { "on" } else { "off" },
                        changed.before
                    );
                }
            }
        }
        Ok(())
    })
    .await
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
