use serde::{Deserialize, Serialize};

use crate::models::scan::Issue;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CleanMode {
    /// Move to the Recycle Bin. Space is freed when the bin is emptied.
    Recycle,
    /// Delete for good. Cannot be undone.
    Permanent,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuleCleanResult {
    pub id: String,
    pub name: String,
    pub removed_count: u64,
    pub removed_bytes: u64,
    /// Gone before we got to them (another program removed them).
    pub already_gone_count: u64,
    /// Not touched because they changed after the preview, became links,
    /// or no longer pass the safety checks.
    pub skipped_count: u64,
    pub skipped: Vec<Issue>,
    /// Could not be removed (in use, no permission).
    pub failed_count: u64,
    pub failed: Vec<Issue>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CleanReport {
    pub mode: CleanMode,
    pub started_at_unix: u64,
    pub duration_ms: u64,
    pub cancelled: bool,
    pub removed_count: u64,
    pub removed_bytes: u64,
    pub skipped_count: u64,
    pub failed_count: u64,
    pub rules: Vec<RuleCleanResult>,
    /// Where the list of every item was saved, if it could be written.
    pub log_file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HistoryRule {
    pub id: String,
    pub name: String,
    pub removed_count: u64,
    pub removed_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HistoryEntry {
    pub at_unix: u64,
    pub mode: CleanMode,
    pub removed_count: u64,
    pub removed_bytes: u64,
    pub skipped_count: u64,
    pub failed_count: u64,
    pub cancelled: bool,
    pub rules: Vec<HistoryRule>,
    pub log_file: Option<String>,
}

/// Progress sent to the window while a scan or clean runs.
#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub task: &'static str,
    pub done: u64,
    pub total: u64,
    pub label: String,
}
