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
    /// pid -> (creation time, CPU time)
    times: HashMap<u32, (u64, u64)>,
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
                .filter(|(c, _)| *c == created)
                .and_then(|(_, before)| cpu.checked_sub(*before))
                .map(|used| {
                    ((used as f64 / (elapsed * f64::from(cores))) * 100.0).clamp(0.0, 100.0) as f32
                }),
            _ => None,
        };
        if let (Some(created), Some(cpu)) = (d.created, d.cpu_time) {
            next_times.insert(entry.pid, (created, cpu));
        }
        list.push(ProcessInfo {
            critical: is_critical_process(&entry.name, entry.pid, own_pid),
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
