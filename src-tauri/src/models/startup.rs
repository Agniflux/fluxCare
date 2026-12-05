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
