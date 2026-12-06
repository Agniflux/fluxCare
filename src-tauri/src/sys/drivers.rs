//! Installed device drivers, read through Windows' device setup API. Read-only:
//! fluxCare lists what is installed and never installs, replaces or removes a
//! driver. Updates are left to Windows Update and the device maker.

use serde::Serialize;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDevicePropertyW, DIGCF_ALLCLASSES, DIGCF_PRESENT, HDEVINFO, SP_DEVINFO_DATA,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_Class, DEVPKEY_Device_DeviceDesc, DEVPKEY_Device_DriverDate,
    DEVPKEY_Device_DriverProvider, DEVPKEY_Device_DriverVersion, DEVPKEY_Device_FriendlyName,
    DEVPROPTYPE,
};
use windows::Win32::Foundation::DEVPROPKEY;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Driver {
    pub name: String,
    /// Device class, for example "Display" or "Net".
    pub class: String,
    pub provider: Option<String>,
    pub version: String,
    /// "2026-03-14" (UTC), when Windows records one.
    pub date: Option<String>,
}

struct DeviceList(HDEVINFO);

impl Drop for DeviceList {
    fn drop(&mut self) {
        // SAFETY: the handle came from SetupDiGetClassDevsW and is destroyed once.
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

fn property(list: &DeviceList, info: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    let mut kind = DEVPROPTYPE::default();
    let mut size = 0u32;
    // SAFETY: first call only asks for the size; pointers are valid locals.
    let _ = unsafe {
        SetupDiGetDevicePropertyW(list.0, info, key, &mut kind, None, Some(&mut size), 0)
    };
    if size == 0 {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    // SAFETY: `buffer` is `size` bytes long, as reported by the first call.
    unsafe {
        SetupDiGetDevicePropertyW(
            list.0,
            info,
            key,
            &mut kind,
            Some(&mut buffer),
            Some(&mut size),
            0,
        )
    }
    .ok()?;
    buffer.truncate(size as usize);
    Some(buffer)
}

fn text(bytes: &[u8]) -> Option<String> {
    let wide: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect();
    let s = String::from_utf16_lossy(&wide)
        .trim_end_matches('\0')
        .trim()
        .to_string();
    (!s.is_empty()).then_some(s)
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// A Windows FILETIME (100 ns ticks since 1601) as "YYYY-MM-DD".
pub fn filetime_date(ticks: u64) -> Option<String> {
    if ticks == 0 {
        return None;
    }
    let days_since_1601 = (ticks / 10_000_000 / 86_400) as i64;
    let (y, m, d) = civil_from_days(days_since_1601 - 134_774);
    (1990..=2100)
        .contains(&y)
        .then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// Present devices that have a driver, sorted by class then name.
pub fn list_drivers() -> Vec<Driver> {
    // SAFETY: plain call; the list is destroyed by the guard.
    let Ok(handle) = (unsafe {
        SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT)
    }) else {
        return Vec::new();
    };
    let list = DeviceList(handle);
    let mut out = Vec::new();
    let mut index = 0u32;
    loop {
        let mut info = SP_DEVINFO_DATA {
            cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` has its size set and lives for the call.
        if unsafe { SetupDiEnumDeviceInfo(list.0, index, &mut info) }.is_err() {
            break;
        }
        index += 1;
        let Some(version) = property(&list, &info, &DEVPKEY_Device_DriverVersion)
            .as_deref()
            .and_then(text)
        else {
            continue;
        };
        let name = property(&list, &info, &DEVPKEY_Device_FriendlyName)
            .as_deref()
            .and_then(text)
            .or_else(|| {
                property(&list, &info, &DEVPKEY_Device_DeviceDesc)
                    .as_deref()
                    .and_then(text)
            });
        let Some(name) = name else { continue };
        let date = property(&list, &info, &DEVPKEY_Device_DriverDate)
            .filter(|b| b.len() >= 8)
            .and_then(|b| filetime_date(u64::from_le_bytes(b[..8].try_into().unwrap())));
        out.push(Driver {
            name,
            class: property(&list, &info, &DEVPKEY_Device_Class)
                .as_deref()
                .and_then(text)
                .unwrap_or_else(|| "Other".into()),
            provider: property(&list, &info, &DEVPKEY_Device_DriverProvider)
                .as_deref()
                .and_then(text),
            version,
            date,
        });
    }
    out.sort_by_key(|d| (d.class.to_lowercase(), d.name.to_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_to_date() {
        // 2026-03-14 00:00:00 UTC
        let unix: u64 = 1_773_446_400;
        let ticks = (unix + 11_644_473_600) * 10_000_000;
        assert_eq!(filetime_date(ticks), Some("2026-03-14".into()));
        assert_eq!(filetime_date(0), None);
        // 1601 is Windows' "no date".
        assert_eq!(filetime_date(10_000_000), None);
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    }

    #[test]
    fn real_machine_has_drivers_with_versions() {
        let drivers = list_drivers();
        println!("{} drivers", drivers.len());
        for d in drivers.iter().step_by(40) {
            println!(
                "{} | {} | {:?} | {} | {:?}",
                d.class, d.name, d.provider, d.version, d.date
            );
        }
        assert!(!drivers.is_empty());
        assert!(drivers
            .iter()
            .all(|d| !d.name.is_empty() && !d.version.is_empty()));
    }
}
