use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use tauri::{AppHandle, Emitter, State};

use crate::cleaner::{self, history, CleanContext, PermanentRemover, RecycleRemover, Remover};
use crate::error::AppError;
use crate::models::clean::{CleanMode, CleanReport, HistoryEntry, Progress};
use crate::models::scan::{RuleSummary, ScanReport};
use crate::rules::catalog;
use crate::rules::model::{Rule, PROFILE_SEGMENT};
use crate::rules::scan::{scan_rules_collect, RuleFindings, ScanContext, MAX_ENTRIES_PER_RULE};
use crate::rules::vars;
use crate::rules::vars::system_resolver;
use crate::safety::policy::Policy;
use crate::sys::processes;

const MAX_RULE_IDS: usize = 200;
/// A preview older than this must be redone before anything is removed.
const SCAN_MAX_AGE: Duration = Duration::from_secs(30 * 60);
const PROGRESS_EVENT: &str = "fluxcare-progress";

/// What the last scan found. A clean can only act on this, so only items the
/// user previewed can ever be removed.
struct StoredScan {
    id: u64,
    at: Instant,
    findings: Vec<RuleFindings>,
}

/// Shared by the scan, clean and cancel commands.
#[derive(Default)]
pub struct ScanState {
    cancel: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    last: Mutex<Option<StoredScan>>,
    next_id: AtomicU64,
}

impl ScanState {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Clears the "running" flag when the scan ends, even if it panics.
struct RunningGuard(Arc<AtomicBool>);

impl Drop for RunningGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn load_catalog() -> Result<Vec<Rule>, AppError> {
    catalog::load().map_err(|e| AppError::Internal(format!("rule catalog is invalid: {e}")))
}

/// Whether the folder that holds a rule's data exists on this PC.
fn rule_installed(rule: &Rule, resolve: &dyn Fn(&str) -> Option<std::path::PathBuf>) -> bool {
    rule.targets.iter().any(|t| {
        let template = t
            .path
            .split_once(PROFILE_SEGMENT)
            .map_or(t.path.as_str(), |(before, _)| before.trim_end_matches('\\'));
        vars::expand(template, resolve).is_ok_and(|p| p.is_dir())
    })
}

/// `installed` and `running` are only worked out for rules that name a program.
pub fn summaries(rules: &[Rule]) -> Vec<RuleSummary> {
    let running: Vec<String> = if rules.iter().any(|r| r.process.is_some()) {
        processes::enumerate()
            .map(|list| list.into_iter().map(|e| e.name.to_lowercase()).collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    rules
        .iter()
        .map(|r| RuleSummary {
            app: r.app.clone(),
            topic: r.topic.clone(),
            installed: r.process.is_none() || rule_installed(r, &system_resolver),
            running: r
                .process
                .as_ref()
                .is_some_and(|p| running.iter().any(|n| n == p)),
            id: r.id.clone(),
            name: r.name.clone(),
            category: r.category.clone(),
            description: r.description.clone(),
            default_on: r.default_on,
            risk: r.risk,
            folders: r.targets.iter().map(|t| t.path.clone()).collect(),
        })
        .collect()
}

/// Picks rules by id. Unknown or repeated ids are refused, so the frontend can
/// only ever select rules that exist in the built-in catalog.
pub fn select_rules<'a>(catalog: &'a [Rule], ids: &[String]) -> Result<Vec<&'a Rule>, AppError> {
    if ids.is_empty() {
        return Err(AppError::InvalidInput("choose at least one rule".into()));
    }
    if ids.len() > MAX_RULE_IDS {
        return Err(AppError::InvalidInput("too many rules selected".into()));
    }
    let mut chosen: Vec<&Rule> = Vec::with_capacity(ids.len());
    for id in ids {
        let rule = catalog
            .iter()
            .find(|r| &r.id == id)
            .ok_or_else(|| AppError::InvalidInput(format!("unknown rule: {id:.64}")))?;
        if chosen.iter().any(|r| r.id == rule.id) {
            return Err(AppError::InvalidInput(format!(
                "rule listed twice: {id:.64}"
            )));
        }
        chosen.push(rule);
    }
    Ok(chosen)
}

/// Lists the built-in cleaning rules. Reads nothing from the disk.
#[tauri::command]
pub fn list_rules() -> Result<Vec<RuleSummary>, AppError> {
    Ok(summaries(&load_catalog()?))
}

/// Dry run: reports what the chosen rules would remove. Changes nothing.
/// Only rule ids come from the frontend, never paths.
#[tauri::command]
pub async fn scan_rules(
    rule_ids: Vec<String>,
    app: AppHandle,
    state: State<'_, ScanState>,
) -> Result<ScanReport, AppError> {
    let catalog = load_catalog()?;
    select_rules(&catalog, &rule_ids)?;
    if state.running.swap(true, Ordering::SeqCst) {
        return Err(AppError::InvalidInput(
            "a scan or clean is already running".into(),
        ));
    }
    let guard = RunningGuard(state.running.clone());
    state.cancel.store(false, Ordering::SeqCst);
    // A new scan replaces the old preview.
    *lock(&state.last) = None;
    let cancel = state.cancel.clone();

    let (mut report, findings) = tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let chosen = select_rules(&catalog, &rule_ids)?;
        let policy = Policy::system();
        let ctx = ScanContext {
            policy: &policy,
            resolve: &system_resolver,
            cancel: &cancel,
            max_entries: MAX_ENTRIES_PER_RULE,
            now: SystemTime::now(),
        };
        let on_rule = |index: usize, total: usize, rule: &Rule| {
            emit(&app, "scan", index as u64, total as u64, &rule.name);
        };
        Ok::<_, AppError>(scan_rules_collect(&chosen, &ctx, &on_rule))
    })
    .await
    .map_err(|e| AppError::Internal(format!("scan failed: {e}")))??;

    report.scan_id = state.next_id.fetch_add(1, Ordering::SeqCst) + 1;
    // A cancelled scan is incomplete, so it cannot be cleaned.
    if !report.cancelled {
        *lock(&state.last) = Some(StoredScan {
            id: report.scan_id,
            at: Instant::now(),
            findings,
        });
    }
    Ok(report)
}

/// Asks a running scan or clean to stop. Safe to call when nothing is running.
#[tauri::command]
pub fn cancel_scan(state: State<'_, ScanState>) -> Result<(), AppError> {
    state.cancel.store(true, Ordering::SeqCst);
    Ok(())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // A panic elsewhere must not lock the app out of its own state.
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn emit(app: &AppHandle, task: &'static str, done: u64, total: u64, label: &str) {
    let _ = app.emit(
        PROGRESS_EVENT,
        Progress {
            task,
            done,
            total,
            label: label.to_string(),
        },
    );
}

/// Removes what the last scan found for the chosen rules, after the user
/// confirmed in the window. `scan_id` must match the scan that was previewed.
/// The stored findings are used up, so another clean needs a new scan.
#[tauri::command]
pub async fn clean_rules(
    scan_id: u64,
    rule_ids: Vec<String>,
    mode: CleanMode,
    app: AppHandle,
    state: State<'_, ScanState>,
) -> Result<CleanReport, AppError> {
    let catalog = load_catalog()?;
    select_rules(&catalog, &rule_ids)?;
    if state.running.swap(true, Ordering::SeqCst) {
        return Err(AppError::InvalidInput(
            "a scan or clean is already running".into(),
        ));
    }
    let guard = RunningGuard(state.running.clone());
    state.cancel.store(false, Ordering::SeqCst);

    let stored = {
        let mut last = lock(&state.last);
        match last.as_ref() {
            Some(s) if s.id == scan_id && s.at.elapsed() <= SCAN_MAX_AGE => last.take(),
            Some(s) if s.id == scan_id => {
                *last = None;
                None
            }
            _ => None,
        }
    }
    .ok_or_else(|| {
        AppError::InvalidInput("The preview is out of date. Analyze again before cleaning.".into())
    })?;

    let cancel = state.cancel.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let mut selected: Vec<(String, &RuleFindings)> = Vec::new();
        for id in &rule_ids {
            let findings = stored
                .findings
                .iter()
                .find(|f| &f.rule_id == id)
                .ok_or_else(|| AppError::InvalidInput(format!("rule was not scanned: {id:.64}")))?;
            let name = catalog
                .iter()
                .find(|r| &r.id == id)
                .map(|r| r.name.clone())
                .unwrap_or_else(|| id.clone());
            selected.push((name, findings));
        }

        let policy = Policy::system();
        let remover: &dyn Remover = match mode {
            CleanMode::Recycle => &RecycleRemover,
            CleanMode::Permanent => &PermanentRemover,
        };
        let progress = |done: u64, total: u64, label: &str| emit(&app, "clean", done, total, label);
        let ctx = CleanContext {
            policy: &policy,
            remover,
            cancel: &cancel,
            mode,
            progress: &progress,
        };

        let dir = history::default_dir();
        let started = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut log_file = dir
            .as_ref()
            .and_then(|d| history::open_log(d, started).ok());
        let mut report = cleaner::clean(
            &selected,
            &ctx,
            log_file.as_mut().map(|(f, _)| f as &mut dyn std::io::Write),
        );
        report.log_file = log_file.map(|(_, p)| p.display().to_string());
        if let Some(dir) = &dir {
            if let Err(e) = history::append(dir, &history::entry_from(&report)) {
                log::warn!("could not write the clean history: {e}");
            }
        }
        Ok(report)
    })
    .await
    .map_err(|e| AppError::Internal(format!("clean failed: {e}")))?
}

/// The most recent cleans, newest first.
#[tauri::command]
pub fn get_clean_history(limit: Option<usize>) -> Result<Vec<HistoryEntry>, AppError> {
    let limit = limit.unwrap_or(10).clamp(1, 50);
    Ok(history::default_dir()
        .map(|d| history::load(&d, limit))
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_accepts_known_ids_only() {
        let rules = catalog::load().unwrap();
        let ok = select_rules(&rules, &["windows.user-temp".to_string()]).unwrap();
        assert_eq!(ok.len(), 1);
        for bad in [
            vec![],
            vec!["nope".to_string()],
            vec!["C:\\Windows".to_string()],
            vec![
                "windows.user-temp".to_string(),
                "windows.user-temp".to_string(),
            ],
        ] {
            assert!(select_rules(&rules, &bad).is_err(), "{bad:?}");
        }
        let many: Vec<String> = (0..300).map(|i| format!("x{i}")).collect();
        assert!(select_rules(&rules, &many).is_err());
    }

    #[test]
    fn summaries_list_every_rule() {
        let rules = catalog::load().unwrap();
        assert_eq!(summaries(&rules).len(), rules.len());
    }
}
