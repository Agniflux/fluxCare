//! Removes what a scan found, and only that. Every item is checked again right
//! before it is touched: it must still exist, still be a normal file or folder
//! (not a link), still lie inside its rule's folder, still pass the protected-path
//! policy and be unchanged since the preview. Anything that fails a check is
//! skipped and reported, never removed.

pub mod history;

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::models::clean::{CleanMode, CleanReport, RuleCleanResult};
use crate::models::scan::Issue;
use crate::rules::scan::{revalidate, Pending, RuleFindings};
use crate::safety::paths::is_reparse_point;
use crate::safety::policy::{Policy, SafetyError};
use crate::sys::recycle::move_to_recycle_bin;

const BATCH_SIZE: usize = 100;
const MAX_ISSUES_LISTED: usize = 20;

pub struct Job<'a> {
    pub path: &'a Path,
    pub is_dir: bool,
    pub only_if_empty: bool,
}

/// Something that can remove items. One result per job, in order.
pub trait Remover {
    fn remove(&self, jobs: &[Job]) -> Vec<Result<(), String>>;
}

fn friendly(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::PermissionDenied => {
            "access denied (the file may be in use, or need administrator rights)".to_string()
        }
        _ => error.to_string(),
    }
}

/// Deletes for good. A folder that was found because it was empty is removed
/// with `remove_dir`, which fails if anything is inside.
pub struct PermanentRemover;

impl Remover for PermanentRemover {
    fn remove(&self, jobs: &[Job]) -> Vec<Result<(), String>> {
        jobs.iter()
            .map(|job| {
                let result = if !job.is_dir {
                    fs::remove_file(job.path)
                } else if job.only_if_empty {
                    fs::remove_dir(job.path)
                } else {
                    fs::remove_dir_all(job.path)
                };
                result.map_err(|e| friendly(&e))
            })
            .collect()
    }
}

/// Moves to the Recycle Bin. If a batch fails, the items are retried one by
/// one so a single locked file does not block the rest.
pub struct RecycleRemover;

impl Remover for RecycleRemover {
    fn remove(&self, jobs: &[Job]) -> Vec<Result<(), String>> {
        let paths: Vec<&Path> = jobs.iter().map(|j| j.path).collect();
        if move_to_recycle_bin(&paths).is_ok() {
            return jobs.iter().map(|_| Ok(())).collect();
        }
        jobs.iter()
            .map(|job| {
                // The failed batch may already have moved some items.
                if fs::symlink_metadata(job.path).is_err() {
                    return Ok(());
                }
                move_to_recycle_bin(&[job.path])
            })
            .collect()
    }
}

pub struct CleanContext<'a> {
    pub policy: &'a Policy,
    pub remover: &'a dyn Remover,
    pub cancel: &'a AtomicBool,
    pub mode: CleanMode,
    /// `progress(done, total, rule name)`
    pub progress: &'a dyn Fn(u64, u64, &str),
}

enum Verdict {
    Ready,
    Gone,
    Skip(String),
}

fn unix(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

fn verdict(policy: &Policy, findings: &RuleFindings, item: &Pending) -> Verdict {
    let Some(root) = findings.roots.get(item.root) else {
        return Verdict::Skip("its folder is unknown".into());
    };
    match revalidate(policy, root, &item.path) {
        Ok(()) => {}
        Err(SafetyError::Unavailable(_)) => return Verdict::Gone,
        Err(SafetyError::ReparsePoint(_)) => return Verdict::Skip("it is now a link".into()),
        Err(e) => return Verdict::Skip(e.to_string()),
    }
    let Ok(meta) = fs::symlink_metadata(&item.path) else {
        return Verdict::Gone;
    };
    if is_reparse_point(&meta) {
        return Verdict::Skip("it is now a link".into());
    }
    if meta.is_dir() != item.is_dir {
        return Verdict::Skip("it changed from a file to a folder or back".into());
    }
    if item.only_if_empty {
        // Removing a child changes the folder's time, so only emptiness is checked.
        match fs::read_dir(&item.path) {
            Ok(mut entries) => {
                if entries.next().is_some() {
                    return Verdict::Skip("it is no longer empty".into());
                }
            }
            Err(e) => return Verdict::Skip(friendly(&e)),
        }
    } else if meta.modified().ok().and_then(unix) != item.modified_unix {
        return Verdict::Skip("it changed after the preview".into());
    }
    Verdict::Ready
}

fn depth(path: &Path) -> usize {
    path.components().count()
}

fn log_line(log: &mut Option<&mut dyn Write>, state: &str, path: &Path, note: &str) {
    if let Some(w) = log {
        let _ = if note.is_empty() {
            writeln!(w, "{state}\t{}", path.display())
        } else {
            writeln!(w, "{state}\t{}\t{note}", path.display())
        };
    }
}

fn add_issue(list: &mut Vec<Issue>, path: &Path, reason: &str) {
    if list.len() < MAX_ISSUES_LISTED {
        list.push(Issue {
            path: path.display().to_string(),
            reason: reason.to_string(),
        });
    }
}

/// Cleans the given rules. `rules` pairs a display name with that rule's findings.
pub fn clean(
    rules: &[(String, &RuleFindings)],
    ctx: &CleanContext,
    mut log: Option<&mut dyn Write>,
) -> CleanReport {
    let started = std::time::Instant::now();
    let started_at = unix(SystemTime::now()).unwrap_or(0);
    let total: u64 = rules.iter().map(|(_, f)| f.items.len() as u64).sum();
    let mut done = 0u64;
    let mut cancelled = false;
    let mut results = Vec::with_capacity(rules.len());

    'rules: for (name, findings) in rules {
        let mut result = RuleCleanResult {
            id: findings.rule_id.clone(),
            name: name.clone(),
            removed_count: 0,
            removed_bytes: 0,
            already_gone_count: 0,
            skipped_count: 0,
            skipped: Vec::new(),
            failed_count: 0,
            failed: Vec::new(),
        };

        // Deepest first, so a folder is looked at after what is inside it.
        let mut order: Vec<&Pending> = findings.items.iter().collect();
        order.sort_by_key(|i| std::cmp::Reverse(depth(&i.path)));

        let mut index = 0;
        while index < order.len() {
            if ctx.cancel.load(Ordering::Relaxed) {
                cancelled = true;
                results.push(result);
                break 'rules;
            }
            // Empty folders go one at a time: removing one changes its parent.
            let group_is_empty_folders = order[index].only_if_empty;
            let limit = if group_is_empty_folders {
                1
            } else {
                BATCH_SIZE
            };
            let mut ready: Vec<&Pending> = Vec::new();
            let mut taken = 0;
            while index < order.len() && taken < limit {
                let item = order[index];
                if item.only_if_empty != group_is_empty_folders {
                    break;
                }
                index += 1;
                taken += 1;
                match verdict(ctx.policy, findings, item) {
                    Verdict::Ready => ready.push(item),
                    Verdict::Gone => {
                        result.already_gone_count += 1;
                        log_line(&mut log, "gone", &item.path, "");
                    }
                    Verdict::Skip(reason) => {
                        result.skipped_count += 1;
                        add_issue(&mut result.skipped, &item.path, &reason);
                        log_line(&mut log, "skipped", &item.path, &reason);
                    }
                }
            }
            if !ready.is_empty() {
                let jobs: Vec<Job> = ready
                    .iter()
                    .map(|i| Job {
                        path: &i.path,
                        is_dir: i.is_dir,
                        only_if_empty: i.only_if_empty,
                    })
                    .collect();
                for (item, outcome) in ready.iter().zip(ctx.remover.remove(&jobs)) {
                    match outcome {
                        Ok(()) => {
                            result.removed_count += 1;
                            result.removed_bytes += item.size_bytes;
                            log_line(&mut log, "removed", &item.path, "");
                        }
                        Err(reason) => {
                            result.failed_count += 1;
                            add_issue(&mut result.failed, &item.path, &reason);
                            log_line(&mut log, "failed", &item.path, &reason);
                        }
                    }
                }
            }
            done += taken as u64;
            (ctx.progress)(done, total, name);
        }
        results.push(result);
    }

    CleanReport {
        mode: ctx.mode,
        started_at_unix: started_at,
        duration_ms: started.elapsed().as_millis() as u64,
        cancelled,
        removed_count: results.iter().map(|r| r.removed_count).sum(),
        removed_bytes: results.iter().map(|r| r.removed_bytes).sum(),
        skipped_count: results.iter().map(|r| r.skipped_count).sum(),
        failed_count: results.iter().map(|r| r.failed_count).sum(),
        rules: results,
        log_file: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::model::{Kind, Risk, Rule, Target};
    use crate::rules::scan::{scan_rule_collect, ScanContext, MAX_ENTRIES_PER_RULE};
    use crate::safety::policy::Protection;
    use std::path::PathBuf;
    use std::time::Duration;

    struct Fixture {
        dir: tempfile::TempDir,
        cancel: AtomicBool,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                dir: tempfile::tempdir().unwrap(),
                cancel: AtomicBool::new(false),
            }
        }
        fn root(&self) -> PathBuf {
            self.dir.path().join("cache")
        }
        fn write(&self, rel: &str, bytes: usize) -> PathBuf {
            let p = self.root().join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, vec![b'x'; bytes]).unwrap();
            p
        }
        fn scan(&self, kind: Kind, policy: &Policy) -> RuleFindings {
            let root = self.root();
            let resolve = move |_: &str| Some(root.clone());
            let ctx = ScanContext {
                policy,
                resolve: &resolve,
                cancel: &self.cancel,
                max_entries: MAX_ENTRIES_PER_RULE,
                now: SystemTime::now(),
            };
            let rule = Rule {
                id: "test.rule".into(),
                name: "Test".into(),
                category: "Windows".into(),
                description: "Test".into(),
                app: None,
                process: None,
                topic: None,
                default_on: false,
                risk: Risk::Low,
                targets: vec![Target {
                    path: "%TEMP%".into(),
                    include: vec!["*".into()],
                    exclude: vec![],
                    recurse: true,
                    kind,
                    older_than_days: None,
                    profiles: None,
                }],
            };
            scan_rule_collect(&rule, &ctx).1
        }
    }

    fn run(
        policy: &Policy,
        findings: &RuleFindings,
        remover: &dyn Remover,
        cancel: &AtomicBool,
    ) -> CleanReport {
        let ctx = CleanContext {
            policy,
            remover,
            cancel,
            mode: CleanMode::Permanent,
            progress: &|_, _, _| {},
        };
        clean(&[("Test".to_string(), findings)], &ctx, None)
    }

    #[test]
    fn removes_exactly_what_was_found() {
        let fx = Fixture::new();
        let a = fx.write("a.tmp", 10);
        let b = fx.write("sub/b.tmp", 20);
        let outside = fx.dir.path().join("keep.txt");
        fs::write(&outside, b"keep").unwrap();
        let policy = Policy::new([]);
        let findings = fx.scan(Kind::Files, &policy);
        let report = run(&policy, &findings, &PermanentRemover, &fx.cancel);
        assert_eq!(report.removed_count, 2);
        assert_eq!(report.removed_bytes, 30);
        assert!(!a.exists() && !b.exists());
        assert!(fx.root().join("sub").exists(), "files only, not folders");
        assert!(outside.exists());
    }

    #[test]
    fn files_that_appear_after_the_scan_are_left_alone() {
        let fx = Fixture::new();
        fx.write("a.tmp", 1);
        let policy = Policy::new([]);
        let findings = fx.scan(Kind::Files, &policy);
        let late = fx.write("late.tmp", 1);
        let report = run(&policy, &findings, &PermanentRemover, &fx.cancel);
        assert_eq!(report.removed_count, 1);
        assert!(late.exists());
    }

    #[test]
    fn items_changed_after_the_scan_are_skipped() {
        let fx = Fixture::new();
        let a = fx.write("a.tmp", 1);
        let policy = Policy::new([]);
        let findings = fx.scan(Kind::Files, &policy);
        let later = SystemTime::now() + Duration::from_secs(3600);
        fs::File::options()
            .write(true)
            .open(&a)
            .unwrap()
            .set_modified(later)
            .unwrap();
        let report = run(&policy, &findings, &PermanentRemover, &fx.cancel);
        assert_eq!(report.removed_count, 0);
        assert_eq!(report.skipped_count, 1);
        assert!(a.exists());
    }

    #[test]
    fn items_removed_by_someone_else_are_counted_as_gone() {
        let fx = Fixture::new();
        let a = fx.write("a.tmp", 1);
        fx.write("b.tmp", 1);
        let policy = Policy::new([]);
        let findings = fx.scan(Kind::Files, &policy);
        fs::remove_file(a).unwrap();
        let report = run(&policy, &findings, &PermanentRemover, &fx.cancel);
        assert_eq!(report.rules[0].already_gone_count, 1);
        assert_eq!(report.removed_count, 1);
    }

    #[test]
    fn empty_folders_are_removed_deepest_first_and_never_with_contents() {
        let fx = Fixture::new();
        fs::create_dir_all(fx.root().join("a/b/c")).unwrap();
        fs::create_dir_all(fx.root().join("keep")).unwrap();
        let policy = Policy::new([]);
        let findings = fx.scan(Kind::EmptyFolders, &policy);
        // A file appears in "keep" after the scan: it is no longer empty.
        fx.write("keep/new.txt", 5);
        let report = run(&policy, &findings, &PermanentRemover, &fx.cancel);
        assert!(!fx.root().join("a").exists(), "a, b and c are all removed");
        assert!(fx.root().join("keep/new.txt").exists());
        assert_eq!(report.rules[0].removed_count, 3);
        assert_eq!(report.skipped_count, 1);
    }

    #[test]
    fn protected_items_are_never_removed() {
        let fx = Fixture::new();
        let a = fx.write("a.tmp", 1);
        let open = Policy::new([]);
        let findings = fx.scan(Kind::Files, &open);
        // The policy gets stricter between scan and clean.
        let strict = Policy::new([(a.clone(), Protection::Exact)]);
        let report = run(&strict, &findings, &PermanentRemover, &fx.cancel);
        assert_eq!(report.removed_count, 0);
        assert_eq!(report.skipped_count, 1);
        assert!(a.exists());
    }

    struct Failing;
    impl Remover for Failing {
        fn remove(&self, jobs: &[Job]) -> Vec<Result<(), String>> {
            jobs.iter().map(|_| Err("in use".to_string())).collect()
        }
    }

    #[test]
    fn failures_are_counted_and_explained() {
        let fx = Fixture::new();
        let a = fx.write("a.tmp", 1);
        let policy = Policy::new([]);
        let findings = fx.scan(Kind::Files, &policy);
        let report = run(&policy, &findings, &Failing, &fx.cancel);
        assert_eq!(report.failed_count, 1);
        assert_eq!(report.removed_count, 0);
        assert_eq!(report.rules[0].failed[0].reason, "in use");
        assert!(a.exists());
    }

    #[test]
    fn cancel_stops_before_removing() {
        let fx = Fixture::new();
        let a = fx.write("a.tmp", 1);
        let policy = Policy::new([]);
        let findings = fx.scan(Kind::Files, &policy);
        fx.cancel.store(true, Ordering::Relaxed);
        let report = run(&policy, &findings, &PermanentRemover, &fx.cancel);
        assert!(report.cancelled);
        assert!(a.exists());
    }

    #[test]
    fn an_item_swapped_for_a_junction_is_not_followed() {
        let fx = Fixture::new();
        let a = fx.write("sub/a.tmp", 1);
        let victim = fx.dir.path().join("victim");
        fs::create_dir_all(&victim).unwrap();
        fs::write(victim.join("precious.docx"), b"x").unwrap();
        let policy = Policy::new([]);
        let findings = fx.scan(Kind::Files, &policy);
        // After the scan, the folder holding the file is replaced by a junction.
        fs::remove_dir_all(fx.root().join("sub")).unwrap();
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(fx.root().join("sub"))
            .arg(&victim)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !ok {
            eprintln!("skipping: cannot create junction here");
            return;
        }
        fs::write(victim.join("a.tmp"), b"x").unwrap();
        let report = run(&policy, &findings, &PermanentRemover, &fx.cancel);
        assert_eq!(report.removed_count, 0);
        assert!(victim.join("a.tmp").exists());
        assert!(victim.join("precious.docx").exists());
        let _ = a;
    }

    #[test]
    fn the_log_lists_every_item() {
        let fx = Fixture::new();
        fx.write("a.tmp", 1);
        let policy = Policy::new([]);
        let findings = fx.scan(Kind::Files, &policy);
        let ctx = CleanContext {
            policy: &policy,
            remover: &PermanentRemover,
            cancel: &fx.cancel,
            mode: CleanMode::Permanent,
            progress: &|_, _, _| {},
        };
        let mut buffer: Vec<u8> = Vec::new();
        clean(&[("T".to_string(), &findings)], &ctx, Some(&mut buffer));
        let text = String::from_utf8(buffer).unwrap();
        assert!(text.starts_with("removed\t"), "{text}");
        assert!(text.contains("a.tmp"));
    }
}
