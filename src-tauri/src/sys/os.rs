use crate::models::system::{MachineInfo, OsInfo};
use crate::sys::registry::{read_hklm_dword, read_hklm_string};
use windows::Win32::System::SystemInformation::GetTickCount64;

const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

/// Windows 11 reports "Windows 10 ..." in `ProductName`. Builds from 22000 up
/// are Windows 11, so fix the name from the build number.
pub fn friendly_name(product_name: &str, build: Option<u32>) -> String {
    match build {
        Some(b) if b >= 22000 => product_name.replacen("Windows 10", "Windows 11", 1),
        _ => product_name.to_string(),
    }
}

pub fn os_info() -> OsInfo {
    let build_number =
        read_hklm_string(CURRENT_VERSION, "CurrentBuildNumber").and_then(|b| b.parse::<u32>().ok());
    let product = read_hklm_string(CURRENT_VERSION, "ProductName");
    let revision = read_hklm_dword(CURRENT_VERSION, "UBR");
    OsInfo {
        name: product.map(|p| friendly_name(&p, build_number)),
        display_version: read_hklm_string(CURRENT_VERSION, "DisplayVersion"),
        build_number,
        build_revision: revision,
        arch: std::env::consts::ARCH,
        uptime_seconds: uptime_seconds(),
    }
}

pub fn machine_info() -> MachineInfo {
    const BIOS: &str = r"HARDWARE\DESCRIPTION\System\BIOS";
    MachineInfo {
        manufacturer: read_hklm_string(BIOS, "SystemManufacturer"),
        model: read_hklm_string(BIOS, "SystemProductName"),
        bios_version: read_hklm_string(BIOS, "BIOSVersion"),
    }
}

pub fn uptime_seconds() -> u64 {
    // SAFETY: no arguments, no side effects.
    let milliseconds = unsafe { GetTickCount64() };
    milliseconds / 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_11_name_is_corrected_by_build() {
        assert_eq!(
            friendly_name("Windows 10 Pro", Some(26100)),
            "Windows 11 Pro"
        );
        assert_eq!(
            friendly_name("Windows 10 Pro", Some(19045)),
            "Windows 10 Pro"
        );
        assert_eq!(friendly_name("Windows 10 Pro", None), "Windows 10 Pro");
    }

    #[test]
    fn reads_real_os_info() {
        let os = os_info();
        assert!(os.name.is_some_and(|n| n.starts_with("Windows")));
        assert!(os.build_number.is_some_and(|b| b >= 10240));
        assert_eq!(os.arch, std::env::consts::ARCH);
    }

    #[test]
    fn uptime_is_positive() {
        assert!(uptime_seconds() > 0);
    }

    #[test]
    fn machine_info_does_not_panic() {
        let _ = machine_info();
    }
}
