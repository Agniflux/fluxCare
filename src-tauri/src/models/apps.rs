use serde::Serialize;

/// An installed program as shown in the list.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AppEntry {
    /// `hive|key name`. Only ids from the current list are accepted back.
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    /// `YYYY-MM-DD`, when the program recorded it.
    pub install_date: Option<String>,
    /// The size the program reported, if any. Not measured by fluxCare.
    pub size_bytes: Option<u64>,
    pub install_location: Option<String>,
    pub can_uninstall: bool,
    /// Why fluxCare will not uninstall it, if so.
    pub blocked: Option<String>,
}

/// A folder that may be left over from an uninstalled program.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Leftover {
    pub path: String,
    pub size_bytes: u64,
    /// Whether fluxCare can move it to the Recycle Bin.
    pub removable: bool,
    pub reason: Option<String>,
}

/// Result of removing leftovers.
#[derive(Debug, Clone, Serialize)]
pub struct LeftoverReport {
    pub removed_count: u32,
    pub removed_bytes: u64,
    pub failed: Vec<String>,
}
