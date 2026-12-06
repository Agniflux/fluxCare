//! Two user-started clean-up tools that cannot be undone: clearing Windows
//! event logs and deleting saved credentials. Passwords are never read: the
//! credential list holds only a target name, a type and a user name.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use serde::Serialize;
use windows::core::HSTRING;
use windows::Win32::Security::Credentials::{
    CredDeleteW, CredEnumerateW, CredFree, CREDENTIALW, CRED_ENUMERATE_FLAGS, CRED_TYPE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The only event logs fluxCare clears. The Security log is an audit trail and
/// is left alone.
pub const EVENT_LOGS: [&str; 3] = ["Application", "System", "Setup"];

pub fn is_known_log(name: &str) -> bool {
    EVENT_LOGS.contains(&name)
}

/// Clears one event log with Windows' own `wevtutil`. Needs administrator rights.
pub fn clear_event_log(name: &str) -> Result<(), String> {
    if !is_known_log(name) {
        return Err("That log is not available.".into());
    }
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let exe = PathBuf::from(root).join("System32").join("wevtutil.exe");
    let output = Command::new(exe)
        .args(["cl", name])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Windows' log tool could not start: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err("Windows could not clear this log. It needs administrator rights.".into())
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Credential {
    /// `<type>|<target>`, used to pick an entry.
    pub id: String,
    pub target: String,
    pub user: Option<String>,
    pub kind: String,
}

fn kind_label(kind: u32) -> &'static str {
    match kind {
        1 => "Generic",
        2 => "Windows domain",
        3 => "Domain certificate",
        4 => "Domain visible password",
        5 => "Generic certificate",
        6 => "Extended domain",
        _ => "Other",
    }
}

fn wide(ptr: windows::core::PWSTR) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: Windows returns NUL-terminated strings that stay valid until CredFree.
    let text = unsafe { ptr.to_string() }.ok()?;
    (!text.is_empty()).then_some(text)
}

/// Saved credentials of the current user: names only, never the secret.
pub fn list_credentials() -> Vec<Credential> {
    let mut count = 0u32;
    let mut list: *mut *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: valid out pointers; the buffer is freed below.
    let status = unsafe {
        CredEnumerateW(
            windows::core::PCWSTR::null(),
            Some(CRED_ENUMERATE_FLAGS(0)),
            &mut count,
            &mut list,
        )
    };
    if status.is_err() || list.is_null() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..count as usize {
        // SAFETY: Windows returned `count` valid pointers.
        let cred = unsafe { &**list.add(i) };
        let Some(target) = wide(cred.TargetName) else {
            continue;
        };
        out.push(Credential {
            id: format!("{}|{target}", cred.Type.0),
            kind: kind_label(cred.Type.0).into(),
            user: wide(cred.UserName),
            target,
        });
    }
    // SAFETY: `list` came from CredEnumerateW and is freed once.
    unsafe { CredFree(list as *const _) };
    out.sort_by_key(|c| c.target.to_lowercase());
    out
}

/// Deletes one saved credential. The id must be in a fresh listing.
pub fn delete_credential(id: &str) -> Result<(), String> {
    let fresh = list_credentials();
    let found = fresh
        .iter()
        .find(|c| c.id == id)
        .ok_or("That entry is no longer saved.")?;
    let kind: u32 = id
        .split('|')
        .next()
        .and_then(|k| k.parse().ok())
        .ok_or("That entry is not valid.")?;
    // SAFETY: the target string outlives the call.
    unsafe { CredDeleteW(&HSTRING::from(found.target.as_str()), CRED_TYPE(kind), None) }
        .map_err(|e| e.message())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_three_logs_are_known() {
        assert!(is_known_log("Application"));
        assert!(!is_known_log("Security"));
        assert!(!is_known_log("Application /?"));
        assert!(clear_event_log("Security").is_err());
    }

    #[test]
    fn unknown_credentials_are_refused() {
        assert!(delete_credential("1|fluxcare-no-such-credential").is_err());
        assert!(delete_credential("garbage").is_err());
    }

    #[test]
    fn listing_never_panics_and_has_no_secrets_field() {
        let list = list_credentials();
        for c in list {
            assert!(c.id.contains('|'));
        }
    }

    #[test]
    fn kind_labels() {
        assert_eq!(kind_label(1), "Generic");
        assert_eq!(kind_label(99), "Other");
    }
}
