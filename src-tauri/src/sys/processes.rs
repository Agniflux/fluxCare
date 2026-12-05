//! Process list and ending a process, with the Windows API.

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::Security::{
    GetTokenInformation, LookupAccountSidW, TokenUser, SID_NAME_USE, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, TerminateProcess,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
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
