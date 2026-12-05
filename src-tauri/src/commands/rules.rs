use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

use tauri::State;

use crate::error::AppError;
use crate::models::scan::{RuleSummary, ScanReport};
use crate::rules::catalog;
use crate::rules::model::Rule;
use crate::rules::scan::{scan_rules as run_scan, ScanContext, MAX_ENTRIES_PER_RULE};
use crate::rules::vars::system_resolver;
use crate::safety::policy::Policy;

const MAX_RULE_IDS: usize = 200;

/// Shared between the scan command and the cancel command.
#[derive(Default)]
pub struct ScanState {
    cancel: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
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

pub fn summaries(rules: &[Rule]) -> Vec<RuleSummary> {
    rules
        .iter()
        .map(|r| RuleSummary {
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
    state: State<'_, ScanState>,
) -> Result<ScanReport, AppError> {
    let catalog = load_catalog()?;
    select_rules(&catalog, &rule_ids)?;
    if state.running.swap(true, Ordering::SeqCst) {
        return Err(AppError::InvalidInput("a scan is already running".into()));
    }
    let guard = RunningGuard(state.running.clone());
    state.cancel.store(false, Ordering::SeqCst);
    let cancel = state.cancel.clone();

    tauri::async_runtime::spawn_blocking(move || {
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
        Ok(run_scan(&chosen, &ctx))
    })
    .await
    .map_err(|e| AppError::Internal(format!("scan failed: {e}")))?
}

/// Asks a running scan to stop. Safe to call when nothing is running.
#[tauri::command]
pub fn cancel_scan(state: State<'_, ScanState>) -> Result<(), AppError> {
    state.cancel.store(true, Ordering::SeqCst);
    Ok(())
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
