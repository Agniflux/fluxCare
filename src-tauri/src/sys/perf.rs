//! Disk and network throughput for the Monitor page.
//!
//! Disk reads and writes come from Windows' performance counters (PDH), the
//! same source as Performance Monitor. Network traffic comes from the adapter
//! byte counters of the physical network adapters. Both are real readings; a
//! value that Windows does not give is `None`, never a made-up number.

use std::time::Instant;

use windows::core::HSTRING;
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};

/// Bytes per second.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Throughput {
    pub disk_read: Option<f64>,
    pub disk_write: Option<f64>,
    pub net_down: Option<f64>,
    pub net_up: Option<f64>,
}

struct Disk {
    letter: char,
    query: PDH_HQUERY,
    read: PDH_HCOUNTER,
    write: PDH_HCOUNTER,
}

/// Remembers the previous readings so each call reports a rate.
pub struct PerfSampler {
    disk: Option<Disk>,
    net_previous: Option<(Instant, u64, u64)>,
}

// SAFETY: the PDH handles are only used while the owning Mutex is held.
unsafe impl Send for PerfSampler {}

impl Default for PerfSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl PerfSampler {
    /// The drive the disk readings are for.
    pub fn disk_letter(&self) -> char {
        self.disk.as_ref().map_or_else(system_drive, |d| d.letter)
    }

    pub fn new() -> Self {
        let mut sampler = Self {
            disk: open_disk(),
            net_previous: None,
        };
        // Prime both sources so the first real call already has a rate.
        let _ = sampler.sample();
        sampler
    }

    pub fn sample(&mut self) -> Throughput {
        let (disk_read, disk_write) = match &self.disk {
            Some(d) => read_disk(d),
            None => (None, None),
        };
        let now = Instant::now();
        let mut net = (None, None);
        if let Some((down, up)) = network_totals() {
            if let Some((at, last_down, last_up)) = self.net_previous {
                let secs = now.duration_since(at).as_secs_f64();
                if secs > 0.05 {
                    net = (
                        down.checked_sub(last_down).map(|d| d as f64 / secs),
                        up.checked_sub(last_up).map(|d| d as f64 / secs),
                    );
                }
            }
            self.net_previous = Some((now, down, up));
        }
        Throughput {
            disk_read,
            disk_write,
            net_down: net.0,
            net_up: net.1,
        }
    }
}

impl Drop for PerfSampler {
    fn drop(&mut self) {
        if let Some(d) = self.disk.take() {
            // SAFETY: the query was opened by `open_disk` and is closed once.
            unsafe {
                PdhCloseQuery(d.query);
            }
        }
    }
}

/// The drive Windows is installed on, for example 'C'.
pub fn system_drive() -> char {
    std::env::var("SystemDrive")
        .ok()
        .and_then(|d| d.chars().next())
        .filter(char::is_ascii_alphabetic)
        .map_or('C', |c| c.to_ascii_uppercase())
}

fn open_disk() -> Option<Disk> {
    let letter = system_drive();
    let read_path = HSTRING::from(format!(r"\LogicalDisk({letter}:)\Disk Read Bytes/sec"));
    let write_path = HSTRING::from(format!(r"\LogicalDisk({letter}:)\Disk Write Bytes/sec"));
    // SAFETY: out parameters are valid locals; the paths are static strings.
    unsafe {
        let mut query = PDH_HQUERY::default();
        if PdhOpenQueryW(None, 0, &mut query) != 0 {
            return None;
        }
        let mut read = PDH_HCOUNTER::default();
        let mut write = PDH_HCOUNTER::default();
        if PdhAddEnglishCounterW(query, &read_path, 0, &mut read) != 0
            || PdhAddEnglishCounterW(query, &write_path, 0, &mut write) != 0
        {
            PdhCloseQuery(query);
            return None;
        }
        PdhCollectQueryData(query);
        Some(Disk {
            letter,
            query,
            read,
            write,
        })
    }
}

fn read_disk(d: &Disk) -> (Option<f64>, Option<f64>) {
    // SAFETY: handles come from `open_disk`; the value struct is a valid local.
    unsafe {
        if PdhCollectQueryData(d.query) != 0 {
            return (None, None);
        }
        let value = |counter: PDH_HCOUNTER| {
            let mut v = PDH_FMT_COUNTERVALUE::default();
            (PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut v) == 0
                && v.CStatus == 0)
                .then(|| v.Anonymous.doubleValue.max(0.0))
        };
        (value(d.read), value(d.write))
    }
}

/// Total bytes received and sent by the physical network adapters that are up.
fn network_totals() -> Option<(u64, u64)> {
    // SAFETY: GetIfTable2 allocates the table, which is freed once below; the
    // rows are only read while it is alive.
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let count = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), count);
        let (mut down, mut up) = (0u64, 0u64);
        for row in rows {
            if is_physical_and_up(row) {
                down = down.saturating_add(row.InOctets);
                up = up.saturating_add(row.OutOctets);
            }
        }
        FreeMibTable(table as *const _);
        Some((down, up))
    }
}

fn is_physical_and_up(row: &MIB_IF_ROW2) -> bool {
    // OperStatus 1 = up. The first flag bit marks a hardware (physical) adapter.
    row.OperStatus.0 == 1 && row.InterfaceAndOperStatusFlags._bitfield & 1 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_are_real_numbers_or_absent() {
        let mut sampler = PerfSampler::new();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let t = sampler.sample();
        for v in [t.disk_read, t.disk_write, t.net_down, t.net_up]
            .into_iter()
            .flatten()
        {
            assert!(v.is_finite() && v >= 0.0);
        }
    }
}
