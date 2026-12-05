//! The built-in rule catalog. The `.toml` files in the repository's `rules/`
//! folder are embedded at compile time, so users cannot be tricked into
//! loading a rule file from somewhere else.

use crate::rules::model::{validate_all, Rule, RuleFile};

const FILES: &[(&str, &str)] = &[
    ("windows.toml", include_str!("../../../rules/windows.toml")),
    ("system.toml", include_str!("../../../rules/system.toml")),
    (
        "applications.toml",
        include_str!("../../../rules/applications.toml"),
    ),
    (
        "browsers.toml",
        include_str!("../../../rules/browsers.toml"),
    ),
];

pub fn parse_files(files: &[(&str, &str)]) -> Result<Vec<Rule>, String> {
    let mut rules = Vec::new();
    for (name, text) in files {
        let file: RuleFile = toml::from_str(text).map_err(|e| format!("{name}: {e}"))?;
        rules.extend(file.rules);
    }
    validate_all(&rules).map_err(|e| e.to_string())?;
    Ok(rules)
}

/// Loads and validates the built-in rules.
pub fn load() -> Result<Vec<Rule>, String> {
    parse_files(FILES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_catalog_is_valid() {
        let rules = load().unwrap();
        assert!(rules.len() >= 8, "only {} rules", rules.len());
    }

    #[test]
    fn rules_have_distinct_ids_and_sensible_defaults() {
        let rules = load().unwrap();
        // Anything above low risk must not be on by default.
        for rule in &rules {
            if rule.default_on {
                assert_eq!(
                    rule.risk,
                    crate::rules::model::Risk::Low,
                    "{} is on by default but not low risk",
                    rule.id
                );
            }
        }
    }

    #[test]
    fn broken_files_are_reported() {
        assert!(parse_files(&[("x.toml", "[[rule]]\nid = 1")]).is_err());
    }
}
