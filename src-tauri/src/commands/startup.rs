use std::io::Write;

use crate::cleaner::history;
use crate::error::AppError;
use crate::models::startup::{MenuEntry, StartupChange, StartupEntry, TaskEntry};
use crate::sys::{startup, startup_extras};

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
        log_change(
            &changed.source,
            &changed.name,
            enabled,
            &changed.before,
            &id,
        );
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

fn log_change(source: &str, name: &str, enabled: bool, before: &str, id: &str) {
    let Some(dir) = history::default_dir() else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("startup-changes.log"))
    {
        let clean = |t: &str| t.replace(['\t', '\n', '\r'], " ");
        let _ = writeln!(
            file,
            "{}\t{}\t{}\t{}\tbefore={}\tid={}",
            unix_now(),
            clean(source),
            clean(name),
            if enabled { "on" } else { "off" },
            before,
            clean(id)
        );
    }
}

/// Scheduled tasks that run at sign-in or startup (Windows' own tasks are left out). Read-only.
#[tauri::command]
pub async fn list_startup_tasks() -> Result<Vec<TaskEntry>, AppError> {
    blocking(|| Ok(startup_extras::list_tasks())).await
}

/// Turns one scheduled task on or off with Windows' own Task Scheduler. Nothing is deleted.
#[tauri::command]
pub async fn set_startup_task_enabled(id: String, enabled: bool) -> Result<(), AppError> {
    blocking(move || {
        if id.is_empty() || id.len() > 400 {
            return Err(AppError::InvalidInput("invalid task".into()));
        }
        let before =
            startup_extras::set_task_enabled(&id, enabled).map_err(AppError::InvalidInput)?;
        let name = id.rsplit('\\').next().unwrap_or(&id).to_string();
        log::info!("scheduled task {id} -> enabled={enabled}");
        log_change(
            "Scheduled task",
            &name,
            enabled,
            if before { "02" } else { "03" },
            &format!("task|{id}"),
        );
        Ok(())
    })
    .await
}

/// Context-menu add-ons for files, folders and the folder background. Read-only.
#[tauri::command]
pub async fn list_context_menu_items() -> Result<Vec<MenuEntry>, AppError> {
    blocking(|| Ok(startup_extras::list_menu())).await
}

/// Turns one context-menu add-on on or off for the current user, using Windows'
/// own blocked-extensions list. The add-on is not uninstalled.
#[tauri::command]
pub async fn set_context_menu_item_enabled(id: String, enabled: bool) -> Result<(), AppError> {
    blocking(move || {
        if id.is_empty() || id.len() > 400 {
            return Err(AppError::InvalidInput("invalid item".into()));
        }
        let before =
            startup_extras::set_menu_enabled(&id, enabled).map_err(AppError::InvalidInput)?;
        let name = id.rsplit('|').next().unwrap_or(&id).to_string();
        log::info!("context menu item {id} -> enabled={enabled}");
        log_change(
            "Context menu",
            &name,
            enabled,
            if before { "02" } else { "03" },
            &format!("menu|{id}"),
        );
        Ok(())
    })
    .await
}
