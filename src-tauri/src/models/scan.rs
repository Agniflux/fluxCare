use serde::Serialize;

use crate::rules::model::Risk;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub size_bytes: u64,
    pub modified_unix: Option<u64>,
    pub is_dir: bool,
    /// Number of files inside a folder finding (`None` for file findings).
    pub file_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Issue {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuleStatus {
    /// At least one target folder was scanned.
    Scanned,
    /// None of the rule's folders exist on this PC.
    NotPresent,
    /// Every target was skipped (unknown variable or blocked by safety rules).
    Skipped,
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuleResult {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub risk: Risk,
    pub status: RuleStatus,
    pub item_count: u64,
    pub total_bytes: u64,
    /// Largest items first, limited to `MAX_ITEMS_RETURNED`.
    pub items: Vec<Finding>,
    pub items_truncated: bool,
    /// True if counting stopped at the safety limit.
    pub limit_reached: bool,
    /// Items that could not be read (locked, no permission). Never hidden.
    pub unreadable_count: u64,
    pub unreadable: Vec<Issue>,
    /// Items refused by the safety layer.
    pub blocked_count: u64,
    pub blocked: Vec<Issue>,
    /// Links (junctions, symlinks) that were not followed.
    pub link_skipped_count: u64,
    /// Targets that were not scanned, with the reason.
    pub skipped_targets: Vec<Issue>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanReport {
    /// Identifies this scan. A clean must quote it, so only what was previewed can be removed.
    pub scan_id: u64,
    pub scanned_at_unix: u64,
    pub duration_ms: u64,
    pub cancelled: bool,
    pub total_items: u64,
    pub total_bytes: u64,
    pub rules: Vec<RuleResult>,
}

/// Returned to the UI so it can list rules without running a scan.
#[derive(Debug, Clone, Serialize)]
pub struct RuleSummary {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub default_on: bool,
    pub risk: Risk,
    /// Folder templates as written in the rule, e.g. `%TEMP%`.
    pub folders: Vec<String>,
    /// Program the rule belongs to (browser rules).
    pub app: Option<String>,
    /// Kind of data (browser rules), for example "Cookies".
    pub topic: Option<String>,
    /// Whether the program's data folder exists on this PC.
    pub installed: bool,
    /// Whether the program is running now.
    pub running: bool,
}
