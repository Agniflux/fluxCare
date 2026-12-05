use std::io::Write;
use std::path::PathBuf;

use crate::cleaner::history;
use crate::error::AppError;
use crate::models::apps::{AppEntry, Leftover, LeftoverReport};
use crate::safety::policy::Policy;
use crate::sys::apps;
use crate::sys::recycle::move_to_recycle_bin;

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(format!("programs task failed: {e}")))?
}

fn log_line(file: &str, line: &str) {
    if let Some(dir) = history::default_dir() {
        if std::fs::create_dir_all(&dir).is_ok() {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join(file))
            {
                let _ = writeln!(f, "{}\t{}", unix_now(), line.replace(['\n', '\r'], " "));
            }
        }
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Lists installed programs. Read-only.
#[tauri::command]
pub async fn list_installed_apps() -> Result<Vec<AppEntry>, AppError> {
    blocking(|| Ok(apps::list())).await
}

/// Starts the program's own uninstaller after the user confirmed. fluxCare
/// does not delete the program's files itself.
#[tauri::command]
pub async fn uninstall_app(id: String) -> Result<(), AppError> {
    blocking(move || {
        if id.is_empty() || id.len() > 400 {
            return Err(AppError::InvalidInput("invalid program".into()));
        }
        let name = apps::launch_uninstaller(&id).map_err(AppError::InvalidInput)?;
        log::info!("uninstaller started for {name}");
        log_line("uninstall-launches.log", &format!("{name}\t{id}"));
        Ok(())
    })
    .await
}

fn guard_name(name: &str) -> Result<(), AppError> {
    if !apps::name_ok(name) {
        return Err(AppError::InvalidInput(
            "This program's name is too general to match folders safely, so fluxCare will not look for leftovers.".into(),
        ));
    }
    if apps::list()
        .iter()
        .any(|a| a.name.eq_ignore_ascii_case(name.trim()))
    {
        return Err(AppError::InvalidInput(
            "That program is still installed. Uninstall it first.".into(),
        ));
    }
    Ok(())
}

/// Looks for folders a removed program may have left behind. Read-only.
#[tauri::command]
pub async fn find_leftovers(
    name: String,
    install_location: Option<String>,
) -> Result<Vec<Leftover>, AppError> {
    blocking(move || {
        guard_name(&name)?;
        Ok(apps::detect_leftovers(
            &name,
            install_location.as_deref(),
            &apps::data_parents(),
        ))
    })
    .await
}

/// Moves chosen leftover folders to the Recycle Bin after the user confirmed.
/// Only folders on a fresh leftover list are accepted, never an arbitrary path.
#[tauri::command]
pub async fn remove_leftovers(
    name: String,
    install_location: Option<String>,
    paths: Vec<String>,
) -> Result<LeftoverReport, AppError> {
    blocking(move || {
        guard_name(&name)?;
        if paths.is_empty() || paths.len() > 50 {
            return Err(AppError::InvalidInput("choose at least one folder".into()));
        }
        let fresh =
            apps::detect_leftovers(&name, install_location.as_deref(), &apps::data_parents());
        let policy = Policy::system();
        let mut report = LeftoverReport {
            removed_count: 0,
            removed_bytes: 0,
            failed: Vec::new(),
        };
        for path in &paths {
            let checked: Result<PathBuf, String> = apps::check_removable(&policy, &fresh, path);
            match checked {
                Ok(p) => match move_to_recycle_bin(&[p.as_path()]) {
                    Ok(()) => {
                        report.removed_count += 1;
                        report.removed_bytes += fresh
                            .iter()
                            .find(|l| l.path == p.display().to_string())
                            .map_or(0, |l| l.size_bytes);
                        log_line("leftovers-removed.log", &format!("{name}\t{}", p.display()));
                    }
                    Err(e) => report.failed.push(format!("{path}: {e}")),
                },
                Err(e) => report.failed.push(format!("{path}: {e}")),
            }
        }
        Ok(report)
    })
    .await
}
