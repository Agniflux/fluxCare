//! The two extra Startup tabs: scheduled tasks that run at sign-in or startup,
//! and context-menu add-ons (shell extension handlers).
//!
//! Nothing is deleted. A task is switched with Windows' own `schtasks /Change`,
//! and a handler is switched with Windows' own "Blocked shell extensions" list.

use std::path::{Path, PathBuf};

use windows::core::HSTRING;
use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
use windows::Win32::System::Registry::{
    RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER,
    HKEY_LOCAL_MACHINE, KEY_SET_VALUE, KEY_WOW64_64KEY, REG_OPTION_NON_VOLATILE, REG_SZ,
};

use crate::models::startup::{MenuEntry, TaskEntry};
use crate::sys::apps::sub_keys;
use crate::sys::startup::{
    command_path, enum_values, expand_env, open, publisher_of, utf16_to_string,
};

// ---- Scheduled tasks --------------------------------------------------------

/// Windows' own tasks live here. They are not listed, so they cannot be switched off by mistake.
const WINDOWS_TASKS_PREFIX: &str = r"microsoft\windows\";

fn decode(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        utf16_to_string(&bytes[2..])
    } else {
        String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes))
            .into_owned()
    }
}

/// Text between `<tag>` and `</tag>`, first match.
fn tag_text<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&format!("</{tag}>"))? + start;
    Some(xml[start..end].trim())
}

fn unescape(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// What one task file says that matters here. `None` if it does not start with Windows.
pub fn parse_task(xml: &str) -> Option<TaskFacts> {
    let at_logon = xml.contains("<LogonTrigger");
    let at_boot = xml.contains("<BootTrigger");
    if !at_logon && !at_boot {
        return None;
    }
    let settings = xml.find("<Settings>").map(|i| &xml[i..]).unwrap_or("");
    // A task is on unless its settings say `false`.
    let enabled =
        !matches!(tag_text(settings, "Enabled"), Some(t) if t.eq_ignore_ascii_case("false"));
    let command = tag_text(xml, "Command").map(unescape).unwrap_or_default();
    let arguments = tag_text(xml, "Arguments").map(unescape).unwrap_or_default();
    Some(TaskFacts {
        when: match (at_logon, at_boot) {
            (true, true) => "At sign-in and startup",
            (true, false) => "At sign-in",
            _ => "At startup",
        },
        enabled,
        command,
        arguments,
        author: tag_text(xml, "Author")
            .map(unescape)
            .filter(|a| !a.is_empty()),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskFacts {
    pub when: &'static str,
    pub enabled: bool,
    pub command: String,
    pub arguments: String,
    pub author: Option<String>,
}

/// Splits the output of `schtasks /query /xml ONE` into (task path, task XML).
/// Each task is introduced by a comment such as `<!-- \Folder\Name -->`.
pub fn split_query(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in text.split("<!-- \\").skip(1) {
        let Some(end) = part.find(" -->") else {
            continue;
        };
        out.push((part[..end].to_string(), part[end + 4..].to_string()));
    }
    out
}

pub fn tasks_from(text: &str) -> Vec<TaskEntry> {
    let mut out = Vec::new();
    for (rel, xml) in split_query(text) {
        if rel.to_lowercase().starts_with(WINDOWS_TASKS_PREFIX) {
            continue;
        }
        let Some(facts) = parse_task(&xml) else {
            continue;
        };
        let expanded = expand_env(&facts.command);
        let file = command_path(&expanded).map(PathBuf::from);
        let command = if facts.arguments.is_empty() {
            facts.command.clone()
        } else {
            format!("{} {}", facts.command, facts.arguments)
        };
        out.push(TaskEntry {
            name: rel.rsplit('\\').next().unwrap_or(&rel).to_string(),
            folder: rel.rsplit_once('\\').map(|(f, _)| f.to_string()),
            id: rel,
            command,
            publisher: file.as_deref().and_then(publisher_of).or(facts.author),
            file_exists: file
                .as_ref()
                .filter(|p| p.is_absolute())
                .map(|p| p.exists()),
            when: facts.when.to_string(),
            enabled: facts.enabled,
        });
    }
    out.sort_by_key(|t| t.name.to_lowercase());
    out
}

/// Windows' own tool by full path, so a same-named program elsewhere is never run.
fn schtasks_exe() -> std::path::PathBuf {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    std::path::PathBuf::from(root)
        .join("System32")
        .join("schtasks.exe")
}

/// Tasks that start at sign-in or startup, read through Windows' own Task
/// Scheduler (works without administrator rights for the tasks you can see).
pub fn list_tasks() -> Vec<TaskEntry> {
    let Ok(output) = std::process::Command::new(schtasks_exe())
        .args(["/Query", "/XML", "ONE"])
        .creation_flags_hidden()
        .output()
    else {
        return Vec::new();
    };
    tasks_from(&decode(&output.stdout))
}

/// Switches one task on or off. `id` must be on the current list.
pub fn set_task_enabled(id: &str, enabled: bool) -> Result<bool, String> {
    let current = list_tasks()
        .into_iter()
        .find(|t| t.id == id)
        .ok_or("That task is no longer on the list. Refresh it.")?;
    let output = std::process::Command::new(schtasks_exe())
        .args(["/Change", "/TN", &format!("\\{id}")])
        .arg(if enabled { "/ENABLE" } else { "/DISABLE" })
        .creation_flags_hidden()
        .output()
        .map_err(|e| format!("Windows' Task Scheduler could not be started: {e}"))?;
    if output.status.success() {
        return Ok(current.enabled);
    }
    let text = String::from_utf8_lossy(&output.stderr).to_lowercase();
    if text.contains("denied") {
        Err("Windows needs administrator rights to change this task. Start fluxCare as administrator and try again.".into())
    } else {
        Err("Windows could not change this task.".into())
    }
}

trait HiddenWindow {
    fn creation_flags_hidden(&mut self) -> &mut Self;
}
impl HiddenWindow for std::process::Command {
    fn creation_flags_hidden(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
    }
}

// ---- Context menu add-ons ---------------------------------------------------

const SCOPES: [(&str, &str); 3] = [
    (r"*\shellex\ContextMenuHandlers", "Files"),
    (r"Directory\shellex\ContextMenuHandlers", "Folders"),
    (
        r"Directory\Background\shellex\ContextMenuHandlers",
        "Folder background",
    ),
];
const BLOCKED: &str = r"Software\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked";

fn default_value(root: HKEY, subkey: &str) -> Option<String> {
    let key = open(root, subkey, false).ok()?;
    let values = enum_values(&key);
    let (_, _, data) = values.iter().find(|(n, _, _)| n.is_empty())?;
    let text = utf16_to_string(data).trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn blocked_in(root: HKEY) -> Vec<String> {
    open(root, BLOCKED, false)
        .map(|k| {
            enum_values(&k)
                .into_iter()
                .map(|(n, _, _)| n.to_lowercase())
                .collect()
        })
        .unwrap_or_default()
}

fn is_clsid(text: &str) -> bool {
    text.len() == 38
        && text.starts_with('{')
        && text.ends_with('}')
        && text[1..37]
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == '-')
}

pub fn list_menu() -> Vec<MenuEntry> {
    let blocked: Vec<String> = [
        blocked_in(HKEY_LOCAL_MACHINE),
        blocked_in(HKEY_CURRENT_USER),
    ]
    .concat();
    let mut out = Vec::new();
    for (path, scope) in SCOPES {
        for name in sub_keys(HKEY_CLASSES_ROOT, path) {
            let handler = format!(r"{path}\{name}");
            let clsid = if is_clsid(&name) {
                Some(name.clone())
            } else {
                default_value(HKEY_CLASSES_ROOT, &handler).filter(|c| is_clsid(c))
            };
            let Some(clsid) = clsid else { continue };
            let title = default_value(HKEY_CLASSES_ROOT, &format!(r"CLSID\{clsid}"));
            let library =
                default_value(HKEY_CLASSES_ROOT, &format!(r"CLSID\{clsid}\InprocServer32"))
                    .map(|p| expand_env(&p));
            let file = library.as_deref().map(Path::new);
            out.push(MenuEntry {
                id: format!("{scope}|{name}"),
                name: title
                    .filter(|t| !t.starts_with('@'))
                    .unwrap_or_else(|| name.clone()),
                clsid: clsid.clone(),
                command: library.clone().unwrap_or_default(),
                publisher: file.and_then(publisher_of),
                file_exists: file.filter(|p| p.is_absolute()).map(|p| p.exists()),
                scope: scope.to_string(),
                enabled: !blocked.contains(&clsid.to_lowercase()),
            });
        }
    }
    out.sort_by(|a, b| {
        (a.scope.as_str(), a.name.to_lowercase()).cmp(&(b.scope.as_str(), b.name.to_lowercase()))
    });
    out
}

fn set_blocked(clsid: &str, block: bool) -> Result<(), String> {
    let mut key = HKEY::default();
    // SAFETY: valid out pointer; strings outlive the call.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(BLOCKED),
            None,
            windows::core::PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_WOW64_64KEY,
            None,
            &mut key,
            None,
        )
    };
    if status == ERROR_ACCESS_DENIED {
        return Err("Windows did not allow this change.".into());
    }
    status.ok().map_err(|e| e.message())?;
    let key = crate::sys::startup::Key(key);
    let name = HSTRING::from(clsid);
    // SAFETY: the key is open for writing; buffers are valid for the call.
    let status = unsafe {
        if block {
            let empty = [0u8; 2];
            RegSetValueExW(key.0, &name, None, REG_SZ, Some(&empty))
        } else {
            RegDeleteValueW(key.0, &name)
        }
    };
    if !block && status == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    status.ok().map_err(|e| e.message())
}

/// Switches one add-on on or off for the current user. `id` must be on the current list.
pub fn set_menu_enabled(id: &str, enabled: bool) -> Result<bool, String> {
    let entry = list_menu()
        .into_iter()
        .find(|m| m.id == id)
        .ok_or("That item is no longer on the list. Refresh it.")?;
    if !is_clsid(&entry.clsid) {
        return Err("This item cannot be switched.".into());
    }
    set_blocked(&entry.clsid, !enabled)?;
    if enabled && blocked_in(HKEY_LOCAL_MACHINE).contains(&entry.clsid.to_lowercase()) {
        return Err("This item is turned off for every user on this PC, which needs administrator rights to undo.".into());
    }
    Ok(entry.enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASK: &str = r#"<?xml version="1.0" encoding="UTF-16"?>
<Task><RegistrationInfo><Author>Contoso &amp; Co</Author></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers>
<Settings><Enabled>false</Enabled></Settings>
<Actions><Exec><Command>"C:\Tools\a.exe"</Command><Arguments>--quiet</Arguments></Exec></Actions></Task>"#;

    #[test]
    fn a_task_file_is_read_for_trigger_state_and_command() {
        let facts = parse_task(TASK).unwrap();
        assert_eq!(facts.when, "At sign-in");
        assert!(!facts.enabled);
        assert_eq!(facts.command, "\"C:\\Tools\\a.exe\"");
        assert_eq!(facts.arguments, "--quiet");
        assert_eq!(facts.author.as_deref(), Some("Contoso & Co"));
    }

    #[test]
    fn tasks_without_a_sign_in_or_startup_trigger_are_skipped_and_default_is_on() {
        assert!(parse_task("<Task><Triggers><TimeTrigger/></Triggers></Task>").is_none());
        let on = parse_task("<Task><Triggers><BootTrigger/></Triggers></Task>").unwrap();
        assert!(on.enabled);
        assert_eq!(on.when, "At startup");
    }

    #[test]
    fn utf16_task_files_are_decoded() {
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "<Task><Triggers><BootTrigger/></Triggers></Task>".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        assert!(parse_task(&decode(&bytes)).is_some());
    }

    #[test]
    fn windows_own_tasks_are_never_listed() {
        let text = format!(
            "<Tasks>\n<!-- \\Microsoft\\Windows\\X\\Sys -->\n{TASK}\n<!-- \\Mine -->\n{TASK}\n</Tasks>"
        );
        let list = tasks_from(&text);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "Mine");
        assert_eq!(list[0].publisher.as_deref(), Some("Contoso & Co"));
    }

    #[test]
    fn real_task_list_reads_without_failing() {
        let _ = list_tasks();
    }

    #[test]
    fn clsid_check_is_strict() {
        assert!(is_clsid("{00000000-0000-0000-0000-000000000000}"));
        assert!(!is_clsid("{not-a-clsid}"));
        assert!(!is_clsid("foo"));
    }

    #[test]
    fn real_context_menu_list_reads_without_failing() {
        // Read-only: just proves the registry walk works on this machine.
        let list = list_menu();
        assert!(list.iter().all(|m| is_clsid(&m.clsid)));
    }
}
