//! Programs that start with Windows: the Run keys and the Startup folders.
//!
//! Turning an entry off or on uses the same `StartupApproved` switch that Task
//! Manager and Windows Settings use. The Run value or shortcut itself is never
//! changed or deleted, so switching back restores the original exactly.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, KEY_WOW64_64KEY,
    REG_BINARY, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};

use crate::models::startup::{StartupChange, StartupEntry};
use crate::sys::known_folders::{known_folder, KnownFolder};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const STARTUP_SUB: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Values under a Run key.
    RunKey,
    /// Shortcuts and programs in a Startup folder.
    Folder,
}

/// One place Windows looks for startup programs.
#[derive(Debug, Clone)]
pub struct Source {
    pub id: &'static str,
    pub label: &'static str,
    pub all_users: bool,
    pub kind: Kind,
    pub root: HKEY,
    /// Run key (RunKey) — unused for folders.
    pub run_key: String,
    /// Where the on/off switch for this source lives (under the same root).
    pub approved_key: String,
    /// The folder, for `Kind::Folder`.
    pub folder: Option<PathBuf>,
}

pub fn sources() -> Vec<Source> {
    let approved = |leaf: &str| format!(r"{APPROVED}\{leaf}");
    let mut list = vec![
        Source {
            id: "hkcu_run",
            label: "Current user, Run key",
            all_users: false,
            kind: Kind::RunKey,
            root: HKEY_CURRENT_USER,
            run_key: RUN.into(),
            approved_key: approved("Run"),
            folder: None,
        },
        Source {
            id: "hklm_run",
            label: "All users, Run key",
            all_users: true,
            kind: Kind::RunKey,
            root: HKEY_LOCAL_MACHINE,
            run_key: RUN.into(),
            approved_key: approved("Run"),
            folder: None,
        },
        Source {
            id: "hklm_run32",
            label: "All users, Run key (32-bit programs)",
            all_users: true,
            kind: Kind::RunKey,
            root: HKEY_LOCAL_MACHINE,
            run_key: RUN32.into(),
            approved_key: approved("Run32"),
            folder: None,
        },
    ];
    if let Some(dir) = known_folder(KnownFolder::RoamingAppData) {
        list.push(Source {
            id: "user_folder",
            label: "Current user, Startup folder",
            all_users: false,
            kind: Kind::Folder,
            root: HKEY_CURRENT_USER,
            run_key: String::new(),
            approved_key: approved("StartupFolder"),
            folder: Some(dir.join(STARTUP_SUB)),
        });
    }
    if let Some(dir) = known_folder(KnownFolder::ProgramData) {
        list.push(Source {
            id: "common_folder",
            label: "All users, Startup folder",
            all_users: true,
            kind: Kind::Folder,
            root: HKEY_LOCAL_MACHINE,
            run_key: String::new(),
            approved_key: approved("StartupFolder"),
            folder: Some(dir.join(STARTUP_SUB)),
        });
    }
    list
}

// ---- Pure logic -----------------------------------------------------------

/// Windows stores 12 bytes per entry: an even first byte means on, an odd one
/// means off. No value at all means on.
pub fn is_enabled(bytes: Option<&[u8]>) -> bool {
    bytes
        .and_then(|b| b.first())
        .map_or(true, |first| first & 1 == 0)
}

/// The 12-byte value that turns an entry off (with the time) or on.
pub fn approval_bytes(enabled: bool, filetime_now: u64) -> [u8; 12] {
    let mut out = [0u8; 12];
    if enabled {
        out[0] = 0x02;
    } else {
        out[0] = 0x03;
        out[4..].copy_from_slice(&filetime_now.to_le_bytes());
    }
    out
}

fn filetime_now() -> u64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    (secs + 11_644_473_600) * 10_000_000
}

/// Replaces `%NAME%` with environment values. Unknown names stay as written.
pub fn expand_env(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 => match std::env::var(&after[..end]) {
                Ok(value) => {
                    out.push_str(&value);
                    rest = &after[end + 1..];
                }
                Err(_) => {
                    out.push('%');
                    rest = after;
                }
            },
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The program file named by a Run command line, or `None` if it cannot be told.
pub fn command_path(command: &str) -> Option<String> {
    let text = expand_env(command.trim());
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(rest) = text.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some(rest[..end].to_string());
    }
    let lower = text.to_ascii_lowercase();
    for ext in [".exe", ".bat", ".cmd", ".com", ".lnk", ".vbs", ".js"] {
        if let Some(i) = lower.find(ext) {
            return Some(text[..i + ext.len()].to_string());
        }
    }
    text.split_whitespace().next().map(str::to_string)
}

// ---- Registry plumbing ----------------------------------------------------

pub(crate) struct Key(pub(crate) HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by the registry API and is closed once.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

pub(crate) fn open(root: HKEY, subkey: &str, write: bool) -> Result<Key, windows::core::Error> {
    let mut key = HKEY::default();
    let access = if write { KEY_SET_VALUE } else { KEY_READ } | KEY_WOW64_64KEY;
    // SAFETY: `key` is a valid out pointer; the string outlives the call.
    unsafe { RegOpenKeyExW(root, &HSTRING::from(subkey), None, access, &mut key) }.ok()?;
    Ok(Key(key))
}

pub(crate) fn utf16_to_string(bytes: &[u8]) -> String {
    let wide: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect();
    String::from_utf16_lossy(&wide)
        .trim_end_matches('\0')
        .to_string()
}

/// Every value of a key: name, type, raw bytes.
pub(crate) fn enum_values(key: &Key) -> Vec<(String, REG_VALUE_TYPE, Vec<u8>)> {
    let mut out = Vec::new();
    let mut name = vec![0u16; 16_384];
    let mut data = vec![0u8; 4096];
    let mut index = 0u32;
    loop {
        let mut name_len = name.len() as u32;
        let mut data_len = data.len() as u32;
        let mut kind = 0u32;
        // SAFETY: the buffers are valid for the lengths passed in.
        let status = unsafe {
            RegEnumValueW(
                key.0,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &mut name_len,
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut data_len),
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            break;
        }
        if status == ERROR_MORE_DATA {
            data.resize((data_len as usize).max(data.len() * 2), 0);
            continue;
        }
        if status.is_err() {
            break;
        }
        out.push((
            String::from_utf16_lossy(&name[..name_len as usize]),
            REG_VALUE_TYPE(kind),
            data[..data_len as usize].to_vec(),
        ));
        index += 1;
    }
    out
}

fn read_binary(root: HKEY, subkey: &str, value: &str) -> Option<Vec<u8>> {
    let key = open(root, subkey, false).ok()?;
    let name = HSTRING::from(value);
    let mut size = 0u32;
    // SAFETY: first call only asks for the size.
    let status = unsafe { RegQueryValueExW(key.0, &name, None, None, None, Some(&mut size)) };
    if status.is_err() || size == 0 {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    // SAFETY: the buffer is `size` bytes long.
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            &name,
            None,
            None,
            Some(buffer.as_mut_ptr()),
            Some(&mut size),
        )
    };
    status.is_ok().then(|| {
        buffer.truncate(size as usize);
        buffer
    })
}

fn write_binary(root: HKEY, subkey: &str, value: &str, bytes: &[u8]) -> Result<(), String> {
    let mut key = HKEY::default();
    // SAFETY: valid out pointer; strings outlive the call.
    let status = unsafe {
        RegCreateKeyExW(
            root,
            &HSTRING::from(subkey),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_WOW64_64KEY,
            None,
            &mut key,
            None,
        )
    };
    if status == ERROR_ACCESS_DENIED {
        return Err(ADMIN_NEEDED.to_string());
    }
    status.ok().map_err(|e| e.message())?;
    let key = Key(key);
    // SAFETY: the key is open for writing; the data slice is valid.
    let status =
        unsafe { RegSetValueExW(key.0, &HSTRING::from(value), None, REG_BINARY, Some(bytes)) };
    if status == ERROR_ACCESS_DENIED {
        return Err(ADMIN_NEEDED.to_string());
    }
    status.ok().map_err(|e| e.message())
}

const ADMIN_NEEDED: &str =
    "Windows needs administrator rights to change this entry. Start fluxCare as administrator and try again.";

// ---- Publisher --------------------------------------------------------------

/// The company name from a program's version information, if it has one.
pub(crate) fn publisher_of(path: &Path) -> Option<String> {
    let file = HSTRING::from(path.as_os_str());
    // SAFETY: standard version-info calls; buffers are sized by the API.
    unsafe {
        let size = GetFileVersionInfoSizeW(&file, None);
        if size == 0 || size > 4 * 1024 * 1024 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, None, size, block.as_mut_ptr().cast()).ok()?;
        let mut codes: Vec<String> = Vec::new();
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        if VerQueryValueW(
            block.as_ptr().cast(),
            &HSTRING::from(r"\VarFileInfo\Translation"),
            &mut ptr,
            &mut len,
        )
        .as_bool()
            && len >= 4
        {
            let pair = std::slice::from_raw_parts(ptr as *const u16, 2);
            codes.push(format!("{:04x}{:04x}", pair[0], pair[1]));
        }
        codes.push("040904b0".into());
        codes.push("040904e4".into());
        for code in codes {
            let query = HSTRING::from(format!(r"\StringFileInfo\{code}\CompanyName"));
            let mut ptr = std::ptr::null_mut();
            let mut len = 0u32;
            if VerQueryValueW(block.as_ptr().cast(), &query, &mut ptr, &mut len).as_bool()
                && len > 1
            {
                let text = std::slice::from_raw_parts(ptr as *const u16, len as usize);
                let text = String::from_utf16_lossy(text);
                let text = text.trim_end_matches('\0').trim();
                if !text.is_empty() {
                    return Some(text.to_string());
                }
            }
        }
    }
    None
}

// ---- Reading ----------------------------------------------------------------

fn entry_id(source: &Source, name: &str) -> String {
    format!("{}|{}", source.id, name)
}

fn build(source: &Source, name: &str, command: String, approved: &[u8]) -> StartupEntry {
    let path = command_path(&command);
    let on_disk = path.as_deref().map(Path::new);
    let exists = on_disk.map(Path::exists);
    let is_exe = on_disk
        .and_then(|p| p.extension())
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    StartupEntry {
        id: entry_id(source, name),
        name: name.to_string(),
        command,
        publisher: if is_exe {
            on_disk.and_then(publisher_of)
        } else {
            None
        },
        file_exists: exists,
        source: source.label.to_string(),
        all_users: source.all_users,
        enabled: is_enabled(Some(approved).filter(|b| !b.is_empty())),
    }
}

fn read_source(source: &Source) -> Vec<StartupEntry> {
    let approved_key = open(source.root, &source.approved_key, false).ok();
    let approved: Vec<(String, Vec<u8>)> = approved_key
        .as_ref()
        .map(|k| enum_values(k).into_iter().map(|(n, _, d)| (n, d)).collect())
        .unwrap_or_default();
    let flag = |name: &str| -> Vec<u8> {
        approved
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, d)| d.clone())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    match source.kind {
        Kind::RunKey => {
            let Ok(key) = open(source.root, &source.run_key, false) else {
                return out;
            };
            for (name, kind, data) in enum_values(&key) {
                if kind != REG_SZ && kind != REG_EXPAND_SZ {
                    continue;
                }
                let command = utf16_to_string(&data);
                if name.is_empty() || command.trim().is_empty() {
                    continue;
                }
                out.push(build(source, &name, command, &flag(&name)));
            }
        }
        Kind::Folder => {
            let Some(dir) = &source.folder else {
                return out;
            };
            let Ok(entries) = fs::read_dir(dir) else {
                return out;
            };
            for entry in entries.flatten() {
                let Ok(meta) = entry.metadata() else { continue };
                let file_name = entry.file_name().to_string_lossy().into_owned();
                if !meta.is_file() || file_name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let display = Path::new(&file_name)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| file_name.clone());
                let mut item = build(
                    source,
                    &file_name,
                    entry.path().display().to_string(),
                    &flag(&file_name),
                );
                item.name = display;
                out.push(item);
            }
        }
    }
    out
}

/// Every startup entry, sorted by name. Read-only.
pub fn list() -> Vec<StartupEntry> {
    let mut all: Vec<StartupEntry> = sources().iter().flat_map(read_source).collect();
    all.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    all
}

/// Result of a change: what the switch held before, so it can be logged.
pub struct Changed {
    pub name: String,
    pub source: String,
    pub before: String,
}

/// Turns one entry on or off. The id must be one that exists right now.
pub fn set_enabled(id: &str, enabled: bool) -> Result<Changed, String> {
    let (source_id, value_name) = id.split_once('|').ok_or("invalid entry")?;
    let source = sources()
        .into_iter()
        .find(|s| s.id == source_id)
        .ok_or("That entry does not exist.")?;
    let entry = read_source(&source)
        .into_iter()
        .find(|e| e.id == id)
        .ok_or("That entry no longer exists. Refresh the list.")?;
    // The switch is named after the Run value, or the file name for folder entries.
    let switch_name = value_name.to_string();
    let before = read_binary(source.root, &source.approved_key, &switch_name)
        .map(|b| b.iter().map(|x| format!("{x:02x}")).collect::<String>())
        .unwrap_or_else(|| "none".into());
    write_binary(
        source.root,
        &source.approved_key,
        &switch_name,
        &approval_bytes(enabled, filetime_now()),
    )?;
    Ok(Changed {
        name: entry.name,
        source: source.label.to_string(),
        before,
    })
}

/// Whether the switch bytes logged as hex (or `none`) meant "on".
pub fn hex_was_enabled(hex: &str) -> bool {
    if hex == "none" {
        return true;
    }
    hex.get(0..2)
        .and_then(|h| u8::from_str_radix(h, 16).ok())
        .map_or(true, |b| b & 1 == 0)
}

/// Parses the change log (tab separated), newest first. Lines without an id
/// or in an unexpected shape are ignored.
pub fn parse_changes(text: &str, limit: usize) -> Vec<StartupChange> {
    let mut out: Vec<StartupChange> = text
        .lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 6 {
                return None;
            }
            let id = f[5].strip_prefix("id=")?;
            let before = f[4].strip_prefix("before=")?;
            Some(StartupChange {
                at_unix: f[0].parse().ok()?,
                id: id.to_string(),
                name: f[2].to_string(),
                source: f[1].to_string(),
                enabled: f[3] == "on",
                was_enabled: hex_was_enabled(before),
            })
        })
        .collect();
    out.reverse();
    out.truncate(limit);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_log_round_trip() {
        assert!(hex_was_enabled("none"));
        assert!(hex_was_enabled("020000000000000000000000"));
        assert!(!hex_was_enabled("030000000000000000000000"));
        let log = [
            "5\tCurrent user, Run key\tAlpha\toff\tbefore=none\tid=hkcu_run|Alpha",
            "bad line",
            "9\tCurrent user, Run key\tAlpha\ton\tbefore=03000000\tid=hkcu_run|Alpha",
            "7\tx\ty\toff\tbefore=none",
        ]
        .join("\n");
        let got = parse_changes(&log, 10);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].at_unix, 9);
        assert!(got[0].enabled && !got[0].was_enabled);
        assert!(!got[1].enabled && got[1].was_enabled);
        assert_eq!(parse_changes(&log, 1).len(), 1);
    }

    #[test]
    fn approval_flag_semantics() {
        assert!(is_enabled(None));
        assert!(is_enabled(Some(&[])));
        assert!(is_enabled(Some(&[0x02, 0, 0, 0])));
        assert!(is_enabled(Some(&[0x06, 0, 0, 0])));
        assert!(!is_enabled(Some(&[0x03, 0, 0, 0])));
        assert!(!is_enabled(Some(&[0x07, 0, 0, 0])));
    }

    #[test]
    fn approval_bytes_round_trip() {
        let off = approval_bytes(false, 0x0102_0304_0506_0708);
        assert_eq!(off.len(), 12);
        assert!(!is_enabled(Some(&off)));
        assert_eq!(&off[4..], &0x0102_0304_0506_0708u64.to_le_bytes());
        let on = approval_bytes(true, 5);
        assert!(is_enabled(Some(&on)));
        assert_eq!(&on[4..], &[0u8; 8]);
    }

    #[test]
    fn command_paths() {
        assert_eq!(
            command_path(r#""C:\Program Files\A B\a.exe" --silent"#).as_deref(),
            Some(r"C:\Program Files\A B\a.exe")
        );
        assert_eq!(
            command_path(r"C:\Tools\a.exe /min").as_deref(),
            Some(r"C:\Tools\a.exe")
        );
        assert_eq!(command_path("   "), None);
        assert_eq!(command_path("notepad").as_deref(), Some("notepad"));
    }

    #[test]
    fn env_expansion_leaves_unknown_names() {
        std::env::set_var("FLUXCARE_TEST_X", "abc");
        assert_eq!(expand_env(r"%FLUXCARE_TEST_X%\z"), r"abc\z");
        assert_eq!(expand_env("%NOPE_NOT_SET_1%\\z"), "%NOPE_NOT_SET_1%\\z");
        assert_eq!(expand_env("100%"), "100%");
    }

    fn test_source(tag: &str) -> Source {
        let base = format!(r"Software\fluxCare\Test\{tag}");
        Source {
            id: "test",
            label: "Test",
            all_users: false,
            kind: Kind::RunKey,
            root: HKEY_CURRENT_USER,
            run_key: format!(r"{base}\Run"),
            approved_key: format!(r"{base}\Approved"),
            folder: None,
        }
    }

    fn put_string(root: HKEY, subkey: &str, name: &str, text: &str) {
        let mut key = HKEY::default();
        // SAFETY (test helper): valid out pointer; strings outlive the calls.
        unsafe {
            RegCreateKeyExW(
                root,
                &HSTRING::from(subkey),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut key,
                None,
            )
            .ok()
            .unwrap();
            let wide: Vec<u8> = text
                .encode_utf16()
                .chain(std::iter::once(0))
                .flat_map(u16::to_le_bytes)
                .collect();
            RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(&wide))
                .ok()
                .unwrap();
            let _ = RegCloseKey(key);
        }
    }

    fn cleanup(tag: &str) {
        use windows::Win32::System::Registry::RegDeleteTreeW;
        // SAFETY (test helper): deletes only the test key created by this test.
        unsafe {
            let _ = RegDeleteTreeW(
                HKEY_CURRENT_USER,
                &HSTRING::from(format!(r"Software\fluxCare\Test\{tag}")),
            );
        }
    }

    #[test]
    fn reads_run_values_and_switch_state_from_a_test_key() {
        let tag = "startup-read";
        cleanup(tag);
        let src = test_source(tag);
        put_string(src.root, &src.run_key, "Alpha", r#""C:\Nope\alpha.exe" -x"#);
        put_string(src.root, &src.run_key, "Beta", r"C:\Nope\beta.exe");
        write_binary(
            src.root,
            &src.approved_key,
            "Beta",
            &approval_bytes(false, 1),
        )
        .unwrap();
        let mut found = read_source(&src);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        cleanup(tag);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "Alpha");
        assert!(found[0].enabled);
        assert_eq!(found[0].file_exists, Some(false));
        assert_eq!(found[1].name, "Beta");
        assert!(!found[1].enabled);
        assert_eq!(found[1].id, "test|Beta");
    }

    #[test]
    fn switch_write_is_read_back() {
        let tag = "startup-switch";
        cleanup(tag);
        let src = test_source(tag);
        write_binary(src.root, &src.approved_key, "X", &approval_bytes(false, 9)).unwrap();
        let bytes = read_binary(src.root, &src.approved_key, "X").unwrap();
        assert!(!is_enabled(Some(&bytes)));
        write_binary(src.root, &src.approved_key, "X", &approval_bytes(true, 0)).unwrap();
        let bytes = read_binary(src.root, &src.approved_key, "X").unwrap();
        assert!(is_enabled(Some(&bytes)));
        cleanup(tag);
    }

    #[test]
    fn unknown_ids_are_refused() {
        assert!(set_enabled("nonsense", true).is_err());
        assert!(set_enabled("nope|x", true).is_err());
        assert!(set_enabled("hkcu_run|__fluxcare_no_such_entry__", true).is_err());
    }

    #[test]
    fn listing_the_real_machine_does_not_panic() {
        for entry in list() {
            assert!(!entry.id.is_empty());
        }
    }

    #[test]
    fn publisher_of_a_system_program() {
        let notepad = Path::new(r"C:\Windows\System32\notepad.exe");
        if notepad.exists() {
            assert!(publisher_of(notepad).is_some_and(|p| p.contains("Microsoft")));
        }
    }
}
