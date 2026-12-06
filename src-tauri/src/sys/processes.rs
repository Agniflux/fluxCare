//! Process list and ending a process, with the Windows API.

use std::collections::HashMap;

use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM};
use windows::Win32::Security::{
    GetTokenInformation, LookupAccountSidW, TokenElevation, TokenUser, SID_NAME_USE,
    TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetPriorityClass, GetProcessAffinityMask, GetProcessHandleCount,
    GetProcessIoCounters, GetProcessTimes, OpenProcess, OpenProcessToken,
    QueryFullProcessImageNameW, SetPriorityClass, SetProcessAffinityMask, TerminateProcess,
    ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS,
    IDLE_PRIORITY_CLASS, IO_COUNTERS, NORMAL_PRIORITY_CLASS, PROCESS_ACCESS_RIGHTS,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsHungAppWindow,
    IsWindowVisible, GW_OWNER, SW_SHOWNORMAL,
};

/// Closes a handle when dropped.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle was returned by the API that created this guard.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// One row of the system process snapshot.
#[derive(Debug, Clone)]
pub struct Entry {
    pub pid: u32,
    pub parent_pid: u32,
    pub threads: u32,
    pub name: String,
}

/// What can be read about one process. Every field is optional because
/// Windows refuses access to protected processes.
#[derive(Debug, Clone, Default)]
pub struct Details {
    pub path: Option<String>,
    pub user: Option<String>,
    pub memory_bytes: Option<u64>,
    /// Kernel plus user CPU time, in 100 ns units.
    pub cpu_time: Option<u64>,
    /// Creation time (FILETIME), which identifies the process together with its pid.
    pub created: Option<u64>,
    /// "idle", "below_normal", "normal", "above_normal", "high" or "realtime".
    pub priority: Option<&'static str>,
    pub handles: Option<u32>,
    /// Bytes read plus written since the process started.
    pub io_bytes: Option<u64>,
    /// CPUs the process may run on, one bit per logical processor.
    pub affinity: Option<u64>,
}

/// Priority levels fluxCare lets the user choose. Real-time is never offered.
pub const PRIORITIES: [&str; 5] = ["idle", "below_normal", "normal", "above_normal", "high"];

fn priority_name(class: u32) -> Option<&'static str> {
    Some(match class {
        c if c == IDLE_PRIORITY_CLASS.0 => "idle",
        c if c == BELOW_NORMAL_PRIORITY_CLASS.0 => "below_normal",
        c if c == NORMAL_PRIORITY_CLASS.0 => "normal",
        c if c == ABOVE_NORMAL_PRIORITY_CLASS.0 => "above_normal",
        c if c == HIGH_PRIORITY_CLASS.0 => "high",
        0x100 => "realtime",
        _ => return None,
    })
}

fn filetime(ft: FILETIME) -> u64 {
    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
}

fn wide_to_string(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

pub fn enumerate() -> Result<Vec<Entry>, String> {
    // SAFETY: the snapshot handle is closed by the guard; `entry` is a valid
    // PROCESSENTRY32W with `dwSize` set as the API requires.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
            .map_err(|e| format!("could not list processes: {e}"))?;
        let _guard = Handle(snapshot);
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut list = Vec::new();
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                list.push(Entry {
                    pid: entry.th32ProcessID,
                    parent_pid: entry.th32ParentProcessID,
                    threads: entry.cntThreads,
                    name: wide_to_string(&entry.szExeFile),
                });
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        Ok(list)
    }
}

fn user_of(process: HANDLE) -> Option<String> {
    // SAFETY: buffers are sized from the sizes Windows reports, and the token
    // handle is closed by the guard.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let _guard = Handle(token);
        let mut needed = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
        if needed == 0 {
            return None;
        }
        let mut buffer = vec![0u8; needed as usize];
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
        .ok()?;
        let sid = (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        let (mut name_len, mut domain_len) = (256u32, 256u32);
        let mut name = vec![0u16; name_len as usize];
        let mut domain = vec![0u16; domain_len as usize];
        let mut kind = SID_NAME_USE::default();
        LookupAccountSidW(
            PCWSTR::null(),
            sid,
            Some(PWSTR(name.as_mut_ptr())),
            &mut name_len,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut domain_len,
            &mut kind,
        )
        .ok()?;
        let (name, domain) = (wide_to_string(&name), wide_to_string(&domain));
        Some(if domain.is_empty() {
            name
        } else {
            format!("{domain}\\{name}")
        })
    }
}

pub fn details(pid: u32) -> Details {
    // SAFETY: the process handle is closed by the guard and every out
    // parameter is a valid local.
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return Details::default();
        };
        let _guard = Handle(process);
        let mut out = Details::default();

        let mut path = vec![0u16; 1024];
        let mut len = path.len() as u32;
        if QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        )
        .is_ok()
        {
            out.path = Some(String::from_utf16_lossy(&path[..len as usize]));
        }

        let mut counters = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        if GetProcessMemoryInfo(process, &mut counters, counters.cb).is_ok() {
            out.memory_bytes = Some(counters.WorkingSetSize as u64);
        }

        let (mut created, mut exited, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        if GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user).is_ok() {
            out.created = Some(filetime(created));
            out.cpu_time = Some(filetime(kernel) + filetime(user));
        }
        out.user = user_of(process);
        let class = GetPriorityClass(process);
        if class != 0 {
            out.priority = priority_name(class);
        }
        let mut handles = 0u32;
        if GetProcessHandleCount(process, &mut handles).is_ok() {
            out.handles = Some(handles);
        }
        let mut io = IO_COUNTERS::default();
        if GetProcessIoCounters(process, &mut io).is_ok() {
            out.io_bytes = Some(io.ReadTransferCount.saturating_add(io.WriteTransferCount));
        }
        let (mut mine, mut system) = (0usize, 0usize);
        if GetProcessAffinityMask(process, &mut mine, &mut system).is_ok() {
            out.affinity = Some(mine as u64);
        }
        out
    }
}

/// Ends the process, but only if it is still the same one: its creation time
/// must match `expected_created`, so a reused pid is never ended by mistake.
pub fn terminate(pid: u32, expected_created: u64) -> Result<(), String> {
    // SAFETY: the process handle is closed by the guard.
    unsafe {
        let process = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .map_err(|e| {
                if e.code().0 as u32 == 0x8007_0005 {
                    "Windows did not allow it (access denied). It may be protected or run as another user."
                        .to_string()
                } else {
                    format!("could not open the process: {e}")
                }
            })?;
        let _guard = Handle(process);
        let (mut created, mut exited, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user)
            .map_err(|e| format!("could not check the process: {e}"))?;
        if filetime(created) != expected_created {
            return Err(
                "That process has already ended and its number was reused. Refresh the list."
                    .into(),
            );
        }
        TerminateProcess(process, 1).map_err(|e| format!("could not end the process: {e}"))
    }
}

/// Opens a process for `access` only if it is still the one that was shown.
fn open_checked(
    pid: u32,
    expected_created: u64,
    access: PROCESS_ACCESS_RIGHTS,
) -> Result<Handle, String> {
    // SAFETY: the handle is owned by the returned guard.
    unsafe {
        let process = OpenProcess(access | PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .map_err(|e| {
                if e.code().0 as u32 == 0x8007_0005 {
                    "Windows did not allow it (access denied). It may be protected or run as another user."
                        .to_string()
                } else {
                    format!("could not open the process: {e}")
                }
            })?;
        let guard = Handle(process);
        let (mut created, mut exited, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user)
            .map_err(|e| format!("could not check the process: {e}"))?;
        if filetime(created) != expected_created {
            return Err(
                "That process has already ended and its number was reused. Refresh the list."
                    .into(),
            );
        }
        Ok(guard)
    }
}

/// Sets the priority class of the process (one of [`PRIORITIES`]).
pub fn set_priority(pid: u32, expected_created: u64, priority: &str) -> Result<(), String> {
    let class = match priority {
        "idle" => IDLE_PRIORITY_CLASS,
        "below_normal" => BELOW_NORMAL_PRIORITY_CLASS,
        "normal" => NORMAL_PRIORITY_CLASS,
        "above_normal" => ABOVE_NORMAL_PRIORITY_CLASS,
        "high" => HIGH_PRIORITY_CLASS,
        _ => return Err("That priority is not available.".into()),
    };
    let process = open_checked(pid, expected_created, PROCESS_SET_INFORMATION)?;
    // SAFETY: valid handle owned by the guard.
    unsafe { SetPriorityClass(process.0, class) }
        .map_err(|e| format!("could not change the priority: {e}"))
}

/// Limits the process to the CPUs in `mask`. The mask must be non-empty and
/// inside the system's CPUs.
pub fn set_affinity(pid: u32, expected_created: u64, mask: u64) -> Result<(), String> {
    let process = open_checked(pid, expected_created, PROCESS_SET_INFORMATION)?;
    // SAFETY: valid handle owned by the guard; out parameters are locals.
    unsafe {
        let (mut mine, mut system) = (0usize, 0usize);
        GetProcessAffinityMask(process.0, &mut mine, &mut system)
            .map_err(|e| format!("could not read the CPU settings: {e}"))?;
        if mask == 0 || mask & !(system as u64) != 0 {
            return Err("Choose at least one CPU that this PC has.".into());
        }
        SetProcessAffinityMask(process.0, mask as usize)
            .map_err(|e| format!("could not change the CPUs: {e}"))
    }
}

/// Process ids that own a visible, titled top-level window, mapped to whether
/// Windows reports that window as not responding.
pub fn window_owners() -> HashMap<u32, bool> {
    unsafe extern "system" fn visit(window: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam is the pointer to the map passed to EnumWindows below.
        unsafe {
            let map = &mut *(lparam.0 as *mut HashMap<u32, bool>);
            if IsWindowVisible(window).as_bool()
                && GetWindow(window, GW_OWNER).map_or(true, |w| w.0.is_null())
                && GetWindowTextLengthW(window) > 0
            {
                let mut pid = 0u32;
                GetWindowThreadProcessId(window, Some(&mut pid));
                if pid != 0 {
                    let hung = IsHungAppWindow(window).as_bool();
                    let slot = map.entry(pid).or_insert(false);
                    *slot |= hung;
                }
            }
        }
        BOOL(1)
    }
    let mut map: HashMap<u32, bool> = HashMap::new();
    // SAFETY: the callback only runs during this call, while `map` is alive.
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut map as *mut _ as isize));
    }
    map
}

/// Shows the program's file in Explorer.
pub fn open_location(path: &str) -> Result<(), String> {
    if !std::path::Path::new(path).is_file() {
        return Err("The program file could not be found.".into());
    }
    let args = format!("/select,\"{path}\"");
    // SAFETY: plain ShellExecuteW call with owned strings that outlive it.
    let result = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from("explorer.exe"),
            &HSTRING::from(args.as_str()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err("Explorer could not be opened.".into())
    }
}

/// Opens one of Windows' own management windows. Only the two names below are
/// accepted; JavaScript never supplies a program path.
pub fn open_windows_tool(tool: &str) -> Result<(), String> {
    let file = match tool {
        "services" => "services.msc",
        "event_viewer" => "eventvwr.msc",
        "windows_update" => "ms-settings:windowsupdate",
        "device_manager" => "devmgmt.msc",
        _ => return Err("That tool is not available.".into()),
    };
    // SAFETY: plain ShellExecuteW call with owned strings that outlive it.
    let result = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from(file),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err("Windows could not open that tool.".into())
    }
}

/// Whether fluxCare itself runs with administrator rights.
pub fn is_elevated() -> bool {
    // SAFETY: the token handle is closed by the guard.
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let _guard = Handle(token);
        let mut info = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut info as *mut TOKEN_ELEVATION).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
        .is_ok()
            && info.TokenIsElevated != 0
    }
}

/// Starts a new copy of fluxCare with administrator rights (Windows shows its
/// own prompt). The caller closes this copy afterwards.
pub fn relaunch_as_admin() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("could not find fluxCare: {e}"))?;
    // SAFETY: plain ShellExecuteW call with owned strings that outlive it.
    let result = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("runas"),
            &HSTRING::from(exe.to_string_lossy().as_ref()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err("Administrator rights were not granted, so fluxCare stays as it is.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_this_process_with_details() {
        let own = std::process::id();
        let list = enumerate().unwrap();
        let me = list
            .iter()
            .find(|e| e.pid == own)
            .expect("own process listed");
        assert!(me.threads >= 1);
        let d = details(own);
        assert!(d.path.is_some());
        assert!(d.memory_bytes.unwrap_or(0) > 0);
        assert!(d.created.is_some());
        assert!(d.user.is_some());
    }

    #[test]
    fn own_process_reports_priority_handles_and_affinity() {
        let d = details(std::process::id());
        assert!(d.priority.is_some());
        assert!(d.handles.unwrap_or(0) > 0);
        assert!(d.affinity.unwrap_or(0) != 0);
    }

    #[test]
    fn priority_and_affinity_changes_check_identity_and_input() {
        let mut child = std::process::Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .spawn()
            .unwrap();
        let pid = child.id();
        let d = details(pid);
        let created = d.created.expect("child readable");
        assert!(set_priority(pid, created + 1, "idle").is_err());
        assert!(set_priority(pid, created, "realtime").is_err());
        set_priority(pid, created, "below_normal").unwrap();
        assert_eq!(details(pid).priority, Some("below_normal"));
        assert!(set_affinity(pid, created, 0).is_err());
        let current = d.affinity.unwrap();
        set_affinity(pid, created, current).unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn a_wrong_start_key_is_refused_without_ending_anything() {
        // Our own pid with a wrong creation time: must fail the identity check.
        let err = terminate(std::process::id(), 1).unwrap_err();
        assert!(err.contains("already ended"), "{err}");
    }

    #[test]
    fn ending_a_child_process_works_and_checks_identity() {
        let mut child = std::process::Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .spawn()
            .unwrap();
        let pid = child.id();
        let created = details(pid).created.expect("child readable");
        assert!(terminate(pid, created + 1).is_err());
        terminate(pid, created).unwrap();
        assert!(child.wait().is_ok());
    }
}
