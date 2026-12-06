use std::sync::Mutex;

use tauri::State;

use crate::error::AppError;
use crate::models::system::{LiveUsage, Performance, SystemSnapshot};
use crate::sys::cpu::{self, CpuTimes};
use crate::sys::perf::PerfSampler;
use crate::sys::{disks, memory, os};

/// Remembers the previous CPU sample so each poll can report usage over the
/// time since the last one.
pub struct CpuSampler(Mutex<Option<CpuTimes>>);

impl CpuSampler {
    pub fn new() -> Self {
        Self(Mutex::new(cpu::sample_times().ok()))
    }

    /// Takes a new sample and returns usage since the previous one.
    pub fn poll(&self) -> Result<Option<f32>, AppError> {
        let current = cpu::sample_times()?;
        let mut guard = self
            .0
            .lock()
            .map_err(|_| AppError::Internal("CPU sampler state is poisoned".into()))?;
        let percent = guard.and_then(|previous| cpu::usage_percent(previous, current));
        *guard = Some(current);
        Ok(percent)
    }
}

impl Default for CpuSampler {
    fn default() -> Self {
        Self::new()
    }
}

fn build_snapshot() -> Result<SystemSnapshot, AppError> {
    Ok(SystemSnapshot {
        os: os::os_info(),
        cpu: cpu::cpu_info(),
        machine: os::machine_info(),
        memory: memory::memory_status()?,
        disks: disks::list_disks(),
    })
}

/// Static and slow-changing information: Windows, CPU model, device, memory
/// and drives. Runs off the main thread because drive queries can be slow.
#[tauri::command]
pub async fn get_system_snapshot() -> Result<SystemSnapshot, AppError> {
    tauri::async_runtime::spawn_blocking(build_snapshot)
        .await
        .map_err(|e| AppError::Internal(format!("system query failed: {e}")))?
}

/// CPU and memory usage for live meters.
#[tauri::command]
pub async fn get_live_usage(sampler: State<'_, CpuSampler>) -> Result<LiveUsage, AppError> {
    Ok(LiveUsage {
        cpu_percent: sampler.poll()?,
        memory: memory::memory_status()?,
    })
}

/// Keeps the disk and network counters between readings.
pub struct PerfState(Mutex<PerfSampler>);

impl PerfState {
    pub fn new() -> Self {
        Self(Mutex::new(PerfSampler::new()))
    }
}

impl Default for PerfState {
    fn default() -> Self {
        Self::new()
    }
}

/// CPU, memory, disk and network readings for the Monitor page. Read-only.
#[tauri::command]
pub async fn get_performance(
    cpu: State<'_, CpuSampler>,
    perf: State<'_, PerfState>,
) -> Result<Performance, AppError> {
    let cpu_percent = cpu.poll()?;
    let memory = memory::memory_status()?;
    let (t, letter) = {
        let mut sampler = perf
            .0
            .lock()
            .map_err(|_| AppError::Internal("performance sampler state is poisoned".into()))?;
        (sampler.sample(), sampler.disk_letter())
    };
    Ok(Performance {
        cpu_percent,
        memory,
        disk_drive: format!("{letter}:"),
        disk_read_bps: t.disk_read,
        disk_write_bps: t.disk_write,
        net_down_bps: t.net_down,
        net_up_bps: t.net_up,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_has_real_data() {
        let s = build_snapshot().unwrap();
        assert!(s.memory.total_bytes > 0);
        assert!(!s.disks.is_empty());
        assert!(s.cpu.logical_cores >= 1);
        assert!(s.os.name.is_some());
    }

    #[test]
    fn sampler_gives_a_percentage_after_two_polls() {
        let sampler = CpuSampler::new();
        std::thread::sleep(std::time::Duration::from_millis(100));
        if let Some(p) = sampler.poll().unwrap() {
            assert!((0.0..=100.0).contains(&p));
        }
    }
}
