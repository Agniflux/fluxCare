//! File-name wildcards: `*` matches any run of characters, `?` matches one.
//! Matching is case-insensitive, like Windows file names. Patterns apply to a
//! single file or folder name, never to a path.

pub fn wildcard_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let (mut pi, mut ni) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ni;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// True if the name matches any `include` pattern and no `exclude` pattern.
pub fn matches_any(include: &[String], exclude: &[String], name: &str) -> bool {
    include.iter().any(|p| wildcard_match(p, name))
        && !exclude.iter().any(|p| wildcard_match(p, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_and_question() {
        assert!(wildcard_match("*", "anything.txt"));
        assert!(wildcard_match("*.tmp", "a.TMP"));
        assert!(wildcard_match("thumbcache_*.db", "thumbcache_256.db"));
        assert!(wildcard_match("a?c", "abc"));
        assert!(!wildcard_match("a?c", "ac"));
        assert!(!wildcard_match("*.tmp", "a.tmp.bak"));
        assert!(wildcard_match("a*b*c", "aXXbYYc"));
        assert!(!wildcard_match("a*b*c", "aXXbYY"));
    }

    #[test]
    fn empty_cases() {
        assert!(wildcard_match("", ""));
        assert!(wildcard_match("*", ""));
        assert!(!wildcard_match("", "a"));
        assert!(!wildcard_match("?", ""));
    }

    #[test]
    fn include_and_exclude() {
        let inc = vec!["*.log".to_string()];
        let exc = vec!["keep*".to_string()];
        assert!(matches_any(&inc, &exc, "app.log"));
        assert!(!matches_any(&inc, &exc, "keep.log"));
        assert!(!matches_any(&inc, &exc, "app.txt"));
        assert!(!matches_any(&[], &[], "app.log"));
    }
}
