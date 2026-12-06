use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::commands::repair::RepairState;
use crate::error::AppError;
use crate::models::clean::Progress;
use crate::sys::software_update::{self, Upgrade};

#[derive(Debug, Clone, Serialize)]
pub struct UpgradeList {
    pub available: bool,
    pub items: Vec<Upgrade>,
}

/// Apps with a newer version, according to Windows' package manager. fluxCare
/// does not contact any server itself; winget does, and only when this runs.
#[tauri::command]
pub async fn list_software_updates() -> Result<UpgradeList, AppError> {
    tauri::async_runtime::spawn_blocking(|| {
        if software_update::winget_path().is_none() {
            return Ok(UpgradeList {
                available: false,
                items: Vec::new(),
            });
        }
        software_update::list_upgrades()
            .map(|items| UpgradeList {
                available: true,
                items,
            })
            .map_err(AppError::InvalidInput)
    })
    .await
    .map_err(|e| AppError::Internal(format!("listing updates failed: {e}")))?
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateResult {
    /// "ok", "failed" or "cancelled".
    pub verdict: String,
    pub exit_code: Option<i32>,
    pub tail: Vec<String>,
}

/// Updates one app from the last list, after the user confirmed in the window.
#[tauri::command]
pub async fn update_software(
    id: String,
    app: AppHandle,
    state: State<'_, RepairState>,
) -> Result<UpdateResult, AppError> {
    if id.is_empty() || id.len() > 200 || id.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::InvalidInput("That app is not valid.".into()));
    }
    let _guard = state
        .begin()
        .ok_or_else(|| AppError::InvalidInput("Another tool is already running.".into()))?;
    let cancel = state.cancel_flag();
    log::info!("software update for {id} started by the user");
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        software_update::upgrade(&id, &cancel, &mut |line| {
            let _ = app.emit(
                "fluxcare-progress",
                Progress {
                    task: "update",
                    done: 0,
                    total: 0,
                    label: line.to_string(),
                },
            );
        })
    })
    .await
    .map_err(|e| AppError::Internal(format!("update failed: {e}")))?
    .map_err(AppError::InvalidInput)?;
    let verdict = if outcome.cancelled {
        "cancelled"
    } else if outcome.exit_code == Some(0) {
        "ok"
    } else {
        "failed"
    };
    let start = outcome.lines.len().saturating_sub(10);
    Ok(UpdateResult {
        verdict: verdict.into(),
        exit_code: outcome.exit_code,
        tail: outcome.lines[start..].to_vec(),
    })
}
