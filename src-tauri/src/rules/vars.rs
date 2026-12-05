//! Folder variables. A rule path is `%NAME%` optionally followed by `\sub\path`.
//! An unknown or unresolvable variable makes the target skipped. It is never
//! guessed or replaced by another folder.

use std::path::PathBuf;

use crate::sys::known_folders::{known_folder, KnownFolder};

/// Variables rules may use.
pub const KNOWN_VARS: &[&str] = &[
    "TEMP",
    "WINDIR",
    "LOCALAPPDATA",
    "APPDATA",
    "PROGRAMDATA",
    "USERPROFILE",
    "RECENT",
];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VarError {
    #[error("malformed path template: {0}")]
    Malformed(String),
    #[error("unknown variable %{0}%")]
    Unknown(String),
    #[error("variable %{0}% could not be resolved on this PC")]
    Unresolved(String),
}

/// Splits `%NAME%\rest` into `("NAME", "rest")`. Variables are only allowed at
/// the start of a path, and only once.
pub fn split_template(template: &str) -> Result<(&str, &str), VarError> {
    let bad = || VarError::Malformed(template.to_string());
    let body = template.strip_prefix('%').ok_or_else(bad)?;
    let end = body.find('%').ok_or_else(bad)?;
    let (name, rest) = (&body[..end], &body[end + 1..]);
    let rest = match rest {
        "" => "",
        r if r.starts_with('\\') => &r[1..],
        _ => return Err(bad()),
    };
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        || rest.contains('%')
        || rest.contains('/')
    {
        return Err(bad());
    }
    Ok((name, rest))
}

/// Expands a template with the given resolver.
pub fn expand(
    template: &str,
    resolve: &dyn Fn(&str) -> Option<PathBuf>,
) -> Result<PathBuf, VarError> {
    let (name, rest) = split_template(template)?;
    if !KNOWN_VARS.contains(&name) {
        return Err(VarError::Unknown(name.to_string()));
    }
    let base = resolve(name).ok_or_else(|| VarError::Unresolved(name.to_string()))?;
    Ok(if rest.is_empty() {
        base
    } else {
        base.join(rest)
    })
}

/// Resolves variables on this PC.
pub fn system_resolver(name: &str) -> Option<PathBuf> {
    match name {
        "TEMP" => Some(std::env::temp_dir()),
        "WINDIR" => known_folder(KnownFolder::Windows),
        "LOCALAPPDATA" => known_folder(KnownFolder::LocalAppData),
        "APPDATA" => known_folder(KnownFolder::RoamingAppData),
        "PROGRAMDATA" => known_folder(KnownFolder::ProgramData),
        "USERPROFILE" => known_folder(KnownFolder::Profile),
        "RECENT" => known_folder(KnownFolder::Recent),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(name: &str) -> Option<PathBuf> {
        match name {
            "TEMP" => Some(PathBuf::from(r"C:\Users\Bob\AppData\Local\Temp")),
            "WINDIR" => Some(PathBuf::from(r"C:\Windows")),
            _ => None,
        }
    }

    #[test]
    fn expands_with_and_without_a_sub_path() {
        assert_eq!(
            expand("%WINDIR%\\Temp", &fake).unwrap(),
            PathBuf::from(r"C:\Windows\Temp")
        );
        assert_eq!(
            expand("%TEMP%", &fake).unwrap(),
            PathBuf::from(r"C:\Users\Bob\AppData\Local\Temp")
        );
    }

    #[test]
    fn unknown_and_unresolved_variables_are_errors_not_guesses() {
        assert_eq!(
            expand("%NOPE%\\x", &fake),
            Err(VarError::Unknown("NOPE".into()))
        );
        // Known name, but this resolver cannot supply it.
        assert_eq!(
            expand("%APPDATA%\\x", &fake),
            Err(VarError::Unresolved("APPDATA".into()))
        );
    }

    #[test]
    fn malformed_templates_are_rejected() {
        for bad in [
            "",
            "C:\\Windows",
            "%TEMP",
            "TEMP%",
            "%temp%\\x",
            "%TEMP%x",
            "%TEMP%\\%WINDIR%",
            "%TEMP%/x",
            "%%\\x",
        ] {
            assert!(
                matches!(split_template(bad), Err(VarError::Malformed(_))),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn system_resolver_covers_every_known_variable() {
        for name in KNOWN_VARS {
            let path = system_resolver(name).unwrap_or_else(|| panic!("{name} did not resolve"));
            assert!(path.is_absolute(), "{name}: {path:?}");
        }
        assert_eq!(system_resolver("NOPE"), None);
    }
}
