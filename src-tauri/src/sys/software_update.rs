//! Software updates through Windows' own package manager (`winget`). Listing
//! only reads; an update runs only for one app the user chose, after a
//! confirmation. The program is the one Windows installs for the current user,
//! started by full path with fixed options.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use serde::Serialize;

use crate::sys::repair::{run_process, Outcome};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Upgrade {
    pub name: String,
    pub id: String,
    pub version: String,
    pub available: String,
    pub source: String,
}

pub fn winget_path() -> Option<PathBuf> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    let path = PathBuf::from(base)
        .join("Microsoft")
        .join("WindowsApps")
        .join("winget.exe");
    path.exists().then_some(path)
}

/// Reads the table `winget upgrade` prints. Columns are found from the header
/// line, so the width of the table does not matter. Reading stops at the first
/// blank line after the table.
pub fn parse_upgrades(text: &str) -> Vec<Upgrade> {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    let Some(header_at) = lines.iter().position(|l| {
        l.trim_start().starts_with("Name") && l.contains(" Id ") && l.contains("Available")
    }) else {
        return Vec::new();
    };
    let header: Vec<char> = lines[header_at].chars().collect();
    let col = |word: &str| -> Option<usize> {
        let w: Vec<char> = word.chars().collect();
        (0..header.len().saturating_sub(w.len() - 1))
            .find(|&i| header[i..i + w.len()] == w[..] && (i == 0 || header[i - 1] == ' '))
    };
    let (Some(id), Some(version), Some(available)) = (col("Id"), col("Version"), col("Available"))
    else {
        return Vec::new();
    };
    let source = col("Source");
    let mut out = Vec::new();
    // Skip the dashes line under the header.
    for line in lines.iter().skip(header_at + 2) {
        if line.trim().is_empty() {
            break;
        }
        let chars: Vec<char> = line.chars().collect();
        let part = |from: usize, to: Option<usize>| -> String {
            let end = to.unwrap_or(chars.len()).min(chars.len());
            if from >= end {
                return String::new();
            }
            chars[from..end]
                .iter()
                .collect::<String>()
                .trim()
                .to_string()
        };
        let row = Upgrade {
            name: part(0, Some(id)),
            id: part(id, Some(version)),
            version: part(version, Some(available)),
            available: part(available, source),
            source: source.map(|s| part(s, None)).unwrap_or_default(),
        };
        if !row.id.is_empty() && !row.id.contains(' ') && !row.available.is_empty() {
            out.push(row);
        }
    }
    out
}

fn decode(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Apps winget knows a newer version of. Contacts winget's sources (a network
/// request made by Windows' own tool) and changes nothing.
pub fn list_upgrades() -> Result<Vec<Upgrade>, String> {
    use std::os::windows::process::CommandExt;
    let exe = winget_path().ok_or("Windows Package Manager (winget) is not installed.")?;
    let output = std::process::Command::new(exe)
        .args(["upgrade", "--disable-interactivity"])
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| format!("winget could not start: {e}"))?;
    Ok(parse_upgrades(&decode(&output.stdout)))
}

/// Updates one app. `id` must be on a fresh list, so only an app the user saw
/// can be updated.
pub fn upgrade(
    id: &str,
    cancel: &AtomicBool,
    on_line: &mut dyn FnMut(&str),
) -> Result<Outcome, String> {
    let fresh = list_upgrades()?;
    let item = fresh
        .iter()
        .find(|u| u.id == id)
        .ok_or("That app no longer has an update. Refresh the list.")?;
    let exe = winget_path().ok_or("Windows Package Manager (winget) is not installed.")?;
    let mut args = vec![
        "upgrade".to_string(),
        "--id".into(),
        item.id.clone(),
        "--exact".into(),
        "--disable-interactivity".into(),
        "--accept-source-agreements".into(),
        "--accept-package-agreements".into(),
    ];
    if !item.source.is_empty() {
        args.push("--source".into());
        args.push(item.source.clone());
    }
    run_process(&exe, &args, cancel, on_line)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
   -\r
Name                          Id                       Version     Available   Source\r
---------------------------------------------------------------------------------------\r
7-Zip 24.09 (x64)             7zip.7zip                24.09       26.06       winget\r
Microsoft Teams Meeting Add-in XP8BT8DW290MPQ          1.24.28402  1.25.24601  msstore\r
Rustup: the Rust toolchain    Rustlang.Rustup          1.29.1      1.29.3      winget\r
3 upgrades available.\r
\r
The following packages have an upgrade available, but require explicit targeting:\r
Name   Id        Version  Available\r
-------------------------------------\r
Other  Other.Id  1        2\r
";

    #[test]
    fn reads_the_table_and_stops_at_the_blank_line() {
        let rows = parse_upgrades(SAMPLE);
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert_eq!(rows[0].name, "7-Zip 24.09 (x64)");
        assert_eq!(rows[0].id, "7zip.7zip");
        assert_eq!(rows[0].version, "24.09");
        assert_eq!(rows[0].available, "26.06");
        assert_eq!(rows[0].source, "winget");
        assert_eq!(rows[1].source, "msstore");
        assert_eq!(rows[2].name, "Rustup: the Rust toolchain");
    }

    #[test]
    fn no_table_means_no_rows() {
        assert!(parse_upgrades("No installed package found matching input criteria.").is_empty());
        assert!(parse_upgrades("").is_empty());
    }

    #[test]
    fn the_summary_line_is_not_a_row() {
        let rows = parse_upgrades(SAMPLE);
        assert!(rows.iter().all(|r| !r.name.contains("upgrades available")));
    }

    /// Real winget, real network, read-only. Run by hand: `cargo test real_listing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_listing() {
        let rows = list_upgrades().unwrap();
        for r in rows.iter().take(5) {
            println!(
                "{} | {} | {} -> {} | {}",
                r.name, r.id, r.version, r.available, r.source
            );
        }
        assert!(rows.iter().all(|r| !r.id.is_empty() && !r.id.contains(' ')));
    }
}
