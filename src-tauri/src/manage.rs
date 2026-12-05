//! Which processes and services fluxCare refuses to stop. These are the ones
//! Windows needs to keep running; stopping one can crash or lock the PC.
//! The lists are conservative on purpose: a blocked item can still be managed
//! with Windows' own tools, but never by accident from fluxCare.

/// Process names (lower-case, with `.exe`) that cannot be ended.
const CRITICAL_PROCESSES: &[&str] = &[
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "secure system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "lsm.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "ctfmon.exe",
    "audiodg.exe",
];

/// Service names (lower-case) that cannot be stopped, restarted or disabled.
const CRITICAL_SERVICES: &[&str] = &[
    "rpcss",
    "rpceptmapper",
    "dcomlaunch",
    "lsm",
    "samss",
    "eventlog",
    "plugplay",
    "power",
    "cryptsvc",
    "bfe",
    "mpssvc",
    "profsvc",
    "usermanager",
    "schedule",
    "winmgmt",
    "gpsvc",
    "lanmanworkstation",
    "sens",
    "systemeventsbroker",
    "timebrokersvc",
    "coremessagingregistrar",
    "brokerinfrastructure",
    "trustedinstaller",
    "windefend",
    "wdnissvc",
    "securityhealthservice",
    "nsi",
    "dhcp",
    "dnscache",
    "netprofm",
    "nlasvc",
    "wcmsvc",
    "keyiso",
    "vaultsvc",
    "camsvc",
    "tokenbroker",
    "wlidsvc",
    "appinfo",
    "themes",
    "audiosrv",
    "audioendpointbuilder",
];

pub fn is_critical_process(name: &str, pid: u32, own_pid: u32) -> bool {
    pid <= 4 || pid == own_pid || CRITICAL_PROCESSES.contains(&name.to_lowercase().as_str())
}

pub fn is_critical_service(name: &str) -> bool {
    CRITICAL_SERVICES.contains(&name.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_windows_processes_are_protected_in_any_case() {
        for name in [
            "csrss.exe",
            "CSRSS.EXE",
            "System",
            "lsass.exe",
            "winlogon.exe",
        ] {
            assert!(is_critical_process(name, 500, 9999), "{name}");
        }
    }

    #[test]
    fn low_pids_and_fluxcare_itself_are_protected() {
        assert!(is_critical_process("anything.exe", 0, 9999));
        assert!(is_critical_process("anything.exe", 4, 9999));
        assert!(is_critical_process("fluxcare.exe", 1234, 1234));
    }

    #[test]
    fn ordinary_programs_can_be_ended() {
        assert!(!is_critical_process("notepad.exe", 5000, 9999));
        assert!(!is_critical_process("chrome.exe", 5001, 9999));
    }

    #[test]
    fn critical_services_are_matched_case_insensitively() {
        assert!(is_critical_service("RpcSs"));
        assert!(is_critical_service("EventLog"));
        assert!(!is_critical_service("Spooler"));
        assert!(!is_critical_service("WSearch"));
    }
}
