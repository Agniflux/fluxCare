//! Command-line dry run, for checking the rules engine on a real PC without
//! opening the window:
//!
//!   fluxcare --list-rules
//!   fluxcare --scan [--rule <id>]... [--items <n>]
//!   fluxcare --list-startup
//!
//! It only reads. Nothing is ever deleted from here.

use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};

use crate::commands::rules::{select_rules, summaries};
use crate::models::scan::RuleStatus;
use crate::rules::catalog;
use crate::rules::scan::{scan_rules, ScanContext, MAX_ENTRIES_PER_RULE};
use crate::rules::vars::system_resolver;
use crate::safety::policy::Policy;
use crate::sys::known_folders::{known_folder, KnownFolder};

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Writes to the console that started us. A release build is a window app
/// with no console of its own, so it attaches to the parent's and writes to
/// `CONOUT$` directly.
fn print(text: &str) {
    // SAFETY: AttachConsole has no memory-safety preconditions; failure only
    // means there is no parent console, and stdout is used instead.
    let attached = unsafe { AttachConsole(ATTACH_PARENT_PROCESS).is_ok() };
    if attached {
        if let Ok(mut console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
            let _ = console.write_all(text.as_bytes());
            return;
        }
    }
    let _ = std::io::stdout().write_all(text.as_bytes());
}

/// Returns `Some(exit_code)` if the arguments asked for a command-line action.
pub fn try_run(args: &[String]) -> Option<i32> {
    match args.first().map(String::as_str) {
        Some("--list-rules") => Some(list_rules()),
        Some("--scan") => Some(scan(&args[1..])),
        Some("--list-startup") => Some(list_startup()),
        Some("--list-apps") => Some(list_apps()),
        Some("--list-tasks") => Some(list_tasks()),
        Some("--list-menu") => Some(list_menu()),
        Some("--perf") => Some(perf()),
        Some("--scan-registry") => Some(scan_registry()),
        Some("--list-updates") => Some(list_updates()),
        Some("--list-drivers") => Some(list_drivers()),
        Some("--list-credentials") => Some(list_credentials()),
        Some("--storage") => Some(storage_report(args.get(1).map(String::as_str))),
        Some("--help") | Some("-h") => {
            print("fluxCare\n  --list-rules\n  --scan [--rule <id>]... [--items <n>]\n");
            Some(0)
        }
        _ => None,
    }
}

/// Read-only check of the Storage scans on a real folder: `--storage <folder>`.
fn storage_report(folder: Option<&str>) -> i32 {
    let Some(folder) = folder else {
        print("usage: fluxcare --storage <folder>\n");
        return 2;
    };
    let root = std::path::Path::new(folder);
    let cancel = AtomicBool::new(false);
    let quiet = |_: u64| {};
    let mut out = String::new();
    let sizes = crate::storage::folder_sizes(root, &cancel, &quiet);
    let _ = writeln!(
        out,
        "{} entries, {} in {} files, {} unreadable",
        sizes.entries.len(),
        format_bytes(sizes.total_bytes),
        sizes.total_files,
        sizes.unreadable
    );
    for e in sizes.entries.iter().take(5) {
        let _ = writeln!(out, "  {:>10}  {}", format_bytes(e.size), e.name);
    }
    let large = crate::storage::large_files(root, 50 * 1_048_576, 5, &cancel, &quiet);
    let _ = writeln!(out, "largest files ({} scanned):", large.scanned_files);
    for f in &large.files {
        let _ = writeln!(out, "  {:>10}  {}", format_bytes(f.size), f.path);
    }
    let dups = crate::storage::find_duplicates(root, 1_048_576, &cancel, &quiet);
    let _ = writeln!(
        out,
        "duplicates: {} groups, {} wasted",
        dups.groups.len(),
        format_bytes(dups.wasted_bytes)
    );
    for g in dups.groups.iter().take(3) {
        let _ = writeln!(
            out,
            "  {} x{}: {}",
            format_bytes(g.size),
            g.files.len(),
            g.files[0].path
        );
    }
    print(&out);
    0
}

fn perf() -> i32 {
    let mut sampler = crate::sys::perf::PerfSampler::new();
    std::thread::sleep(std::time::Duration::from_secs(1));
    print(&format!(
        "{:?}
",
        sampler.sample()
    ));
    0
}

/// Read-only: what the registry check would offer. Nothing is changed.
fn scan_registry() -> i32 {
    let all: Vec<String> = crate::sys::registry_clean::CHECKS
        .iter()
        .map(|c| c.to_string())
        .collect();
    let mut out = String::new();
    for i in crate::sys::registry_clean::scan(&all) {
        let _ = writeln!(
            out,
            "{:<20} {}\\{} -> {}",
            i.check, i.hive, i.key, i.missing
        );
    }
    print(&out);
    0
}

/// Read-only: saved credential names (never passwords).
fn list_credentials() -> i32 {
    let mut out = String::new();
    for c in crate::sys::clearing::list_credentials() {
        let _ = writeln!(out, "{:<22} {}", c.kind, c.target);
    }
    print(&out);
    0
}

/// Read-only: apps winget says have a newer version.
fn list_updates() -> i32 {
    let mut out = String::new();
    match crate::sys::software_update::list_upgrades() {
        Ok(items) => {
            for u in items {
                let _ = writeln!(out, "{:<40} {:<12} -> {}", u.name, u.version, u.available);
            }
        }
        Err(e) => {
            let _ = writeln!(out, "{e}");
        }
    }
    print(&out);
    0
}

/// Read-only: installed drivers.
fn list_drivers() -> i32 {
    let mut out = String::new();
    for d in crate::sys::drivers::list_drivers() {
        let _ = writeln!(
            out,
            "{:<14} {:<44} {:<16} {}",
            d.class,
            d.name,
            d.version,
            d.date.as_deref().unwrap_or("-")
        );
    }
    print(&out);
    0
}

fn list_tasks() -> i32 {
    let mut out = String::new();
    for t in crate::sys::startup_extras::list_tasks() {
        let _ = writeln!(
            out,
            "{:<3} {:<34} {:<22} {}",
            if t.enabled { "on" } else { "off" },
            t.name,
            t.when,
            t.command
        );
    }
    print(&out);
    0
}

fn list_menu() -> i32 {
    let mut out = String::new();
    for m in crate::sys::startup_extras::list_menu() {
        let _ = writeln!(
            out,
            "{:<3} {:<18} {:<40} {}",
            if m.enabled { "on" } else { "off" },
            m.scope,
            m.name,
            m.command
        );
    }
    print(&out);
    0
}

fn list_apps() -> i32 {
    let mut out = String::new();
    for a in crate::sys::apps::list() {
        let _ = writeln!(
            out,
            "{:<44} {:<14} {:<10} {:>10}  {}{}",
            a.name,
            a.version.as_deref().unwrap_or("-"),
            a.install_date.as_deref().unwrap_or("-"),
            a.size_bytes
                .map_or("-".to_string(), |b| format!("{} MB", b / 1_048_576)),
            if a.can_uninstall {
                ""
            } else {
                "[no uninstall] "
            },
            a.publisher.as_deref().unwrap_or("-")
        );
    }
    print(&out);
    0
}

fn list_startup() -> i32 {
    let mut out = String::new();
    for e in crate::sys::startup::list() {
        let _ = writeln!(
            out,
            "{:<3} {:<32} {:<26} {}  [{}]",
            if e.enabled { "on" } else { "off" },
            e.name,
            e.publisher.as_deref().unwrap_or("-"),
            e.command,
            e.source
        );
    }
    print(&out);
    0
}

fn list_rules() -> i32 {
    let rules = match catalog::load() {
        Ok(r) => r,
        Err(e) => {
            print(&format!("Rule catalog is invalid: {e}\n"));
            return 1;
        }
    };
    let mut out = String::new();
    for s in summaries(&rules) {
        let _ = writeln!(
            out,
            "{:<36} {:<12} risk={:?} default={}  {}",
            s.id,
            s.category,
            s.risk,
            s.default_on,
            s.folders.join("; ")
        );
    }
    print(&out);
    0
}

fn scan(args: &[String]) -> i32 {
    let mut ids: Vec<String> = Vec::new();
    let mut items_shown = 0usize;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--rule" => match it.next() {
                Some(id) => ids.push(id.clone()),
                None => {
                    print("--rule needs a rule id\n");
                    return 2;
                }
            },
            "--items" => match it.next().and_then(|n| n.parse().ok()) {
                Some(n) => items_shown = n,
                None => {
                    print("--items needs a number\n");
                    return 2;
                }
            },
            other => {
                print(&format!("unknown option: {other}\n"));
                return 2;
            }
        }
    }
    let rules = match catalog::load() {
        Ok(r) => r,
        Err(e) => {
            print(&format!("Rule catalog is invalid: {e}\n"));
            return 1;
        }
    };
    if ids.is_empty() {
        ids = rules.iter().map(|r| r.id.clone()).collect();
    }
    let chosen = match select_rules(&rules, &ids) {
        Ok(c) => c,
        Err(e) => {
            print(&format!("{e}\n"));
            return 2;
        }
    };
    let policy = Policy::system();
    let cancel = AtomicBool::new(false);
    let ctx = ScanContext {
        policy: &policy,
        resolve: &system_resolver,
        cancel: &cancel,
        max_entries: MAX_ENTRIES_PER_RULE,
        now: SystemTime::now(),
    };
    let report = scan_rules(&chosen, &ctx);

    let mut out = String::from("fluxCare dry run. Nothing was changed.\n\n");
    for r in &report.rules {
        let status = match r.status {
            RuleStatus::Scanned => "scanned",
            RuleStatus::NotPresent => "not on this PC",
            RuleStatus::Skipped => "skipped",
            RuleStatus::Cancelled => "cancelled",
        };
        let _ = writeln!(
            out,
            "{:<36} {:<15} {:>8} items {:>10}  unreadable={} blocked={} links_skipped={}{}",
            r.id,
            status,
            r.item_count,
            format_bytes(r.total_bytes),
            r.unreadable_count,
            r.blocked_count,
            r.link_skipped_count,
            if r.limit_reached {
                "  LIMIT REACHED"
            } else {
                ""
            }
        );
        for s in &r.skipped_targets {
            let _ = writeln!(out, "    skipped {}: {}", s.path, s.reason);
        }
        for b in &r.blocked {
            let _ = writeln!(out, "    blocked {}: {}", b.path, b.reason);
        }
        for item in r.items.iter().take(items_shown) {
            let _ = writeln!(
                out,
                "    {:>10}  {}",
                format_bytes(item.size_bytes),
                item.path
            );
        }
    }
    let _ = writeln!(
        out,
        "\nTotal: {} items, {} in {} ms",
        report.total_items,
        format_bytes(report.total_bytes),
        report.duration_ms
    );
    if let Some(docs) = known_folder(KnownFolder::Documents) {
        let _ = writeln!(out, "(Protected, for reference: {})", docs.display());
    }
    print(&out);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrelated_arguments_are_ignored() {
        assert_eq!(try_run(&[]), None);
        assert_eq!(try_run(&["--something-else".to_string()]), None);
    }

    #[test]
    fn bytes_are_formatted() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }
}
