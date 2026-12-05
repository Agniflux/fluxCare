use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub path: Option<String>,
    pub user: Option<String>,
    pub threads: u32,
    /// Working set (memory in use), if Windows lets us read it.
    pub memory_bytes: Option<u64>,
    /// Share of the whole CPU since the previous reading. `None` on the first
    /// reading and for processes that cannot be queried.
    pub cpu_percent: Option<f32>,
    /// Together with the pid this identifies one process, so a reused pid is
    /// never ended by mistake. A string because it is larger than JavaScript
    /// can hold exactly as a number.
    pub start_key: Option<String>,
    /// Windows needs this one; fluxCare will not end it.
    pub critical: bool,
    /// "app" (has a window), "windows" (part of Windows) or "background".
    pub group: &'static str,
    /// "running" or "not_responding".
    pub status: &'static str,
    pub priority: Option<&'static str>,
    pub handles: Option<u32>,
    /// Disk read plus write since the previous reading, per second.
    pub disk_bytes_per_sec: Option<u64>,
    /// CPUs the process may use, one bit each. A string: it can exceed 2^53.
    pub affinity: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessList {
    pub processes: Vec<ProcessInfo>,
    pub logical_cores: u32,
    /// fluxCare runs with administrator rights.
    pub elevated: bool,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ServiceState {
    Stopped,
    StartPending,
    StopPending,
    Running,
    ContinuePending,
    PausePending,
    Paused,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StartType {
    Boot,
    System,
    Automatic,
    AutomaticDelayed,
    Manual,
    Disabled,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServiceInfo {
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub state: ServiceState,
    pub start_type: StartType,
    pub pid: Option<u32>,
    pub account: Option<String>,
    pub binary_path: Option<String>,
    pub can_stop: bool,
    /// Windows needs this one; fluxCare will not stop or disable it.
    pub critical: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ServiceAction {
    Start,
    Stop,
    Restart,
}
