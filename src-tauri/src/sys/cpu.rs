use crate::error::AppError;
use crate::models::system::CpuInfo;
use crate::sys::registry::read_hklm_string;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::GetSystemTimes;

/// Cumulative CPU time counters from `GetSystemTimes`, in 100 ns units.
/// `kernel` already includes `idle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
}

pub fn sample_times() -> Result<CpuTimes, AppError> {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: all three pointers are valid for the duration of the call.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }
        .map_err(|e| AppError::Internal(format!("could not read CPU times: {e}")))?;
    Ok(CpuTimes {
        idle: filetime_to_u64(idle),
        kernel: filetime_to_u64(kernel),
        user: filetime_to_u64(user),
    })
}

/// CPU busy percentage between two samples. Returns `None` when no time has
/// passed or the counters went backwards, so the UI shows "no reading" instead
/// of a made-up number.
pub fn usage_percent(previous: CpuTimes, current: CpuTimes) -> Option<f32> {
    let idle = current.idle.checked_sub(previous.idle)?;
    let kernel = current.kernel.checked_sub(previous.kernel)?;
    let user = current.user.checked_sub(previous.user)?;
    let total = kernel.checked_add(user)?;
    if total == 0 || idle > total {
        return None;
    }
    let busy = total - idle;
    Some(((busy as f64 / total as f64) * 100.0) as f32)
}

pub fn cpu_info() -> CpuInfo {
    let name = read_hklm_string(
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    );
    let logical_cores = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(0);
    CpuInfo {
        name,
        logical_cores,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(idle: u64, kernel: u64, user: u64) -> CpuTimes {
        CpuTimes { idle, kernel, user }
    }

    #[test]
    fn half_busy() {
        // 100 total ticks, 50 idle.
        let p = usage_percent(t(0, 0, 0), t(50, 80, 20)).unwrap();
        assert!((p - 50.0).abs() < 0.01);
    }

    #[test]
    fn fully_idle_and_fully_busy() {
        assert_eq!(usage_percent(t(0, 0, 0), t(100, 100, 0)), Some(0.0));
        assert_eq!(usage_percent(t(0, 0, 0), t(0, 50, 50)), Some(100.0));
    }

    #[test]
    fn no_elapsed_time_or_bad_counters_give_none() {
        assert_eq!(usage_percent(t(5, 10, 10), t(5, 10, 10)), None);
        assert_eq!(usage_percent(t(10, 10, 10), t(5, 10, 10)), None);
        assert_eq!(usage_percent(t(0, 0, 0), t(200, 100, 0)), None);
    }

    #[test]
    fn real_samples_are_monotonic() {
        let a = sample_times().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        let b = sample_times().unwrap();
        assert!(b.kernel >= a.kernel && b.user >= a.user);
        if let Some(p) = usage_percent(a, b) {
            assert!((0.0..=100.0).contains(&p));
        }
    }

    #[test]
    fn cpu_info_has_cores_and_a_name() {
        let info = cpu_info();
        assert!(info.logical_cores >= 1);
        assert!(info.name.is_some());
    }
}
