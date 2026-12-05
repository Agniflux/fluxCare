//! Installed programs, read from the Windows Uninstall registry keys, and the
//! program's own uninstaller. fluxCare never removes a program's files itself:
//! it starts the uninstaller the program registered, then lets the user review
//! folders that were left behind.

use std::fs;
use std::path::{Path, PathBuf};

use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, FILETIME};
use windows::Win32::System::Registry::{
    RegEnumKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
    REG_VALUE_TYPE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::models::apps::{AppEntry, Leftover};
use crate::safety::paths::{is_reparse_point, normalize};
use crate::safety::policy::Policy;
use crate::sys::known_folders::{known_folder, KnownFolder};
use crate::sys::startup::{enum_values, open, utf16_to_string};

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

/// An entry plus the private command used to uninstall it.
#[derive(Debug, Clone)]
pub struct AppRecord {
    pub entry: AppEntry,
    pub uninstall_command: Option<String>,
}

// ---- Pure logic -----------------------------------------------------------

/// `20240131` (text or number) to `2024-01-31`; anything else is `None`.
pub fn format_install_date(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.len() != 8 || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (y, m, d): (u32, u32, u32) = (
        t[0..4].parse().ok()?,
        t[4..6].parse().ok()?,
        t[6..8].parse().ok()?,
    );
    ((1990..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d))
        .then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// Programs fluxCare will not uninstall, with the reason shown to the user.
pub fn blocked_reason(name: &str, publisher: Option<&str>) -> Option<String> {
    let n = name.to_lowercase();
    let p = publisher.unwrap_or("").to_lowercase();
    if n.contains("pc manager") && p.contains("microsoft") {
        return Some(
            "fluxCare leaves Microsoft PC Manager alone. Remove it from Windows Settings.".into(),
        );
    }
    if n == "fluxcare" || n.starts_with("fluxcare ") {
        return Some("This is fluxCare itself. Remove it from Windows Settings.".into());
    }
    None
}

/// Splits an uninstall command into the program and its arguments.
pub fn split_command(command: &str) -> Option<(String, String)> {
    let text = command.trim();
    if text.is_empty() || text.chars().any(|c| c.is_control()) {
        return None;
    }
    if let Some(rest) = text.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some((rest[..end].to_string(), rest[end + 1..].trim().to_string()));
    }
    let lower = text.to_ascii_lowercase();
    for ext in [".exe", ".bat", ".cmd", ".com"] {
        if let Some(i) = lower.find(ext) {
            let end = i + ext.len();
            // The extension must end a word, so "x.exefoo" is not split.
            if ends_word(text[end..].chars().next()) {
                return Some((text[..end].to_string(), text[end..].trim().to_string()));
            }
        }
    }
    let mut parts = text.splitn(2, char::is_whitespace);
    let exe = parts.next()?.to_string();
    Some((exe, parts.next().unwrap_or("").trim().to_string()))
}

fn ends_word(next: Option<char>) -> bool {
    next.map_or(true, char::is_whitespace)
}

/// Folder names that belong to Windows or to many programs at once. A program
/// whose name is one of these never has leftovers matched by name.
const GENERIC_NAMES: &[&str] = &[
    "microsoft",
    "windows",
    "packages",
    "programs",
    "temp",
    "google",
    "mozilla",
    "apple",
    "adobe",
    "common files",
    "nvidia",
    "nvidia corporation",
    "intel",
    "amd",
    "publishers",
    "history",
    "fluxcare",
    "comms",
    "crashdumps",
    "connecteddevicesplatform",
    "package cache",
    "desktop",
    "documents",
    "downloads",
    "oracle",
    "java",
    "python",
    "node",
    "visual studio",
    "office",
];

/// A name is safe to match folders by only when it is specific.
pub fn name_ok(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    n.chars().count() >= 4
        && !n.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        && !n.starts_with('.')
        && !GENERIC_NAMES.contains(&n.as_str())
}

/// Folder names a program is likely to have used: its name, and its name
/// without a trailing version ("Foo 3.2" -> "Foo").
pub fn name_variants(name: &str, hint: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |s: &str| {
        let s = s.trim().to_string();
        if name_ok(&s) && !out.iter().any(|o| o.eq_ignore_ascii_case(&s)) {
            out.push(s);
        }
    };
    add(name);
    let words: Vec<&str> = name.split_whitespace().collect();
    let keep = words
        .iter()
        .rposition(|w| {
            !w.chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit() || c == 'v')
        })
        .map_or(0, |i| i + 1);
    if keep > 0 && keep < words.len() {
        add(&words[..keep].join(" "));
    }
    if let Some(base) = hint
        .map(Path::new)
        .and_then(Path::file_name)
        .and_then(|n| n.to_str())
    {
        add(base);
    }
    out
}

// ---- Registry ---------------------------------------------------------------

pub(crate) fn sub_keys(root: HKEY, path: &str) -> Vec<String> {
    let Ok(key) = open(root, path, false) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut name = vec![0u16; 512];
    let mut index = 0u32;
    loop {
        let mut len = name.len() as u32;
        // SAFETY: the buffer is valid for `len` UTF-16 units.
        let status = unsafe {
            RegEnumKeyExW(
                key.0,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None::<*mut FILETIME>,
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            break;
        }
        if status == ERROR_MORE_DATA {
            name.resize(name.len() * 2, 0);
            continue;
        }
        if status.is_err() {
            break;
        }
        out.push(String::from_utf16_lossy(&name[..len as usize]));
        index += 1;
    }
    out
}

struct Values(Vec<(String, REG_VALUE_TYPE, Vec<u8>)>);

impl Values {
    fn text(&self, name: &str) -> Option<String> {
        let (_, kind, data) = self
            .0
            .iter()
            .find(|(n, _, _)| n.eq_ignore_ascii_case(name))?;
        if *kind != REG_SZ && *kind != REG_EXPAND_SZ {
            return None;
        }
        let t = utf16_to_string(data).trim().to_string();
        (!t.is_empty()).then_some(t)
    }

    fn number(&self, name: &str) -> Option<u32> {
        let (_, kind, data) = self
            .0
            .iter()
            .find(|(n, _, _)| n.eq_ignore_ascii_case(name))?;
        (*kind == REG_DWORD && data.len() >= 4)
            .then(|| u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
    }
}

fn read_app(hive: &str, root: HKEY, base: &str, sub: &str) -> Option<AppRecord> {
    let key = open(root, &format!(r"{base}\{sub}"), false).ok()?;
    let v = Values(enum_values(&key));
    let name = v.text("DisplayName")?;
    if v.number("SystemComponent") == Some(1)
        || v.text("ParentKeyName").is_some()
        || v.text("ParentDisplayName").is_some()
        || v.text("ReleaseType").is_some_and(|r| {
            [
                "update",
                "hotfix",
                "security update",
                "update rollup",
                "service pack",
            ]
            .contains(&r.to_lowercase().as_str())
        })
    {
        return None;
    }
    let publisher = v.text("Publisher");
    let command = v
        .text("UninstallString")
        .or_else(|| v.text("QuietUninstallString"))
        .filter(|_| v.number("NoRemove") != Some(1));
    let blocked = blocked_reason(&name, publisher.as_deref());
    let install_date = v
        .text("InstallDate")
        .or_else(|| v.number("InstallDate").map(|n| n.to_string()))
        .and_then(|d| format_install_date(&d));
    let install_location = v
        .text("InstallLocation")
        .map(|p| p.trim_matches('"').to_string())
        .filter(|p| !p.is_empty());
    Some(AppRecord {
        entry: AppEntry {
            id: format!("{hive}|{sub}"),
            name,
            version: v.text("DisplayVersion"),
            publisher,
            install_date,
            size_bytes: v
                .number("EstimatedSize")
                .map(|kb| u64::from(kb) * 1024)
                .filter(|b| *b > 0),
            install_location,
            can_uninstall: command.is_some() && blocked.is_none(),
            blocked,
        },
        uninstall_command: command,
    })
}

/// Installed programs, sorted by name, with the private commands. Read-only.
pub fn list_records() -> Vec<AppRecord> {
    let places: [(&str, HKEY, &str); 3] = [
        ("hklm64", HKEY_LOCAL_MACHINE, UNINSTALL),
        ("hklm32", HKEY_LOCAL_MACHINE, UNINSTALL32),
        ("hkcu", HKEY_CURRENT_USER, UNINSTALL),
    ];
    let mut out: Vec<AppRecord> = Vec::new();
    for (hive, root, base) in places {
        for sub in sub_keys(root, base) {
            if let Some(rec) = read_app(hive, root, base, &sub) {
                let dup = out.iter().any(|o| {
                    o.entry.name.eq_ignore_ascii_case(&rec.entry.name)
                        && o.entry.version == rec.entry.version
                });
                if !dup {
                    out.push(rec);
                }
            }
        }
    }
    out.sort_by(|a, b| {
        a.entry
            .name
            .to_lowercase()
            .cmp(&b.entry.name.to_lowercase())
    });
    out
}

pub fn list() -> Vec<AppEntry> {
    list_records().into_iter().map(|r| r.entry).collect()
}

/// Starts the program's own uninstaller (Windows asks for administrator
/// rights itself when the uninstaller needs them). Does not wait for it.
pub fn launch_uninstaller(id: &str) -> Result<String, String> {
    let rec = list_records()
        .into_iter()
        .find(|r| r.entry.id == id)
        .ok_or("That program is no longer installed. Refresh the list.")?;
    if let Some(reason) = &rec.entry.blocked {
        return Err(reason.clone());
    }
    let command = rec
        .uninstall_command
        .ok_or("This program has no uninstaller registered.")?;
    let (exe, args) = split_command(&command).ok_or("The uninstall command could not be read.")?;
    let exe = crate::sys::startup::expand_env(&exe);
    let args = crate::sys::startup::expand_env(&args);
    if Path::new(&exe).is_absolute() && !Path::new(&exe).is_file() {
        return Err("The program's uninstaller file was not found. It may already be gone.".into());
    }
    // SAFETY: plain ShellExecuteW call with owned strings that outlive it.
    let result = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from(exe.as_str()),
            if args.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(HSTRING::from(args.as_str()).as_ptr())
            },
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (result.0 as isize) <= 32 {
        return Err("Windows could not start the uninstaller.".into());
    }
    Ok(rec.entry.name)
}

// ---- Leftovers ----------------------------------------------------------------

/// Where programs keep per-user and shared data. Folders directly inside these
/// can be offered; the folders themselves never are.
pub fn data_parents() -> Vec<PathBuf> {
    [
        KnownFolder::LocalAppData,
        KnownFolder::RoamingAppData,
        KnownFolder::ProgramData,
    ]
    .into_iter()
    .filter_map(known_folder)
    .collect()
}

fn folder_size(path: &Path, budget: &mut u32) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0;
    for entry in entries.flatten() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if is_reparse_point(&meta) {
            continue;
        }
        if meta.is_dir() {
            total += folder_size(&entry.path(), budget);
        } else {
            total += meta.len();
        }
    }
    total
}

/// Folders left behind by a program that is no longer installed. `parents`
/// are the data folders to look in; `hint` is the old install folder.
pub fn detect_leftovers(name: &str, hint: Option<&str>, parents: &[PathBuf]) -> Vec<Leftover> {
    let variants = name_variants(name, hint);
    let mut out = Vec::new();
    for parent in parents {
        let Ok(entries) = fs::read_dir(parent) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if !meta.is_dir() || is_reparse_point(&meta) {
                continue;
            }
            let folder = entry.file_name().to_string_lossy().into_owned();
            if variants.iter().any(|v| v.eq_ignore_ascii_case(&folder)) {
                let mut budget = 20_000;
                out.push(Leftover {
                    path: entry.path().display().to_string(),
                    size_bytes: folder_size(&entry.path(), &mut budget),
                    removable: true,
                    reason: None,
                });
            }
        }
    }
    if let Some(dir) = hint.map(Path::new).filter(|p| p.is_dir()) {
        let mut budget = 20_000;
        out.push(Leftover {
            path: dir.display().to_string(),
            size_bytes: folder_size(dir, &mut budget),
            removable: false,
            reason: Some("The old install folder is still there. fluxCare does not remove program folders; delete it yourself if you are sure.".into()),
        });
    }
    out.sort_by_key(|l| l.path.to_lowercase());
    out
}

/// Checks that a leftover may be removed right now: it is on the fresh list,
/// is marked removable, is not a link and passes the protected-path policy.
pub fn check_removable(policy: &Policy, fresh: &[Leftover], path: &str) -> Result<PathBuf, String> {
    let wanted = normalize(Path::new(path));
    let item = fresh
        .iter()
        .find(|l| normalize(Path::new(&l.path)) == wanted)
        .ok_or("That folder is not on the leftover list any more.")?;
    if !item.removable {
        return Err(item
            .reason
            .clone()
            .unwrap_or_else(|| "fluxCare will not remove this folder.".into()));
    }
    let p = PathBuf::from(&item.path);
    let meta = fs::symlink_metadata(&p).map_err(|_| "The folder is already gone.".to_string())?;
    if is_reparse_point(&meta) || !meta.is_dir() {
        return Err("The folder is a link and is not followed.".into());
    }
    policy.check_root(&p).map_err(|e| e.to_string())?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::policy::Protection;

    #[test]
    fn dates() {
        assert_eq!(
            format_install_date("20240131").as_deref(),
            Some("2024-01-31")
        );
        for bad in [
            "",
            "2024-01-31",
            "20241331",
            "19000101",
            "2024013",
            "abcdefgh",
        ] {
            assert_eq!(format_install_date(bad), None, "{bad}");
        }
    }

    #[test]
    fn protected_programs() {
        assert!(blocked_reason("Microsoft PC Manager", Some("Microsoft Corporation")).is_some());
        assert!(blocked_reason("fluxCare", None).is_some());
        assert!(blocked_reason("fluxCare 0.1.0", None).is_some());
        assert!(blocked_reason("Some PC Manager", Some("Acme")).is_none());
        assert!(blocked_reason("7-Zip", Some("Igor Pavlov")).is_none());
    }

    #[test]
    fn command_splitting() {
        assert_eq!(
            split_command(r#""C:\Program Files\A\unins000.exe" /SILENT"#),
            Some((r"C:\Program Files\A\unins000.exe".into(), "/SILENT".into()))
        );
        assert_eq!(
            split_command("MsiExec.exe /X{ABC-123}"),
            Some(("MsiExec.exe".into(), "/X{ABC-123}".into()))
        );
        assert_eq!(
            split_command(r"C:\Program Files\B\uninstall.exe -x"),
            Some((r"C:\Program Files\B\uninstall.exe".into(), "-x".into()))
        );
        assert_eq!(split_command(""), None);
        assert_eq!(split_command("a.exe\nb"), None);
        assert_eq!(split_command("\"unterminated"), None);
    }

    #[test]
    fn names_must_be_specific() {
        assert!(name_ok("Everything"));
        assert!(!name_ok("Microsoft"));
        assert!(!name_ok("abc"));
        assert!(!name_ok("a\\b c d"));
        assert!(!name_ok("Google"));
    }

    #[test]
    fn variants_drop_versions_and_use_the_install_folder() {
        let v = name_variants("Foo Studio 3.2.1", Some(r"D:\Programs\FooStudio"));
        assert_eq!(v, ["Foo Studio 3.2.1", "Foo Studio", "FooStudio"]);
        assert!(name_variants("Microsoft", None).is_empty());
        assert!(
            name_variants("Microsoft Edge", Some(r"C:\Program Files\Microsoft"))
                .contains(&"Microsoft Edge".to_string())
        );
    }

    #[test]
    fn leftovers_match_exact_folder_names_only() {
        let dir = tempfile::tempdir().unwrap();
        let local = dir.path().join("Local");
        for d in ["Foo Studio", "foo studio extras", "Other", "FooStudio"] {
            fs::create_dir_all(local.join(d)).unwrap();
        }
        fs::write(local.join("Foo Studio").join("a.bin"), vec![0u8; 100]).unwrap();
        fs::write(local.join("Foo Studio").join("not-a-dir"), b"x").unwrap();
        fs::write(local.join("Other").join("keep.txt"), b"x").unwrap();
        let found = detect_leftovers("Foo Studio 3.2", None, std::slice::from_ref(&local));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].path.ends_with("Foo Studio"));
        assert_eq!(found[0].size_bytes, 101);
        assert!(found[0].removable);
    }

    #[test]
    fn install_folder_is_reported_but_never_removable() {
        let dir = tempfile::tempdir().unwrap();
        let install = dir.path().join("Programs").join("Zed Editor");
        fs::create_dir_all(&install).unwrap();
        let found = detect_leftovers("Zed Editor", install.to_str(), &[dir.path().join("none")]);
        assert_eq!(found.len(), 1);
        assert!(!found[0].removable);
        let policy = Policy::new([]);
        assert!(check_removable(&policy, &found, &found[0].path).is_err());
    }

    #[test]
    fn removal_only_accepts_listed_unprotected_folders() {
        let dir = tempfile::tempdir().unwrap();
        let local = dir.path().join("Local");
        fs::create_dir_all(local.join("Foo Studio")).unwrap();
        let found = detect_leftovers("Foo Studio", None, std::slice::from_ref(&local));
        let policy = Policy::new([(local.clone(), Protection::Exact)]);
        assert!(check_removable(&policy, &found, &found[0].path).is_ok());
        // Not on the list.
        assert!(check_removable(&policy, &found, local.to_str().unwrap()).is_err());
        assert!(check_removable(&policy, &found, r"C:\Windows").is_err());
        // A protected subtree refuses even a listed folder.
        let strict = Policy::new([(local.join("Foo Studio"), Protection::Subtree)]);
        assert!(check_removable(&strict, &found, &found[0].path).is_err());
    }

    #[test]
    fn listing_the_real_machine_does_not_panic() {
        for app in list() {
            assert!(!app.id.is_empty() && !app.name.is_empty());
        }
    }
}
