//! Local operation log. Every clean writes one summary line to
//! `history.jsonl` and a list of every item to `clean-<time>.log`. Nothing is
//! sent anywhere.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use crate::models::clean::{CleanReport, HistoryEntry, HistoryRule};
use crate::sys::known_folders::{known_folder, KnownFolder};

const HISTORY_FILE: &str = "history.jsonl";
const MAX_LOGS_KEPT: usize = 20;
const MAX_HISTORY_KEPT: usize = 200;

/// `%LOCALAPPDATA%\fluxCare\logs`
pub fn default_dir() -> Option<PathBuf> {
    known_folder(KnownFolder::LocalAppData).map(|p| p.join("fluxCare").join("logs"))
}

pub fn log_path(dir: &Path, at_unix: u64) -> PathBuf {
    dir.join(format!("clean-{at_unix}.log"))
}

/// Opens the per-item log for a new run.
pub fn open_log(dir: &Path, at_unix: u64) -> std::io::Result<(File, PathBuf)> {
    fs::create_dir_all(dir)?;
    let path = log_path(dir, at_unix);
    Ok((File::create(&path)?, path))
}

pub fn entry_from(report: &CleanReport) -> HistoryEntry {
    HistoryEntry {
        at_unix: report.started_at_unix,
        mode: report.mode,
        removed_count: report.removed_count,
        removed_bytes: report.removed_bytes,
        skipped_count: report.skipped_count,
        failed_count: report.failed_count,
        cancelled: report.cancelled,
        rules: report
            .rules
            .iter()
            .map(|r| HistoryRule {
                id: r.id.clone(),
                name: r.name.clone(),
                removed_count: r.removed_count,
                removed_bytes: r.removed_bytes,
            })
            .collect(),
        log_file: report.log_file.clone(),
    }
}

pub fn append(dir: &Path, entry: &HistoryEntry) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let line = serde_json::to_string(entry).map_err(std::io::Error::other)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(HISTORY_FILE))?;
    writeln!(file, "{line}")?;
    prune(dir);
    Ok(())
}

/// Newest first. Lines that cannot be read are ignored.
pub fn load(dir: &Path, limit: usize) -> Vec<HistoryEntry> {
    let Ok(file) = File::open(dir.join(HISTORY_FILE)) else {
        return Vec::new();
    };
    let mut entries: Vec<HistoryEntry> = BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .filter_map(|line| serde_json::from_str(&line).ok())
        .collect();
    entries.reverse();
    entries.truncate(limit);
    entries
}

/// Keeps the newest logs and history lines. Only fluxCare's own files are touched.
fn prune(dir: &Path) {
    let mut logs: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("clean-") && n.ends_with(".log"))
        })
        .collect();
    logs.sort();
    while logs.len() > MAX_LOGS_KEPT {
        let _ = fs::remove_file(logs.remove(0));
    }

    let path = dir.join(HISTORY_FILE);
    if let Ok(text) = fs::read_to_string(&path) {
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() > MAX_HISTORY_KEPT {
            let kept = lines[lines.len() - MAX_HISTORY_KEPT..].join("\n");
            let _ = fs::write(&path, format!("{kept}\n"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::clean::CleanMode;

    fn entry(at: u64) -> HistoryEntry {
        HistoryEntry {
            at_unix: at,
            mode: CleanMode::Recycle,
            removed_count: 2,
            removed_bytes: 30,
            skipped_count: 0,
            failed_count: 1,
            cancelled: false,
            rules: vec![HistoryRule {
                id: "windows.user-temp".into(),
                name: "Temp".into(),
                removed_count: 2,
                removed_bytes: 30,
            }],
            log_file: None,
        }
    }

    #[test]
    fn history_round_trips_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        append(dir.path(), &entry(1)).unwrap();
        append(dir.path(), &entry(2)).unwrap();
        let loaded = load(dir.path(), 10);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].at_unix, 2);
        assert_eq!(load(dir.path(), 1).len(), 1);
    }

    #[test]
    fn missing_or_damaged_history_is_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(&dir.path().join("nope"), 5).is_empty());
        fs::write(dir.path().join(HISTORY_FILE), "garbage\n").unwrap();
        append(dir.path(), &entry(3)).unwrap();
        assert_eq!(load(dir.path(), 5).len(), 1);
    }

    #[test]
    fn old_logs_are_pruned_but_other_files_are_not() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..(MAX_LOGS_KEPT as u64 + 5) {
            fs::write(log_path(dir.path(), 1000 + i), b"x").unwrap();
        }
        fs::write(dir.path().join("notes.txt"), b"keep").unwrap();
        append(dir.path(), &entry(9)).unwrap();
        let logs = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("clean-"))
            .count();
        assert_eq!(logs, MAX_LOGS_KEPT);
        assert!(dir.path().join("notes.txt").exists());
        assert!(!log_path(dir.path(), 1000).exists());
    }
}
