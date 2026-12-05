//! Dry-run scanner. It only reads: it lists what a rule would remove and never
//! deletes, moves or changes anything. Safety guarantees:
//!
//! * every rule folder passes `Policy::check_root`, both as written and after
//!   canonicalization (so a junction at the folder itself cannot redirect it);
//! * links (junctions and symlinks) found while walking are counted and never
//!   followed;
//! * every finding is strictly inside the canonical rule folder and passes
//!   `Policy::check_item`;
//! * unreadable items are counted and sampled, never hidden.

use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::models::scan::{Finding, Issue, RuleResult, RuleStatus, ScanReport};
use crate::rules::glob::matches_any;
use crate::rules::model::{is_profile_name, Kind, Rule, Target, PROFILE_SEGMENT};
use crate::rules::vars;
use crate::safety::paths::{is_reparse_point, normalize};
use crate::safety::policy::{check_in_scope, Policy, SafetyError};

pub const MAX_ITEMS_RETURNED: usize = 200;
pub const MAX_ENTRIES_PER_RULE: u64 = 1_000_000;
const MAX_DEPTH: usize = 48;
const MAX_ISSUES_LISTED: usize = 20;

pub struct ScanContext<'a> {
    pub policy: &'a Policy,
    pub resolve: &'a dyn Fn(&str) -> Option<PathBuf>,
    pub cancel: &'a AtomicBool,
    pub max_entries: u64,
    pub now: SystemTime,
}

/// Removes the `\\?\` prefix for display.
pub fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => rest.to_string(),
        _ => text.into_owned(),
    }
}

/// One item found by a scan, kept in memory so the same set can be cleaned later.
#[derive(Debug, Clone)]
pub struct Pending {
    pub path: PathBuf,
    pub is_dir: bool,
    /// The folder was found because it was empty. It may only be removed while still empty.
    pub only_if_empty: bool,
    pub size_bytes: u64,
    pub modified_unix: Option<u64>,
    /// Index into RuleFindings::roots.
    pub root: usize,
}

/// Everything a rule found, not limited to the items shown in the preview.
#[derive(Debug, Clone, Default)]
pub struct RuleFindings {
    pub rule_id: String,
    pub roots: Vec<PathBuf>,
    pub items: Vec<Pending>,
}

#[derive(Default)]
struct Acc {
    all: Vec<Pending>,
    roots: Vec<PathBuf>,
    empty_kind: bool,
    items: Vec<Finding>,
    seen: HashSet<String>,
    item_count: u64,
    total_bytes: u64,
    unreadable_count: u64,
    unreadable: Vec<Issue>,
    blocked_count: u64,
    blocked: Vec<Issue>,
    link_skipped: u64,
    skipped_targets: Vec<Issue>,
    visited: u64,
    limit_reached: bool,
    cancelled: bool,
    scanned_any: bool,
}

impl Acc {
    fn unreadable(&mut self, path: &Path, err: &io::Error) {
        self.unreadable_count += 1;
        if self.unreadable.len() < MAX_ISSUES_LISTED {
            self.unreadable.push(Issue {
                path: display_path(path),
                reason: err.to_string(),
            });
        }
    }

    fn blocked(&mut self, path: &Path, err: &SafetyError) {
        self.blocked_count += 1;
        if self.blocked.len() < MAX_ISSUES_LISTED {
            self.blocked.push(Issue {
                path: display_path(path),
                reason: err.to_string(),
            });
        }
    }

    fn skip_target(&mut self, path: &str, reason: String) {
        self.skipped_targets.push(Issue {
            path: path.to_string(),
            reason,
        });
    }

    /// Counts a finding if it passes every safety check.
    fn record(&mut self, ctx: &ScanContext, root: &Path, finding: Finding) {
        let path = PathBuf::from(&finding.path);
        if let Err(e) = check_in_scope(root, &path).and_then(|_| ctx.policy.check_item(&path)) {
            self.blocked(&path, &e);
            return;
        }
        if !self.seen.insert(normalize(&path)) {
            return; // already found through another target
        }
        self.item_count += 1;
        self.total_bytes += finding.size_bytes;
        self.all.push(Pending {
            path,
            is_dir: finding.is_dir,
            only_if_empty: self.empty_kind,
            size_bytes: finding.size_bytes,
            modified_unix: finding.modified_unix,
            root: self.roots.len().saturating_sub(1),
        });
        self.items.push(finding);
        if self.items.len() > MAX_ITEMS_RETURNED * 4 {
            self.trim();
        }
    }

    fn trim(&mut self) {
        self.items
            .sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes).then(a.path.cmp(&b.path)));
        self.items.truncate(MAX_ITEMS_RETURNED);
    }

    fn should_stop(&mut self, ctx: &ScanContext) -> bool {
        if ctx.cancel.load(Ordering::Relaxed) {
            self.cancelled = true;
            return true;
        }
        self.visited += 1;
        if self.visited > ctx.max_entries {
            self.limit_reached = true;
            return true;
        }
        false
    }
}

fn unix(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// True when the item is old enough. An unknown time never qualifies.
fn old_enough(ctx: &ScanContext, meta: &Metadata, days: Option<u32>) -> bool {
    let Some(days) = days else { return true };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    match ctx.now.duration_since(modified) {
        Ok(age) => age >= Duration::from_secs(u64::from(days) * 86_400),
        Err(_) => false, // modified in the future
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn wanted(target: &Target, name: &str) -> bool {
    matches_any(&target.include, &target.exclude, name)
}

/// Size and file count of a folder, never following links.
fn folder_totals(ctx: &ScanContext, dir: &Path, acc: &mut Acc) -> (u64, u64) {
    let (mut bytes, mut files) = (0u64, 0u64);
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((current, depth)) = stack.pop() {
        let entries = match fs::read_dir(&current) {
            Ok(e) => e,
            Err(e) => {
                acc.unreadable(&current, &e);
                continue;
            }
        };
        for entry in entries {
            if acc.should_stop(ctx) {
                return (bytes, files);
            }
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    acc.unreadable(&current, &e);
                    continue;
                }
            };
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(e) => {
                    acc.unreadable(&path, &e);
                    continue;
                }
            };
            if is_reparse_point(&meta) {
                acc.link_skipped += 1;
            } else if meta.is_dir() {
                if depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                }
            } else {
                bytes += meta.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

fn scan_files_or_folders(ctx: &ScanContext, target: &Target, root: &Path, acc: &mut Acc) {
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) => {
                acc.unreadable(&dir, &e);
                continue;
            }
        };
        for entry in entries {
            if acc.should_stop(ctx) {
                return;
            }
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    acc.unreadable(&dir, &e);
                    continue;
                }
            };
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(e) => {
                    acc.unreadable(&path, &e);
                    continue;
                }
            };
            if is_reparse_point(&meta) {
                acc.link_skipped += 1;
                continue;
            }
            let name = file_name(&path);
            if meta.is_dir() {
                if target.kind == Kind::Folders
                    && wanted(target, &name)
                    && old_enough(ctx, &meta, target.older_than_days)
                {
                    let (bytes, files) = folder_totals(ctx, &path, acc);
                    acc.record(
                        ctx,
                        root,
                        Finding {
                            path: display_path(&path),
                            size_bytes: bytes,
                            modified_unix: meta.modified().ok().and_then(unix),
                            is_dir: true,
                            file_count: Some(files),
                        },
                    );
                    continue; // a found folder is not searched further
                }
                if target.recurse && depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                }
            } else if target.kind == Kind::Files
                && wanted(target, &name)
                && old_enough(ctx, &meta, target.older_than_days)
            {
                acc.record(
                    ctx,
                    root,
                    Finding {
                        path: display_path(&path),
                        size_bytes: meta.len(),
                        modified_unix: meta.modified().ok().and_then(unix),
                        is_dir: false,
                        file_count: None,
                    },
                );
            }
        }
    }
}

/// Returns true if `dir` can be removed as an empty folder. Every removable
/// folder below the root is recorded.
fn scan_empty(
    ctx: &ScanContext,
    target: &Target,
    root: &Path,
    dir: &Path,
    depth: usize,
    acc: &mut Acc,
) -> bool {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            acc.unreadable(dir, &e);
            return false;
        }
    };
    let mut empty = true;
    for entry in entries {
        if acc.should_stop(ctx) {
            return false;
        }
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                acc.unreadable(dir, &e);
                empty = false;
                continue;
            }
        };
        let path = entry.path();
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                acc.unreadable(&path, &e);
                empty = false;
                continue;
            }
        };
        if is_reparse_point(&meta) {
            acc.link_skipped += 1;
            empty = false;
        } else if meta.is_dir() && target.recurse && depth < MAX_DEPTH {
            if !scan_empty(ctx, target, root, &path, depth + 1, acc) {
                empty = false;
            }
        } else {
            empty = false; // a file, or a folder we are not allowed to look into
        }
    }
    if !empty || dir == root {
        return false;
    }
    let Ok(meta) = fs::symlink_metadata(dir) else {
        return false;
    };
    let eligible =
        wanted(target, &file_name(dir)) && old_enough(ctx, &meta, target.older_than_days);
    if eligible {
        acc.record(
            ctx,
            root,
            Finding {
                path: display_path(dir),
                size_bytes: 0,
                modified_unix: meta.modified().ok().and_then(unix),
                is_dir: true,
                file_count: Some(0),
            },
        );
    }
    eligible
}

/// Expands a template to the folders it stands for. Without `{profile}` that is
/// one folder; with it, every real (non-link) profile folder that exists.
fn expand_template(
    ctx: &ScanContext,
    template: &str,
    target: &Target,
) -> Result<Vec<PathBuf>, String> {
    let Some(kind) = target.profiles else {
        return vars::expand(template, ctx.resolve)
            .map(|p| vec![p])
            .map_err(|e| e.to_string());
    };
    let (before, after) = template
        .split_once(PROFILE_SEGMENT)
        .ok_or_else(|| "missing {profile}".to_string())?;
    let parent_template = before.trim_end_matches('\\');
    let after = after.trim_start_matches('\\');
    let parent = vars::expand(parent_template, ctx.resolve).map_err(|e| e.to_string())?;
    let entries = match fs::read_dir(&parent) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_profile_name(kind, &name) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if !meta.is_dir() || is_reparse_point(&meta) {
            continue;
        }
        found.push(if after.is_empty() {
            entry.path()
        } else {
            entry.path().join(after)
        });
    }
    found.sort();
    Ok(found)
}

fn scan_target(ctx: &ScanContext, template: &str, target: &Target, acc: &mut Acc) {
    match expand_template(ctx, template, target) {
        Ok(paths) => {
            for path in paths {
                scan_folder(ctx, template, target, &path, acc);
                if acc.cancelled || acc.limit_reached {
                    break;
                }
            }
        }
        Err(e) => acc.skip_target(template, e),
    }
}

fn scan_folder(ctx: &ScanContext, template: &str, target: &Target, expanded: &Path, acc: &mut Acc) {
    let expanded = expanded.to_path_buf();
    if let Err(e) = ctx.policy.check_root(&expanded) {
        return acc.skip_target(template, e.to_string());
    }
    let meta = match fs::symlink_metadata(&expanded) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return, // not on this PC
        Err(e) => return acc.skip_target(template, e.to_string()),
    };
    if is_reparse_point(&meta) {
        return acc.skip_target(template, "the folder is a link and is not followed".into());
    }
    if !meta.is_dir() {
        return acc.skip_target(template, "not a folder".into());
    }
    let root = match fs::canonicalize(&expanded) {
        Ok(p) => p,
        Err(e) => return acc.skip_target(template, e.to_string()),
    };
    if let Err(e) = ctx.policy.check_root(&root) {
        return acc.skip_target(template, e.to_string());
    }
    acc.scanned_any = true;
    acc.roots.push(root.clone());
    acc.empty_kind = target.kind == Kind::EmptyFolders;
    match target.kind {
        Kind::Files | Kind::Folders => scan_files_or_folders(ctx, target, &root, acc),
        Kind::EmptyFolders => {
            scan_empty(ctx, target, &root, &root, 0, acc);
        }
    }
}

pub fn scan_rule(rule: &Rule, ctx: &ScanContext) -> RuleResult {
    scan_rule_collect(rule, ctx).0
}

/// Like scan_rule, but also returns every finding for a later clean.
pub fn scan_rule_collect(rule: &Rule, ctx: &ScanContext) -> (RuleResult, RuleFindings) {
    let mut acc = Acc::default();
    for target in &rule.targets {
        scan_target(ctx, &target.path, target, &mut acc);
        if acc.cancelled || acc.limit_reached {
            break;
        }
    }
    acc.trim();
    let status = if acc.cancelled {
        RuleStatus::Cancelled
    } else if acc.scanned_any {
        RuleStatus::Scanned
    } else if !acc.skipped_targets.is_empty() {
        RuleStatus::Skipped
    } else {
        RuleStatus::NotPresent
    };
    let findings = RuleFindings {
        rule_id: rule.id.clone(),
        roots: acc.roots,
        items: acc.all,
    };
    let result = RuleResult {
        id: rule.id.clone(),
        name: rule.name.clone(),
        category: rule.category.clone(),
        description: rule.description.clone(),
        risk: rule.risk,
        status,
        item_count: acc.item_count,
        total_bytes: acc.total_bytes,
        items_truncated: acc.item_count > acc.items.len() as u64,
        items: acc.items,
        limit_reached: acc.limit_reached,
        unreadable_count: acc.unreadable_count,
        unreadable: acc.unreadable,
        blocked_count: acc.blocked_count,
        blocked: acc.blocked,
        link_skipped_count: acc.link_skipped,
        skipped_targets: acc.skipped_targets,
    };
    (result, findings)
}

pub fn scan_rules(rules: &[&Rule], ctx: &ScanContext) -> ScanReport {
    scan_rules_collect(rules, ctx, &|_, _, _| {}).0
}

/// Scans the rules in order. on_rule(index, total, rule) is called before each.
pub fn scan_rules_collect(
    rules: &[&Rule],
    ctx: &ScanContext,
    on_rule: &dyn Fn(usize, usize, &Rule),
) -> (ScanReport, Vec<RuleFindings>) {
    let started = std::time::Instant::now();
    let mut results = Vec::with_capacity(rules.len());
    let mut all_findings = Vec::with_capacity(rules.len());
    let mut cancelled = false;
    for (index, rule) in rules.iter().enumerate() {
        if ctx.cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        on_rule(index, rules.len(), rule);
        let (result, findings) = scan_rule_collect(rule, ctx);
        cancelled |= result.status == RuleStatus::Cancelled;
        results.push(result);
        all_findings.push(findings);
        if cancelled {
            break;
        }
    }
    let report = ScanReport {
        scan_id: 0,
        scanned_at_unix: unix(ctx.now).unwrap_or(0),
        duration_ms: started.elapsed().as_millis() as u64,
        cancelled,
        total_items: results.iter().map(|r| r.item_count).sum(),
        total_bytes: results.iter().map(|r| r.total_bytes).sum(),
        rules: results,
    };
    (report, all_findings)
}

/// Checks a previously found item again right before it is acted on (used by
/// Phase 3). The item must still exist, must not have become a link, must be
/// inside the rule's canonical folder and must pass the policy. Nothing is
/// changed here.
pub fn revalidate(policy: &Policy, root: &Path, item: &Path) -> Result<(), SafetyError> {
    let shown = item.display().to_string();
    let canonical_root =
        fs::canonicalize(root).map_err(|_| SafetyError::Unavailable(shown.clone()))?;
    policy.check_root(&canonical_root)?;
    let meta = fs::symlink_metadata(item).map_err(|_| SafetyError::Unavailable(shown.clone()))?;
    if is_reparse_point(&meta) {
        return Err(SafetyError::ReparsePoint(shown));
    }
    // The parent folder is resolved so a link in the middle of the path is caught.
    let parent = item
        .parent()
        .ok_or_else(|| SafetyError::Unavailable(shown.clone()))?;
    let resolved_parent =
        fs::canonicalize(parent).map_err(|_| SafetyError::Unavailable(shown.clone()))?;
    let resolved = resolved_parent.join(item.file_name().unwrap_or_default());
    check_in_scope(&canonical_root, &resolved)?;
    policy.check_item(&resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::model::Risk;
    use crate::safety::policy::Protection;
    use std::fs::File;
    use std::process::Command;

    struct Fixture {
        dir: tempfile::TempDir,
        policy: Policy,
        cancel: AtomicBool,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                dir: tempfile::tempdir().unwrap(),
                policy: Policy::new([]),
                cancel: AtomicBool::new(false),
            }
        }

        fn root(&self) -> PathBuf {
            self.dir.path().join("cache")
        }

        fn write(&self, rel: &str, bytes: usize) -> PathBuf {
            let path = self.root().join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, vec![b'x'; bytes]).unwrap();
            path
        }

        fn ctx<'a>(&'a self, resolve: &'a dyn Fn(&str) -> Option<PathBuf>) -> ScanContext<'a> {
            ScanContext {
                policy: &self.policy,
                resolve,
                cancel: &self.cancel,
                max_entries: MAX_ENTRIES_PER_RULE,
                now: SystemTime::now(),
            }
        }
    }

    fn rule(
        kind: Kind,
        include: &[&str],
        exclude: &[&str],
        recurse: bool,
        days: Option<u32>,
    ) -> Rule {
        Rule {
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
                include: include.iter().map(|s| s.to_string()).collect(),
                exclude: exclude.iter().map(|s| s.to_string()).collect(),
                recurse,
                kind,
                older_than_days: days,
                profiles: None,
            }],
        }
    }

    #[test]
    fn profile_folders_are_expanded_and_others_ignored() {
        use crate::rules::model::Profiles;
        let fx = Fixture::new();
        // %TEMP% = <tmp>/cache ; profiles live in <tmp>/cache/User Data/*
        fx.write("User Data/Default/Cache/a.bin", 10);
        fx.write("User Data/Profile 2/Cache/b.bin", 20);
        fx.write("User Data/Profile X/Cache/c.bin", 40);
        fx.write("User Data/System Profile/Cache/d.bin", 80);
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        let mut r = rule(Kind::Files, &["*"], &[], true, None);
        r.targets[0].path = "%TEMP%\\User Data\\{profile}\\Cache".into();
        r.targets[0].profiles = Some(Profiles::Chromium);
        let result = scan_rule(&r, &ctx);
        assert_eq!(result.status, RuleStatus::Scanned);
        assert_eq!(names(&result), ["a.bin", "b.bin"]);
        assert_eq!(result.total_bytes, 30);
    }

    #[test]
    fn missing_profile_parent_means_not_present() {
        use crate::rules::model::Profiles;
        let fx = Fixture::new();
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        let mut r = rule(Kind::Files, &["*"], &[], true, None);
        r.targets[0].path = "%TEMP%\\Nope\\{profile}\\Cache".into();
        r.targets[0].profiles = Some(Profiles::Firefox);
        assert_eq!(scan_rule(&r, &ctx).status, RuleStatus::NotPresent);
    }

    fn names(result: &RuleResult) -> Vec<String> {
        let mut v: Vec<String> = result
            .items
            .iter()
            .map(|i| file_name(Path::new(&i.path)))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn finds_matching_files_recursively_with_sizes() {
        let fx = Fixture::new();
        fx.write("a.tmp", 10);
        fx.write("b.log", 5);
        fx.write("sub/c.tmp", 20);
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        let r = scan_rule(&rule(Kind::Files, &["*.tmp"], &[], true, None), &ctx);
        assert_eq!(r.status, RuleStatus::Scanned);
        assert_eq!(r.item_count, 2);
        assert_eq!(r.total_bytes, 30);
        assert_eq!(names(&r), ["a.tmp", "c.tmp"]);
        // sorted largest first
        assert_eq!(r.items[0].size_bytes, 20);
    }

    #[test]
    fn non_recursive_and_exclude_are_respected() {
        let fx = Fixture::new();
        fx.write("a.tmp", 1);
        fx.write("keep.tmp", 1);
        fx.write("sub/c.tmp", 1);
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        let r = scan_rule(
            &rule(Kind::Files, &["*.tmp"], &["keep*"], false, None),
            &ctx,
        );
        assert_eq!(names(&r), ["a.tmp"]);
    }

    #[test]
    fn age_filter_keeps_recent_files() {
        let fx = Fixture::new();
        let old = fx.write("old.tmp", 1);
        fx.write("new.tmp", 1);
        let two_days_ago = SystemTime::now() - Duration::from_secs(2 * 86_400);
        File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(two_days_ago)
            .unwrap();
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        let r = scan_rule(&rule(Kind::Files, &["*"], &[], true, Some(1)), &ctx);
        assert_eq!(names(&r), ["old.tmp"]);
    }

    #[test]
    fn folders_kind_reports_whole_folders_with_totals() {
        let fx = Fixture::new();
        fx.write("cache1/a.bin", 100);
        fx.write("cache1/deep/b.bin", 50);
        fx.write("other/c.bin", 7);
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        let r = scan_rule(&rule(Kind::Folders, &["cache*"], &[], true, None), &ctx);
        assert_eq!(r.item_count, 1);
        assert_eq!(r.items[0].size_bytes, 150);
        assert_eq!(r.items[0].file_count, Some(2));
        assert!(r.items[0].is_dir);
    }

    #[test]
    fn empty_folders_are_found_but_not_ones_with_files() {
        let fx = Fixture::new();
        fx.write("full/a.txt", 1);
        fs::create_dir_all(fx.root().join("empty")).unwrap();
        fs::create_dir_all(fx.root().join("nest/inner")).unwrap();
        fs::create_dir_all(fx.root().join("mixed/inner")).unwrap();
        fx.write("mixed/f.txt", 1);
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        let r = scan_rule(&rule(Kind::EmptyFolders, &["*"], &[], true, None), &ctx);
        // empty, nest, nest\inner, mixed\inner. Never the rule folder itself.
        assert_eq!(r.item_count, 4);
        let paths: Vec<String> = r.items.iter().map(|i| i.path.to_lowercase()).collect();
        assert!(!paths.iter().any(|p| p.ends_with("\\full")));
        assert!(!paths.iter().any(|p| p.ends_with("\\mixed")));
        assert!(!paths.iter().any(|p| p.ends_with("\\cache")));
    }

    #[test]
    fn missing_folder_is_not_present_and_unknown_variable_is_skipped() {
        let fx = Fixture::new();
        let missing = fx.dir.path().join("nope");
        let resolve = move |_: &str| Some(missing.clone());
        let ctx = fx.ctx(&resolve);
        let r = scan_rule(&rule(Kind::Files, &["*"], &[], true, None), &ctx);
        assert_eq!(r.status, RuleStatus::NotPresent);

        let none = |_: &str| None;
        let ctx = fx.ctx(&none);
        let r = scan_rule(&rule(Kind::Files, &["*"], &[], true, None), &ctx);
        assert_eq!(r.status, RuleStatus::Skipped);
        assert_eq!(r.skipped_targets.len(), 1);
    }

    #[test]
    fn protected_folders_are_refused() {
        let mut fx = Fixture::new();
        fx.write("a.tmp", 1);
        fx.policy = Policy::new([(fx.root(), Protection::Subtree)]);
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        let r = scan_rule(&rule(Kind::Files, &["*"], &[], true, None), &ctx);
        assert_eq!(r.status, RuleStatus::Skipped);
        assert_eq!(r.item_count, 0);
    }

    #[test]
    fn protected_subfolders_are_reported_as_blocked_not_listed() {
        let mut fx = Fixture::new();
        fx.write("ok.tmp", 1);
        fx.write("secret/s.tmp", 1);
        fx.policy = Policy::new([(fx.root().join("secret"), Protection::Subtree)]);
        // The rule folder contains a protected folder, so the folder itself is refused.
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        let r = scan_rule(&rule(Kind::Files, &["*"], &[], true, None), &ctx);
        assert_eq!(r.status, RuleStatus::Skipped);
        assert_eq!(r.item_count, 0);
    }

    #[test]
    fn cancel_stops_the_scan() {
        let fx = Fixture::new();
        fx.write("a.tmp", 1);
        fx.cancel.store(true, Ordering::Relaxed);
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        let report = scan_rules(&[&rule(Kind::Files, &["*"], &[], true, None)], &ctx);
        assert!(report.cancelled);
        assert_eq!(report.total_items, 0);
    }

    #[test]
    fn entry_limit_is_reported() {
        let fx = Fixture::new();
        for i in 0..10 {
            fx.write(&format!("f{i}.tmp"), 1);
        }
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let mut ctx = fx.ctx(&resolve);
        ctx.max_entries = 3;
        let r = scan_rule(&rule(Kind::Files, &["*"], &[], true, None), &ctx);
        assert!(r.limit_reached);
        assert!(r.item_count <= 3);
    }

    /// Creates a directory junction with `mklink /J`. Returns false if it fails.
    fn make_junction(link: &Path, target: &Path) -> bool {
        Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    #[test]
    fn junction_inside_the_rule_folder_is_never_followed() {
        let fx = Fixture::new();
        fx.write("a.tmp", 1);
        let outside = fx.dir.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("precious.docx"), b"important").unwrap();
        if !make_junction(&fx.root().join("link"), &outside) {
            eprintln!("skipping: cannot create junction here");
            return;
        }
        let root = fx.root();
        let resolve = move |_: &str| Some(root.clone());
        let ctx = fx.ctx(&resolve);
        for kind in [Kind::Files, Kind::Folders, Kind::EmptyFolders] {
            let r = scan_rule(&rule(kind, &["*"], &[], true, None), &ctx);
            assert!(
                !r.items
                    .iter()
                    .any(|i| i.path.contains("precious") || i.path.ends_with("link")),
                "{kind:?} leaked a path through the junction: {:?}",
                r.items
            );
            assert!(r.link_skipped_count >= 1, "{kind:?}");
        }
        let r = scan_rule(&rule(Kind::Files, &["*"], &[], true, None), &ctx);
        assert_eq!(names(&r), ["a.tmp"]);
        assert!(outside.join("precious.docx").exists());
    }

    #[test]
    fn rule_folder_that_is_a_junction_is_refused() {
        let fx = Fixture::new();
        let outside = fx.dir.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("precious.docx"), b"important").unwrap();
        let link = fx.dir.path().join("linked");
        if !make_junction(&link, &outside) {
            eprintln!("skipping: cannot create junction here");
            return;
        }
        let resolve = move |_: &str| Some(link.clone());
        let ctx = fx.ctx(&resolve);
        let r = scan_rule(&rule(Kind::Files, &["*"], &[], true, None), &ctx);
        assert_eq!(r.status, RuleStatus::Skipped);
        assert_eq!(r.item_count, 0);
    }

    #[test]
    fn revalidate_accepts_normal_items_and_rejects_changes() {
        let fx = Fixture::new();
        let file = fx.write("a.tmp", 1);
        assert!(revalidate(&fx.policy, &fx.root(), &file).is_ok());

        // gone
        fs::remove_file(&file).unwrap();
        assert!(matches!(
            revalidate(&fx.policy, &fx.root(), &file),
            Err(SafetyError::Unavailable(_))
        ));

        // outside the rule folder
        let other = fx.dir.path().join("other.txt");
        fs::write(&other, b"x").unwrap();
        assert!(matches!(
            revalidate(&fx.policy, &fx.root(), &other),
            Err(SafetyError::OutOfScope(_))
        ));

        // a path that now goes through a junction
        let outside = fx.dir.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("p.txt"), b"x").unwrap();
        let link = fx.root().join("link");
        if make_junction(&link, &outside) {
            assert!(revalidate(&fx.policy, &fx.root(), &link).is_err());
            assert!(revalidate(&fx.policy, &fx.root(), &link.join("p.txt")).is_err());
        }
    }

    #[test]
    fn display_path_strips_verbatim_prefix() {
        assert_eq!(display_path(Path::new(r"\\?\C:\a\b")), r"C:\a\b");
        assert_eq!(display_path(Path::new(r"C:\a")), r"C:\a");
    }
}
