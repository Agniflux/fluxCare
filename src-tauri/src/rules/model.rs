//! The fluxCare rule format. A rule names a group of files that are safe to
//! clean and where to find them. Rules never contain code, only data.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::rules::vars::{split_template, KNOWN_VARS};

pub const CATEGORIES: &[&str] = &["Windows", "System", "Applications", "Browsers"];

/// Which kind of browser profile folders a `{profile}` segment stands for.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Profiles {
    /// `Default` and `Profile N` folders.
    Chromium,
    /// Every folder (Firefox profile names are random).
    Firefox,
}

pub const PROFILE_SEGMENT: &str = "{profile}";

/// Whether a folder name is a profile of the given kind.
pub fn is_profile_name(kind: Profiles, name: &str) -> bool {
    match kind {
        Profiles::Firefox => true,
        Profiles::Chromium => {
            name == "Default"
                || name
                    .strip_prefix("Profile ")
                    .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Files whose name matches.
    Files,
    /// Whole folders whose name matches (not descended into).
    Folders,
    /// Folders that contain nothing (recursively) and whose name matches.
    EmptyFolders,
}

fn yes() -> bool {
    true
}

fn match_all() -> Vec<String> {
    vec!["*".to_string()]
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// `%VARIABLE%` optionally followed by `\sub\folder`.
    pub path: String,
    #[serde(default = "match_all")]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default = "yes")]
    pub recurse: bool,
    pub kind: Kind,
    #[serde(default)]
    pub older_than_days: Option<u32>,
    /// Set when the path has a `{profile}` segment.
    #[serde(default)]
    pub profiles: Option<Profiles>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    /// The program the rule belongs to, for example "Google Chrome".
    #[serde(default)]
    pub app: Option<String>,
    /// Executable name (lower case) that should be closed first.
    #[serde(default)]
    pub process: Option<String>,
    /// What kind of data this is (Browsers only), for example "Cookies".
    #[serde(default)]
    pub topic: Option<String>,
    #[serde(default, rename = "default")]
    pub default_on: bool,
    pub risk: Risk,
    #[serde(rename = "target")]
    pub targets: Vec<Target>,
}

/// A catalog file: `[[rule]]` tables.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleFile {
    #[serde(default, rename = "rule")]
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("rule {id}: {reason}")]
pub struct RuleError {
    pub id: String,
    pub reason: String,
}

fn err(rule: &Rule, reason: impl Into<String>) -> RuleError {
    RuleError {
        id: rule.id.clone(),
        reason: reason.into(),
    }
}

/// A pattern must be a bare file or folder name pattern. Anything that could
/// reach outside the target folder is refused.
fn pattern_ok(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 128
        && !p.contains(['/', '\\', ':'])
        && p != ".."
        && !p.chars().any(|c| c.is_control())
}

pub fn validate_rule(rule: &Rule) -> Result<(), RuleError> {
    let id_ok = !rule.id.is_empty()
        && rule.id.len() <= 64
        && rule
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-');
    if !id_ok {
        return Err(err(
            rule,
            "id must be lower-case letters, digits, '.' or '-'",
        ));
    }
    if rule.name.trim().is_empty() || rule.description.trim().is_empty() {
        return Err(err(rule, "name and description are required"));
    }
    if !CATEGORIES.contains(&rule.category.as_str()) {
        return Err(err(rule, format!("unknown category {:?}", rule.category)));
    }
    if rule.targets.is_empty() {
        return Err(err(rule, "at least one target is required"));
    }
    for target in &rule.targets {
        let (name, _) = split_template(&target.path).map_err(|e| err(rule, e.to_string()))?;
        if !KNOWN_VARS.contains(&name) {
            return Err(err(rule, format!("unknown variable %{name}%")));
        }
        if target.path.contains("..") {
            return Err(err(rule, "path must not contain '..'"));
        }
        let segments = target
            .path
            .split('\\')
            .filter(|s| s.contains('{') || s.contains('}'))
            .collect::<Vec<_>>();
        match (target.profiles, segments.as_slice()) {
            (None, []) => {}
            (Some(_), [one]) if *one == PROFILE_SEGMENT => {}
            _ => {
                return Err(err(
                    rule,
                    "{profile} must appear once as a whole folder name, with profiles set",
                ))
            }
        }
        if rule.category == "Browsers" && (rule.app.is_none() || rule.topic.is_none()) {
            return Err(err(rule, "browser rules need app and topic"));
        }
        if target.include.is_empty() {
            return Err(err(rule, "include must not be empty"));
        }
        for p in target.include.iter().chain(&target.exclude) {
            if !pattern_ok(p) {
                return Err(err(rule, format!("pattern {p:?} must be a bare name")));
            }
        }
    }
    Ok(())
}

pub fn validate_all(rules: &[Rule]) -> Result<(), RuleError> {
    let mut seen = HashSet::new();
    for rule in rules {
        validate_rule(rule)?;
        if !seen.insert(rule.id.as_str()) {
            return Err(err(rule, "duplicate id"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Vec<Rule> {
        toml::from_str::<RuleFile>(text).unwrap().rules
    }

    const GOOD: &str = r#"
[[rule]]
id = "windows.example"
name = "Example"
category = "Windows"
description = "Example rule."
default = true
risk = "low"

[[rule.target]]
path = "%TEMP%"
kind = "files"
older_than_days = 2
exclude = ["keep*"]
"#;

    #[test]
    fn parses_with_defaults() {
        let rules = parse(GOOD);
        assert_eq!(rules.len(), 1);
        let t = &rules[0].targets[0];
        assert_eq!(t.include, vec!["*"]);
        assert!(t.recurse);
        assert_eq!(t.kind, Kind::Files);
        assert_eq!(t.older_than_days, Some(2));
        assert!(rules[0].default_on);
        validate_all(&rules).unwrap();
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let bad = GOOD.replace("risk = \"low\"", "risk = \"low\"\nexecute = \"calc\"");
        assert!(toml::from_str::<RuleFile>(&bad).is_err());
    }

    fn with(path: &str, include: &str) -> Vec<Rule> {
        let mut rules = parse(GOOD);
        rules[0].targets[0].path = path.to_string();
        rules[0].targets[0].include = vec![include.to_string()];
        rules
    }

    #[test]
    fn rejects_bad_paths_and_patterns() {
        assert!(validate_all(&with("C:\\Windows\\Temp", "*")).is_err());
        assert!(validate_all(&with("%NOPE%\\x", "*")).is_err());
        assert!(validate_all(&with("%TEMP%\\..\\x", "*")).is_err());
        assert!(validate_all(&with("%TEMP%", "..\\*")).is_err());
        assert!(validate_all(&with("%TEMP%", "a/b")).is_err());
        assert!(validate_all(&with("%TEMP%", "")).is_err());
        assert!(validate_all(&with("%TEMP%", "*.tmp")).is_ok());
    }

    #[test]
    fn profile_placeholder_rules() {
        // placeholder without `profiles`, or `profiles` without placeholder
        assert!(validate_all(&with("%TEMP%\\{profile}\\x", "*")).is_err());
        let mut rules = parse(GOOD);
        rules[0].targets[0].profiles = Some(Profiles::Chromium);
        assert!(validate_all(&rules).is_err());
        // partial segment and twice are refused
        for path in ["%TEMP%\\a{profile}", "%TEMP%\\{profile}\\{profile}"] {
            let mut rules = with(path, "*");
            rules[0].targets[0].profiles = Some(Profiles::Chromium);
            assert!(validate_all(&rules).is_err(), "{path}");
        }
        let mut rules = with("%TEMP%\\{profile}\\Cache", "*");
        rules[0].targets[0].profiles = Some(Profiles::Chromium);
        assert!(validate_all(&rules).is_ok());
    }

    #[test]
    fn profile_names() {
        assert!(is_profile_name(Profiles::Chromium, "Default"));
        assert!(is_profile_name(Profiles::Chromium, "Profile 12"));
        assert!(!is_profile_name(Profiles::Chromium, "Profile X"));
        assert!(!is_profile_name(Profiles::Chromium, "System Profile"));
        assert!(is_profile_name(Profiles::Firefox, "abc.default-release"));
    }

    #[test]
    fn rejects_duplicates_and_bad_metadata() {
        let mut rules = parse(GOOD);
        rules.push(rules[0].clone());
        assert!(validate_all(&rules).is_err());

        let mut rules = parse(GOOD);
        rules[0].category = "Other".into();
        assert!(validate_all(&rules).is_err());

        let mut rules = parse(GOOD);
        rules[0].id = "Bad Id".into();
        assert!(validate_all(&rules).is_err());

        let mut rules = parse(GOOD);
        rules[0].targets.clear();
        assert!(validate_all(&rules).is_err());
    }
}
