use crate::error::AppError;
use crate::sys::drivers::{self, Driver};

/// Installed device drivers with version, date and maker. Read-only; fluxCare
/// never installs, replaces or removes a driver.
#[tauri::command]
pub async fn list_drivers() -> Result<Vec<Driver>, AppError> {
    tauri::async_runtime::spawn_blocking(drivers::list_drivers)
        .await
        .map_err(|e| AppError::Internal(format!("listing drivers failed: {e}")))
}
