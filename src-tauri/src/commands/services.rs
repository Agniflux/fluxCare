use std::io::Write;

use crate::cleaner::history;
use crate::error::AppError;
use crate::models::manage::{ServiceAction, ServiceInfo, StartType};
use crate::sys::services;

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(format!("service task failed: {e}")))?
}

/// Only names that exist right now are accepted, so JavaScript can never
/// aim a command at an arbitrary string.
fn find_service(name: &str) -> Result<ServiceInfo, AppError> {
    if name.is_empty() || name.len() > 256 {
        return Err(AppError::InvalidInput("invalid service name".into()));
    }
    services::list()
        .map_err(AppError::Internal)?
        .into_iter()
        .find(|s| s.name == name)
        .ok_or_else(|| AppError::InvalidInput("That service does not exist.".into()))
}

/// Lists Windows services. Read-only.
#[tauri::command]
pub async fn list_services() -> Result<Vec<ServiceInfo>, AppError> {
    blocking(|| services::list().map_err(AppError::Internal)).await
}

/// Starts, stops or restarts a service after the user confirmed. Stopping or
/// restarting a service Windows depends on is refused.
#[tauri::command]
pub async fn control_service(name: String, action: ServiceAction) -> Result<(), AppError> {
    blocking(move || {
        let service = find_service(&name)?;
        if action != ServiceAction::Start {
            if service.critical {
                return Err(AppError::NotAllowed(format!(
                    "{} is needed by Windows and cannot be stopped from fluxCare.",
                    service.display_name
                )));
            }
            if !service.can_stop {
                return Err(AppError::NotAllowed(format!(
                    "{} does not accept a stop request.",
                    service.display_name
                )));
            }
        }
        log::info!(
            "service {} -> {:?} at the user's request",
            service.name,
            action
        );
        services::control(&service.name, action).map_err(AppError::InvalidInput)
    })
    .await
}

/// Changes a service's start type after the user confirmed. The previous value
/// is written to the local log so it can be put back.
#[tauri::command]
pub async fn set_service_start_type(
    name: String,
    start_type: StartType,
) -> Result<StartType, AppError> {
    blocking(move || {
        let service = find_service(&name)?;
        if service.critical {
            return Err(AppError::NotAllowed(format!(
                "{} is needed by Windows and its start type cannot be changed from fluxCare.",
                service.display_name
            )));
        }
        let old =
            services::set_start_type(&service.name, start_type).map_err(AppError::InvalidInput)?;
        log::info!(
            "service {} start type {:?} -> {:?}",
            service.name,
            old,
            start_type
        );
        if let Some(dir) = history::default_dir() {
            if std::fs::create_dir_all(&dir).is_ok() {
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(dir.join("service-changes.log"))
                {
                    let _ = writeln!(
                        file,
                        "{}\t{}\t{:?}\t{:?}",
                        unix_now(),
                        service.name,
                        old,
                        start_type
                    );
                }
            }
        }
        Ok(old)
    })
    .await
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
