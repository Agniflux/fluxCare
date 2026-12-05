use serde::Serialize;

/// One program that starts with Windows.
#[derive(Debug, Clone, Serialize)]
pub struct StartupEntry {
    /// `source|name`. Only ids from the current list are accepted back.
    pub id: String,
    pub name: String,
    /// The command line, or the shortcut file for Startup folder entries.
    pub command: String,
    /// Company name from the program's file information, if any.
    pub publisher: Option<String>,
    /// Whether the program file is still there (`None` if it cannot be told).
    pub file_exists: Option<bool>,
    /// Where Windows finds it, in plain words.
    pub source: String,
    /// Starts for every user (changing it needs administrator rights).
    pub all_users: bool,
    pub enabled: bool,
}

/// One change made from fluxCare, read back from the local log.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct StartupChange {
    pub at_unix: u64,
    pub id: String,
    pub name: String,
    pub source: String,
    /// The state the change set.
    pub enabled: bool,
    /// The state before the change; putting this back restores the original.
    pub was_enabled: bool,
}

/// A scheduled task that runs at sign-in or startup.
#[derive(Debug, Clone, Serialize)]
pub struct TaskEntry {
    /// The task's path in Task Scheduler. Only ids from the current list are accepted back.
    pub id: String,
    pub name: String,
    pub folder: Option<String>,
    pub command: String,
    pub publisher: Option<String>,
    pub file_exists: Option<bool>,
    /// "At sign-in", "At startup" or both.
    pub when: String,
    pub enabled: bool,
}

/// A context-menu add-on (a shell extension that adds items to right-click menus).
#[derive(Debug, Clone, Serialize)]
pub struct MenuEntry {
    /// `scope|handler`. Only ids from the current list are accepted back.
    pub id: String,
    pub name: String,
    pub clsid: String,
    /// The add-on's library file.
    pub command: String,
    pub publisher: Option<String>,
    pub file_exists: Option<bool>,
    /// "Files", "Folders" or "Folder background".
    pub scope: String,
    pub enabled: bool,
}
