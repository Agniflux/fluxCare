use serde::Serialize;

/// Missing values are `None` so the UI can say "not available" instead of
/// showing a guess.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OsInfo {
    pub name: Option<String>,
    pub display_version: Option<String>,
    pub build_number: Option<u32>,
    pub build_revision: Option<u32>,
    pub arch: &'static str,
    pub uptime_seconds: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CpuInfo {
    pub name: Option<String>,
    pub logical_cores: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MachineInfo {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub bios_version: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub used_percent: f32,
}

impl MemoryInfo {
    pub fn from_totals(total_bytes: u64, available_bytes: u64) -> Self {
        let available_bytes = available_bytes.min(total_bytes);
        let used_bytes = total_bytes - available_bytes;
        let used_percent = if total_bytes == 0 {
            0.0
        } else {
            ((used_bytes as f64 / total_bytes as f64) * 100.0) as f32
        };
        Self {
            total_bytes,
            available_bytes,
            used_bytes,
            used_percent,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiskKind {
    Fixed,
    Removable,
    Network,
    Optical,
    RamDisk,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DiskInfo {
    pub mount: String,
    pub label: Option<String>,
    pub file_system: Option<String>,
    pub kind: DiskKind,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemSnapshot {
    pub os: OsInfo,
    pub cpu: CpuInfo,
    pub machine: MachineInfo,
    pub memory: MemoryInfo,
    pub disks: Vec<DiskInfo>,
}

/// Values that change every few seconds. `cpu_percent` is `None` until two
/// samples exist.
#[derive(Debug, Clone, Serialize)]
pub struct LiveUsage {
    pub cpu_percent: Option<f32>,
    pub memory: MemoryInfo,
}

/// One reading for the Monitor page. Throughput is in bytes per second; a
/// value Windows does not give is `None`.
#[derive(Debug, Clone, Serialize)]
pub struct Performance {
    pub cpu_percent: Option<f32>,
    pub memory: MemoryInfo,
    /// The drive the disk readings are for, for example "C:".
    pub disk_drive: String,
    pub disk_read_bps: Option<f64>,
    pub disk_write_bps: Option<f64>,
    pub net_down_bps: Option<f64>,
    pub net_up_bps: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_math() {
        let m = MemoryInfo::from_totals(8_000, 2_000);
        assert_eq!(m.used_bytes, 6_000);
        assert!((m.used_percent - 75.0).abs() < 0.001);
    }

    #[test]
    fn memory_math_edge_cases() {
        assert_eq!(MemoryInfo::from_totals(0, 0).used_percent, 0.0);
        // Available can never exceed total.
        let m = MemoryInfo::from_totals(100, 500);
        assert_eq!((m.used_bytes, m.available_bytes), (0, 100));
    }

    #[test]
    fn disk_kind_serializes_snake_case() {
        assert_eq!(
            serde_json::to_string(&DiskKind::RamDisk).unwrap(),
            "\"ram_disk\""
        );
        assert_eq!(
            serde_json::to_string(&DiskKind::Fixed).unwrap(),
            "\"fixed\""
        );
    }

    #[test]
    fn missing_values_serialize_as_null() {
        let cpu = CpuInfo {
            name: None,
            logical_cores: 4,
        };
        let json = serde_json::to_value(&cpu).unwrap();
        assert!(json["name"].is_null());
        assert_eq!(json["logical_cores"], 4);
    }
}
