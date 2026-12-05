use crate::error::AppError;
use crate::models::system::MemoryInfo;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// Physical memory right now, as reported by Windows.
pub fn memory_status() -> Result<MemoryInfo, AppError> {
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` is initialised with the correct `dwLength`.
    unsafe { GlobalMemoryStatusEx(&mut status) }
        .map_err(|e| AppError::Internal(format!("could not read memory status: {e}")))?;
    Ok(MemoryInfo::from_totals(
        status.ullTotalPhys,
        status.ullAvailPhys,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_plausible_memory() {
        let m = memory_status().unwrap();
        assert!(m.total_bytes > 256 * 1024 * 1024);
        assert!(m.available_bytes <= m.total_bytes);
        assert_eq!(m.used_bytes + m.available_bytes, m.total_bytes);
        assert!((0.0..=100.0).contains(&m.used_percent));
    }
}
