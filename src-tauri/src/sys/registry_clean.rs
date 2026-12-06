//! Registry check (Phase 8.5, owner-approved). It looks for four kinds of
//! leftovers that point at files that no longer exist, shows every key, writes
//! a `.reg` backup before changing anything, and can restore a backup.
//!
//! Only these places are ever read or changed:
//! - `App Paths` (a shortcut that lets Windows start a program by name),
//! - the `Run` keys (startup entries whose program is gone),
//! - the `Fonts` list (font entries whose file is gone),
//! - the `MuiCache` (names remembered for programs that are gone).
//!
//! A key or value is only offered when its file is certainly missing: the drive
//! is present and Windows answers "not found". Nothing here runs by itself.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use windows::core::HSTRING;
use windows::Win32::System::Registry::{
    RegDeleteKeyExW, RegDeleteValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY,
};

use crate::sys::apps::sub_keys;
use crate::sys::startup::{command_path, enum_values, expand_env, open, utf16_to_string};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const APP_PATHS: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const FONTS: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";
const MUI: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";

pub const CHECK_APP_PATHS: &str = "reg.app-paths";
pub const CHECK_STARTUP: &str = "reg.startup-missing";
pub const CHECK_FONTS: &str = "reg.fonts";
pub const CHECK_MUI: &str = "reg.mui-cache";
pub const CHECKS: [&str; 4] = [CHECK_APP_PATHS, CHECK_STARTUP, CHECK_FONTS, CHECK_MUI];

/// How many backup sets are kept. Older ones are removed when a new one is made.
pub const KEEP_BACKUPS: usize = 20;

/// One registry key or value that points at a missing file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub check: String,
    /// "HKCU" or "HKLM".
    pub hive: String,
    pub key: String,
    /// `None` means the whole key (an App Paths entry); otherwise one value.
    pub value: Option<String>,
    /// The program or file that is missing.
    pub missing: String,
    /// Short name for the list.
    pub name: String,
    pub needs_admin: bool,
}

fn root_of(hive: &str) -> Option<HKEY> {
    match hive {
        "HKCU" => Some(HKEY_CURRENT_USER),
        "HKLM" => Some(HKEY_LOCAL_MACHINE),
        _ => None,
    }
}

fn make_item(
    check: &str,
    hive: &str,
    key: &str,
    value: Option<&str>,
    missing: &Path,
    name: &str,
) -> Item {
    Item {
        id: format!("{check}|{hive}|{key}|{}", value.unwrap_or("")),
        check: check.into(),
        hive: hive.into(),
        key: key.into(),
        value: value.map(str::to_string),
        missing: missing.display().to_string(),
        name: name.into(),
        needs_admin: hive == "HKLM",
    }
}

/// The file a registry text points at, but only if it is certainly missing:
/// an absolute local path, on a drive that exists, that Windows says is not
/// there. Anything unclear (network paths, absent drives, access denied) is not
/// reported.
pub fn certainly_missing(text: &str) -> Option<PathBuf> {
    let expanded = expand_env(text.trim().trim_matches('"'));
    let expanded = expanded.trim().trim_matches('"').to_string();
    if expanded.is_empty() || expanded.contains('%') || expanded.starts_with(r"\\") {
        return None;
    }
    let path = PathBuf::from(&expanded);
    if !path.is_absolute() {
        return None;
    }
    let root = path.ancestors().last()?;
    if !matches!(root.try_exists(), Ok(true)) {
        return None;
    }
    matches!(path.try_exists(), Ok(false)).then_some(path)
}

/// `C:\x\y.exe.FriendlyAppName` -> `C:\x\y.exe` (MuiCache value names).
pub fn mui_target(name: &str) -> Option<&str> {
    let (path, suffix) = name.rsplit_once('.')?;
    matches!(suffix, "FriendlyAppName" | "ApplicationCompany").then_some(path)
}

fn text_of(bytes: &[u8]) -> String {
    utf16_to_string(bytes)
}

fn scan_app_paths(root: HKEY, hive: &str, base: &str, out: &mut Vec<Item>) {
    for sub in sub_keys(root, base) {
        let key = format!(r"{base}\{sub}");
        let Ok(opened) = open(root, &key, false) else {
            continue;
        };
        let default = enum_values(&opened)
            .into_iter()
            .find(|(name, _, _)| name.is_empty())
            .map(|(_, _, data)| text_of(&data));
        let Some(target) = default else { continue };
        if let Some(missing) = certainly_missing(&target) {
            out.push(make_item(CHECK_APP_PATHS, hive, &key, None, &missing, &sub));
        }
    }
}

fn scan_run(root: HKEY, hive: &str, key: &str, out: &mut Vec<Item>) {
    let Ok(opened) = open(root, key, false) else {
        return;
    };
    for (name, _, data) in enum_values(&opened) {
        let Some(program) = command_path(&text_of(&data)) else {
            continue;
        };
        if let Some(missing) = certainly_missing(&program) {
            out.push(make_item(
                CHECK_STARTUP,
                hive,
                key,
                Some(&name),
                &missing,
                &name,
            ));
        }
    }
}

fn scan_fonts(root: HKEY, hive: &str, key: &str, out: &mut Vec<Item>) {
    let Ok(opened) = open(root, key, false) else {
        return;
    };
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    for (name, _, data) in enum_values(&opened) {
        let file = text_of(&data);
        // Font files given without a folder live in the Fonts folder.
        let full = if file.contains('\\') {
            file
        } else {
            format!(r"{windows}\Fonts\{file}")
        };
        if let Some(missing) = certainly_missing(&full) {
            out.push(make_item(
                CHECK_FONTS,
                hive,
                key,
                Some(&name),
                &missing,
                &name,
            ));
        }
    }
}

fn scan_mui(root: HKEY, hive: &str, key: &str, out: &mut Vec<Item>) {
    let Ok(opened) = open(root, key, false) else {
        return;
    };
    for (name, _, _) in enum_values(&opened) {
        let Some(path) = mui_target(&name) else {
            continue;
        };
        if let Some(missing) = certainly_missing(path) {
            out.push(make_item(CHECK_MUI, hive, key, Some(&name), &missing, path));
        }
    }
}

/// Runs the chosen checks (unknown ids are ignored). Read-only.
pub fn scan(checks: &[String]) -> Vec<Item> {
    let wants = |id: &str| checks.iter().any(|c| c == id);
    let mut out = Vec::new();
    if wants(CHECK_APP_PATHS) {
        scan_app_paths(HKEY_CURRENT_USER, "HKCU", APP_PATHS, &mut out);
        scan_app_paths(HKEY_LOCAL_MACHINE, "HKLM", APP_PATHS, &mut out);
    }
    if wants(CHECK_STARTUP) {
        scan_run(HKEY_CURRENT_USER, "HKCU", RUN, &mut out);
        scan_run(HKEY_LOCAL_MACHINE, "HKLM", RUN, &mut out);
        scan_run(HKEY_LOCAL_MACHINE, "HKLM", RUN32, &mut out);
    }
    if wants(CHECK_FONTS) {
        scan_fonts(HKEY_LOCAL_MACHINE, "HKLM", FONTS, &mut out);
    }
    if wants(CHECK_MUI) {
        scan_mui(HKEY_CURRENT_USER, "HKCU", MUI, &mut out);
    }
    out.sort_by(|a, b| (&a.check, &a.key, &a.value).cmp(&(&b.check, &b.key, &b.value)));
    out
}

// ---- Backup and restore -----------------------------------------------------

fn reg_exe() -> PathBuf {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    PathBuf::from(root).join("System32").join("reg.exe")
}

fn run_reg(args: &[&str]) -> Result<(), String> {
    let output = Command::new(reg_exe())
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Windows' reg tool could not start: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err("Windows' reg tool reported an error.".into())
    }
}

/// The key that must be exported for an item: the key itself for a whole-key
/// item, the parent key (which holds the value) otherwise.
fn export_key(item: &Item) -> String {
    format!("{}\\{}", item.hive, item.key)
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Backup {
    /// Unix seconds the backup was made, also its folder name.
    pub id: String,
    pub items: usize,
    pub names: Vec<String>,
}

pub fn backups_dir(base: &Path) -> PathBuf {
    base.join("registry-backups")
}

fn clean_field(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ")
}

/// Exports every key the items live in, then writes a manifest. Fails (and
/// leaves nothing to change) if any export fails.
pub fn make_backup(base: &Path, at: u64, items: &[Item]) -> Result<Backup, String> {
    if items.is_empty() {
        return Err("Nothing to back up.".into());
    }
    let dir = backups_dir(base).join(at.to_string());
    fs::create_dir_all(&dir).map_err(|e| format!("The backup folder could not be made: {e}"))?;
    let mut keys: Vec<String> = items.iter().map(export_key).collect();
    keys.sort();
    keys.dedup();
    for (n, key) in keys.iter().enumerate() {
        let file = dir.join(format!("{n:03}.reg"));
        run_reg(&["export", key, &file.display().to_string(), "/y"])
            .map_err(|e| format!("The backup of {key} failed. {e}"))?;
    }
    let mut manifest = String::new();
    for item in items {
        manifest.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            clean_field(&item.check),
            clean_field(&item.hive),
            clean_field(&item.key),
            clean_field(item.value.as_deref().unwrap_or("")),
            clean_field(&item.name)
        ));
    }
    fs::write(dir.join("manifest.tsv"), manifest)
        .map_err(|e| format!("The backup list could not be written: {e}"))?;
    Ok(Backup {
        id: at.to_string(),
        items: items.len(),
        names: items.iter().take(5).map(|i| i.name.clone()).collect(),
    })
}

/// Removes the oldest backup sets beyond `keep`. Only folders named by a number
/// inside the backups folder are touched.
pub fn prune(base: &Path, keep: usize) {
    let mut ids = backup_ids(base);
    ids.sort_unstable_by(|a, b| b.cmp(a));
    for old in ids.into_iter().skip(keep) {
        let _ = fs::remove_dir_all(backups_dir(base).join(old.to_string()));
    }
}

fn backup_ids(base: &Path) -> Vec<u64> {
    fs::read_dir(backups_dir(base))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_string_lossy().parse::<u64>().ok())
        .collect()
}

/// Backup sets, newest first.
pub fn list_backups(base: &Path) -> Vec<Backup> {
    let mut ids = backup_ids(base);
    ids.sort_unstable_by(|a, b| b.cmp(a));
    ids.into_iter()
        .filter_map(|id| {
            let text =
                fs::read_to_string(backups_dir(base).join(id.to_string()).join("manifest.tsv"))
                    .ok()?;
            let rows: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
            Some(Backup {
                id: id.to_string(),
                items: rows.len(),
                names: rows
                    .iter()
                    .take(5)
                    .filter_map(|r| r.split('\t').nth(4).map(str::to_string))
                    .collect(),
            })
        })
        .collect()
}

/// Puts a backup set back with Windows' own `reg import`. Only a numeric id is
/// accepted, so the path cannot leave the backups folder.
pub fn restore(base: &Path, id: &str) -> Result<usize, String> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("That backup is not valid.".into());
    }
    let dir = backups_dir(base).join(id);
    let files: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|_| "That backup was not found.".to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "reg"))
        .collect();
    if files.is_empty() {
        return Err("That backup has no files.".into());
    }
    let mut done = 0;
    for file in &files {
        run_reg(&["import", &file.display().to_string()]).map_err(|e| {
            format!(
                "Restoring stopped after {done} of {} files. Restoring into protected places needs administrator rights. {e}",
                files.len()
            )
        })?;
        done += 1;
    }
    Ok(done)
}

// ---- Removal ----------------------------------------------------------------

/// Deletes one item. The key path must be one of the places this module scans.
pub fn remove(item: &Item) -> Result<(), String> {
    let allowed = [APP_PATHS, RUN, RUN32, FONTS, MUI];
    let under_allowed = allowed.iter().any(|base| {
        item.key.eq_ignore_ascii_case(base)
            || item
                .key
                .to_ascii_lowercase()
                .starts_with(&format!("{}\\", base.to_ascii_lowercase()))
    });
    if !under_allowed {
        return Err("That key is not one fluxCare changes.".into());
    }
    let root = root_of(&item.hive).ok_or("That hive is not valid.")?;
    match &item.value {
        Some(value) => {
            let key = open(root, &item.key, true).map_err(|e| denied(&e))?;
            // SAFETY: the key is open for writing and the name outlives the call.
            let status = unsafe { RegDeleteValueW(key.0, &HSTRING::from(value.as_str())) };
            status.ok().map_err(|e| denied(&e))
        }
        None => {
            // Never deletes a key that still has sub keys.
            // SAFETY: plain call with owned strings.
            let status = unsafe {
                RegDeleteKeyExW(
                    root,
                    &HSTRING::from(item.key.as_str()),
                    KEY_WOW64_64KEY.0,
                    None,
                )
            };
            status.ok().map_err(|e| denied(&e))
        }
    }
}

fn denied(error: &windows::core::Error) -> String {
    if error.code() == windows::Win32::Foundation::ERROR_ACCESS_DENIED.to_hresult() {
        "Windows needs administrator rights to change this entry.".into()
    } else {
        error.message()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("fluxcare-regclean-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_file_needs_an_existing_drive_and_an_absolute_path() {
        assert!(certainly_missing(r"C:\fluxcare-no-such-folder\x.exe").is_some());
        assert!(certainly_missing(r"relative\x.exe").is_none());
        assert!(certainly_missing(r"\\server\share\x.exe").is_none());
        assert!(certainly_missing("").is_none());
        assert!(certainly_missing(r"%NOPE%\x.exe").is_none());
        // A file that exists is never reported.
        let here = std::env::current_exe().unwrap();
        assert!(certainly_missing(&here.display().to_string()).is_none());
    }

    #[test]
    fn mui_names_are_split_at_the_known_suffixes() {
        assert_eq!(
            mui_target(r"C:\a\b.exe.FriendlyAppName"),
            Some(r"C:\a\b.exe")
        );
        assert_eq!(
            mui_target(r"C:\a\b.exe.ApplicationCompany"),
            Some(r"C:\a\b.exe")
        );
        assert_eq!(mui_target("LangID"), None);
        assert_eq!(mui_target(r"C:\a\b.exe"), None);
    }

    #[test]
    fn unknown_check_ids_scan_nothing() {
        assert!(scan(&["nope".to_string()]).is_empty());
    }

    #[test]
    fn removal_refuses_keys_outside_the_four_places() {
        let item = make_item(
            CHECK_STARTUP,
            "HKCU",
            r"Software\Microsoft\Windows\CurrentVersion\Policies",
            Some("x"),
            Path::new(r"C:\x"),
            "x",
        );
        assert!(remove(&item).is_err());
        let bad_hive = Item {
            hive: "HKCR".into(),
            key: APP_PATHS.into(),
            ..item
        };
        assert!(remove(&bad_hive).is_err());
    }

    #[test]
    fn restore_accepts_only_numeric_ids() {
        let base = temp_dir("restore-id");
        assert!(restore(&base, "..").is_err());
        assert!(restore(&base, r"1\..\2").is_err());
        assert!(restore(&base, "").is_err());
        assert!(restore(&base, "123").is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn prune_keeps_the_newest_and_ignores_other_folders() {
        let base = temp_dir("prune");
        for id in [10u64, 20, 30, 40] {
            let d = backups_dir(&base).join(id.to_string());
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("manifest.tsv"), "a\tb\tc\td\te\n").unwrap();
        }
        fs::create_dir_all(backups_dir(&base).join("keep-me")).unwrap();
        prune(&base, 2);
        let ids: Vec<String> = list_backups(&base).into_iter().map(|b| b.id).collect();
        assert_eq!(ids, vec!["40", "30"]);
        assert!(backups_dir(&base).join("keep-me").exists());
        let _ = fs::remove_dir_all(&base);
    }

    /// Full round trip against a test key under HKCU: back up, delete, restore.
    #[test]
    fn backup_delete_restore_round_trip_on_a_test_key() {
        use windows::Win32::System::Registry::{
            RegCreateKeyExW, RegSetValueExW, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
        };
        // The test key is under MuiCache so `remove` accepts it.
        let key_path = format!(r"{MUI}\fluxcare-test-{}", std::process::id());
        let mut handle = HKEY::default();
        // SAFETY: valid out pointer, strings outlive the call.
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key_path.as_str()),
                None,
                windows::core::PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE | KEY_WOW64_64KEY,
                None,
                &mut handle,
                None,
            )
            .ok()
            .unwrap();
            let data: Vec<u8> = "hello\0"
                .encode_utf16()
                .flat_map(|u| u.to_le_bytes())
                .collect();
            RegSetValueExW(handle, &HSTRING::from("probe"), None, REG_SZ, Some(&data))
                .ok()
                .unwrap();
            let _ = windows::Win32::System::Registry::RegCloseKey(handle);
        }
        let item = make_item(
            CHECK_MUI,
            "HKCU",
            &key_path,
            Some("probe"),
            Path::new(r"C:\gone.exe"),
            "probe",
        );
        let base = temp_dir("roundtrip");
        let backup = make_backup(&base, 1_700_000_000, std::slice::from_ref(&item)).unwrap();
        assert_eq!(backup.items, 1);
        remove(&item).unwrap();
        // The value is gone.
        let check = open(HKEY_CURRENT_USER, &key_path, false).unwrap();
        assert!(enum_values(&check).is_empty());
        drop(check);
        assert_eq!(restore(&base, &backup.id).unwrap(), 1);
        let check = open(HKEY_CURRENT_USER, &key_path, false).unwrap();
        let values = enum_values(&check);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].0, "probe");
        drop(check);
        // Clean up the test key.
        // SAFETY: plain call with owned strings.
        unsafe {
            let _ = RegDeleteKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key_path.as_str()),
                KEY_WOW64_64KEY.0,
                None,
            );
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn scanning_the_real_machine_does_not_panic() {
        let all: Vec<String> = CHECKS.iter().map(|c| c.to_string()).collect();
        let _ = scan(&all);
    }
}
