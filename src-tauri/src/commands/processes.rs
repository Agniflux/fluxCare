use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::State;

use crate::error::AppError;
use crate::manage::is_critical_process;
use crate::models::manage::{ProcessInfo, ProcessList};
use crate::sys::processes;

/// Remembers the previous CPU readings so each list can show CPU use since the
/// last one.
#[derive(Default)]
pub struct ProcessSampler {
    previous: Arc<Mutex<Option<Previous>>>,
}

struct Previous {
    at: Instant,
    /// pid -> (creation time, CPU time, disk bytes)
    times: HashMap<u32, (u64, u64, u64)>,
}

impl ProcessSampler {
    pub fn new() -> Self {
        Self::default()
    }
}

fn build_list(previous: &Mutex<Option<Previous>>) -> Result<ProcessList, AppError> {
    let entries = processes::enumerate().map_err(AppError::Internal)?;
    let own_pid = std::process::id();
    let cores = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1)
        .max(1);
    let now = Instant::now();
    let windows_dir = std::env::var("SystemRoot")
        .unwrap_or_else(|_| "C:\\Windows".into())
        .to_lowercase();
    let windows_dir = format!("{}\\", windows_dir.trim_end_matches('\\'));
    let owners = processes::window_owners();

    let mut guard = previous.lock().unwrap_or_else(|e| e.into_inner());
    let elapsed_100ns = guard
        .as_ref()
        .map(|p| now.duration_since(p.at).as_nanos() as f64 / 100.0)
        .filter(|v| *v > 0.0);

    let mut next_times = HashMap::with_capacity(entries.len());
    let mut list = Vec::with_capacity(entries.len());
    for entry in entries {
        let d = processes::details(entry.pid);
        let cpu_percent = match (&*guard, elapsed_100ns, d.created, d.cpu_time) {
            (Some(prev), Some(elapsed), Some(created), Some(cpu)) => prev
                .times
                .get(&entry.pid)
                .filter(|(c, _, _)| *c == created)
                .and_then(|(_, before, _)| cpu.checked_sub(*before))
                .map(|used| {
                    ((used as f64 / (elapsed * f64::from(cores))) * 100.0).clamp(0.0, 100.0) as f32
                }),
            _ => None,
        };
        let disk_bytes_per_sec = match (&*guard, elapsed_100ns, d.created, d.io_bytes) {
            (Some(prev), Some(elapsed), Some(created), Some(io)) => prev
                .times
                .get(&entry.pid)
                .filter(|(c, _, _)| *c == created)
                .and_then(|(_, _, before)| io.checked_sub(*before))
                .map(|used| (used as f64 / (elapsed / 10_000_000.0)) as u64),
            _ => None,
        };
        if let (Some(created), Some(cpu)) = (d.created, d.cpu_time) {
            next_times.insert(entry.pid, (created, cpu, d.io_bytes.unwrap_or(0)));
        }
        let critical = is_critical_process(&entry.name, entry.pid, own_pid);
        let in_windows = d
            .path
            .as_ref()
            .is_some_and(|p| p.to_lowercase().starts_with(&windows_dir));
        let hung = owners.get(&entry.pid).copied();
        let group = if critical || in_windows {
            "windows"
        } else if hung.is_some() {
            "app"
        } else {
            "background"
        };
        list.push(ProcessInfo {
            critical,
            group,
            status: if hung == Some(true) {
                "not_responding"
            } else {
                "running"
            },
            priority: d.priority,
            handles: d.handles,
            disk_bytes_per_sec,
            affinity: d.affinity.map(|a| a.to_string()),
            pid: entry.pid,
            parent_pid: entry.parent_pid,
            name: entry.name,
            path: d.path,
            user: d.user,
            threads: entry.threads,
            memory_bytes: d.memory_bytes,
            cpu_percent,
            start_key: d.created.map(|c| c.to_string()),
        });
    }
    *guard = Some(Previous {
        at: now,
        times: next_times,
    });
    Ok(ProcessList {
        processes: list,
        logical_cores: cores,
        elevated: processes::is_elevated(),
    })
}

/// Lists running processes. Read-only.
#[tauri::command]
pub async fn list_processes(sampler: State<'_, ProcessSampler>) -> Result<ProcessList, AppError> {
    let previous = sampler.previous.clone();
    tauri::async_runtime::spawn_blocking(move || build_list(&previous))
        .await
        .map_err(|e| AppError::Internal(format!("process list failed: {e}")))?
}
/// Ends one process after the user confirmed in the window. Protected
/// processes are refused, and the process must still be the one that was shown
/// (same creation time), so a reused pid is never ended by mistake.
#[tauri::command]
pub async fn end_process(pid: u32, start_key: String, name: String) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || end_process_blocking(pid, start_key, name))
        .await
        .map_err(|e| AppError::Internal(format!("ending the process failed: {e}")))?
}

fn end_process_blocking(pid: u32, start_key: String, name: String) -> Result<(), AppError> {
    let created: u64 = start_key
        .parse()
        .map_err(|_| AppError::InvalidInput("invalid process identity".into()))?;
    let current = processes::enumerate().map_err(AppError::Internal)?;
    let entry = current
        .iter()
        .find(|e| e.pid == pid)
        .ok_or_else(|| AppError::InvalidInput("That process is no longer running.".into()))?;
    if !entry.name.eq_ignore_ascii_case(&name) {
        return Err(AppError::InvalidInput(
            "That process is not the one that was shown. Refresh the list.".into(),
        ));
    }
    if is_critical_process(&entry.name, pid, std::process::id()) {
        return Err(AppError::NotAllowed(format!(
            "{} is needed by Windows (or by fluxCare) and cannot be ended here.",
            entry.name
        )));
    }
    log::info!(
        "ending process {} ({pid}) at the user's request",
        entry.name
    );
    processes::terminate(pid, created).map_err(AppError::InvalidInput)
}

/// Finds the process the user saw and checks it is still that process and not
/// a protected one. Returns its current name and path.
fn checked_target(
    pid: u32,
    start_key: &str,
    name: &str,
    allow_critical: bool,
) -> Result<(u64, Option<String>), AppError> {
    let created: u64 = start_key
        .parse()
        .map_err(|_| AppError::InvalidInput("invalid process identity".into()))?;
    let current = processes::enumerate().map_err(AppError::Internal)?;
    let entry = current
        .iter()
        .find(|e| e.pid == pid)
        .ok_or_else(|| AppError::InvalidInput("That process is no longer running.".into()))?;
    if !entry.name.eq_ignore_ascii_case(name) {
        return Err(AppError::InvalidInput(
            "That process is not the one that was shown. Refresh the list.".into(),
        ));
    }
    if !allow_critical && is_critical_process(&entry.name, pid, std::process::id()) {
        return Err(AppError::NotAllowed(format!(
            "{} is needed by Windows (or by fluxCare) and cannot be changed here.",
            entry.name
        )));
    }
    Ok((created, processes::details(pid).path))
}

fn log_change(line: &str) {
    log::info!("{line}");
}

/// Changes how much CPU time a process gets compared with others.
#[tauri::command]
pub async fn set_process_priority(
    pid: u32,
    start_key: String,
    name: String,
    priority: String,
) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let (created, _) = checked_target(pid, &start_key, &name, false)?;
        log_change(&format!(
            "priority of {name} ({pid}) set to {priority} by the user"
        ));
        processes::set_priority(pid, created, &priority).map_err(AppError::InvalidInput)
    })
    .await
    .map_err(|e| AppError::Internal(format!("changing the priority failed: {e}")))?
}

/// Chooses which CPUs a process may run on. `cpus` are logical processor numbers.
#[tauri::command]
pub async fn set_process_affinity(
    pid: u32,
    start_key: String,
    name: String,
    cpus: Vec<u32>,
) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        if cpus.is_empty() || cpus.iter().any(|c| *c >= 64) {
            return Err(AppError::InvalidInput("Choose at least one CPU.".into()));
        }
        let mask = cpus.iter().fold(0u64, |m, c| m | (1u64 << c));
        let (created, _) = checked_target(pid, &start_key, &name, false)?;
        log_change(&format!(
            "CPUs of {name} ({pid}) set to {cpus:?} by the user"
        ));
        processes::set_affinity(pid, created, mask).map_err(AppError::InvalidInput)
    })
    .await
    .map_err(|e| AppError::Internal(format!("changing the CPUs failed: {e}")))?
}

/// Shows the process's program file in Explorer.
#[tauri::command]
pub async fn open_process_location(
    pid: u32,
    start_key: String,
    name: String,
) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let (_, path) = checked_target(pid, &start_key, &name, true)?;
        let path = path.ok_or_else(|| {
            AppError::InvalidInput("Windows does not share this program's location.".into())
        })?;
        processes::open_location(&path).map_err(AppError::InvalidInput)
    })
    .await
    .map_err(|e| AppError::Internal(format!("opening the location failed: {e}")))?
}

/// Starts fluxCare again with administrator rights and closes this copy.
/// Windows shows its own prompt; declining leaves fluxCare running as it is.
#[tauri::command]
pub async fn restart_as_administrator(app: tauri::AppHandle) -> Result<(), AppError> {
    if processes::is_elevated() {
        return Err(AppError::InvalidInput(
            "fluxCare already has administrator rights.".into(),
        ));
    }
    tauri::async_runtime::spawn_blocking(processes::relaunch_as_admin)
        .await
        .map_err(|e| AppError::Internal(format!("restart failed: {e}")))?
        .map_err(AppError::NotAllowed)?;
    app.exit(0);
    Ok(())
}

/// Opens Services or Event Viewer (Windows' own tools). `tool` is a fixed name.
#[tauri::command]
pub async fn open_windows_tool(tool: String) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        processes::open_windows_tool(&tool).map_err(AppError::InvalidInput)
    })
    .await
    .map_err(|e| AppError::Internal(format!("opening the tool failed: {e}")))?
}
