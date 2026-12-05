//! The protected-path policy. A rule target ("root") is accepted only if it is
//! not a drive root, not a protected path, not inside a protected subtree, and
//! does not contain a protected path. Items found under a root are checked
//! again (`check_item`) and must stay inside the root (`check_in_scope`).

use std::path::{Path, PathBuf};

use crate::safety::paths::{has_parent_dir, inside_normalized, is_root, normalize};
use crate::sys::known_folders::{known_folder, KnownFolder};

#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum SafetyError {
    #[error("path is not absolute: {0}")]
    NotAbsolute(String),
    #[error("path contains a parent-directory component: {0}")]
    Traversal(String),
    #[error("path is a drive or share root: {0}")]
    DriveRoot(String),
    #[error("path is protected: {0}")]
    Protected(String),
    #[error("path contains a protected location: {0}")]
    ContainsProtected(String),
    #[error("path is outside the rule's folder: {0}")]
    OutOfScope(String),
    #[error("path is a link (junction or symlink): {0}")]
    ReparsePoint(String),
    #[error("path no longer exists or cannot be read: {0}")]
    Unavailable(String),
}

/// How far a protected entry reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    /// The folder itself is protected, but folders below it may be targets
    /// (for example `%LOCALAPPDATA%` is protected, `%LOCALAPPDATA%\Temp` is not).
    Exact,
    /// The folder and everything below it is protected.
    Subtree,
}

#[derive(Debug, Clone)]
pub struct Policy {
    entries: Vec<(String, Protection)>,
}

impl Policy {
    pub fn new(list: impl IntoIterator<Item = (PathBuf, Protection)>) -> Self {
        let entries = list
            .into_iter()
            .map(|(path, kind)| (normalize(&path), kind))
            .collect();
        Self { entries }
    }

    /// The policy for this PC, built from Known Folders so redirected folders
    /// (OneDrive Documents, moved profiles) are protected where they really are.
    pub fn system() -> Self {
        let mut list: Vec<(PathBuf, Protection)> = Vec::new();
        let mut add = |path: Option<PathBuf>, kind: Protection| {
            if let Some(p) = path {
                list.push((p, kind));
            }
        };

        // Containers: the folder itself must not be a target, children may be.
        for folder in [
            KnownFolder::Profile,
            KnownFolder::LocalAppData,
            KnownFolder::RoamingAppData,
            KnownFolder::ProgramData,
            KnownFolder::Windows,
        ] {
            add(known_folder(folder), Protection::Exact);
        }

        // User data and system code: nothing inside may be touched by a rule.
        for folder in [
            KnownFolder::Documents,
            KnownFolder::Desktop,
            KnownFolder::Pictures,
            KnownFolder::Videos,
            KnownFolder::Music,
            KnownFolder::Downloads,
            KnownFolder::ProgramFiles,
            KnownFolder::ProgramFilesX86,
            KnownFolder::System,
            KnownFolder::SystemX86,
        ] {
            add(known_folder(folder), Protection::Subtree);
        }

        if let Some(windows) = known_folder(KnownFolder::Windows) {
            for sub in ["WinSxS", "Boot", "Fonts", "servicing"] {
                add(Some(windows.join(sub)), Protection::Subtree);
            }
            if let Some(drive) = windows.ancestors().last() {
                for sub in ["Users", "Recovery"] {
                    add(Some(drive.join(sub)), Protection::Exact);
                }
                for sub in ["System Volume Information", "$Recycle.Bin", "Boot", "EFI"] {
                    add(Some(drive.join(sub)), Protection::Subtree);
                }
            }
        }
        if let Some(profile) = known_folder(KnownFolder::Profile) {
            for sub in [".ssh", ".gnupg", ".aws", ".azure", ".kube"] {
                add(Some(profile.join(sub)), Protection::Subtree);
            }
        }
        for var in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            if let Some(path) = std::env::var_os(var).filter(|v| !v.is_empty()) {
                add(Some(PathBuf::from(path)), Protection::Subtree);
            }
        }
        Self::new(list)
    }

    /// Validates a rule target before anything is scanned under it.
    pub fn check_root(&self, path: &Path) -> Result<(), SafetyError> {
        let shown = path.display().to_string();
        if !path.is_absolute() {
            return Err(SafetyError::NotAbsolute(shown));
        }
        if has_parent_dir(path) {
            return Err(SafetyError::Traversal(shown));
        }
        let n = normalize(path);
        if is_root(&n) {
            return Err(SafetyError::DriveRoot(shown));
        }
        for (protected, kind) in &self.entries {
            if &n == protected || (*kind == Protection::Subtree && inside_normalized(&n, protected))
            {
                return Err(SafetyError::Protected(shown));
            }
            if inside_normalized(protected, &n) {
                return Err(SafetyError::ContainsProtected(shown));
            }
        }
        Ok(())
    }

    /// Validates a single item found under a root. Items may never be a
    /// protected path or inside a protected subtree.
    pub fn check_item(&self, path: &Path) -> Result<(), SafetyError> {
        let shown = path.display().to_string();
        if has_parent_dir(path) {
            return Err(SafetyError::Traversal(shown));
        }
        let n = normalize(path);
        for (protected, kind) in &self.entries {
            if &n == protected || (*kind == Protection::Subtree && inside_normalized(&n, protected))
            {
                return Err(SafetyError::Protected(shown));
            }
        }
        Ok(())
    }
}

/// The item must be strictly inside the rule's (canonical) root.
pub fn check_in_scope(root: &Path, item: &Path) -> Result<(), SafetyError> {
    if inside_normalized(&normalize(item), &normalize(root)) {
        Ok(())
    } else {
        Err(SafetyError::OutOfScope(item.display().to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_policy() -> Policy {
        Policy::new([
            (PathBuf::from(r"C:\Users\Bob"), Protection::Exact),
            (
                PathBuf::from(r"C:\Users\Bob\AppData\Local"),
                Protection::Exact,
            ),
            (PathBuf::from(r"C:\Windows"), Protection::Exact),
            (PathBuf::from(r"C:\Windows\System32"), Protection::Subtree),
            (
                PathBuf::from(r"C:\Users\Bob\Documents"),
                Protection::Subtree,
            ),
            (PathBuf::from(r"C:\Program Files"), Protection::Subtree),
        ])
    }

    #[test]
    fn allows_ordinary_cache_folders() {
        let p = test_policy();
        assert!(p.check_root(Path::new(r"C:\Windows\Temp")).is_ok());
        assert!(p
            .check_root(Path::new(r"C:\Users\Bob\AppData\Local\Temp"))
            .is_ok());
        assert!(p
            .check_root(Path::new(r"C:\Users\Bob\AppData\Local\D3DSCache"))
            .is_ok());
    }

    #[test]
    fn rejects_protected_paths_and_their_subtrees() {
        let p = test_policy();
        for bad in [
            r"C:\Windows",
            r"C:\Windows\System32",
            r"C:\Windows\System32\drivers",
            r"C:\Users\Bob\Documents",
            r"C:\Users\Bob\Documents\Work",
            r"C:\Program Files\App",
            r"c:\WINDOWS\system32", // case-insensitive
        ] {
            assert!(
                matches!(p.check_root(Path::new(bad)), Err(SafetyError::Protected(_))),
                "{bad}"
            );
        }
    }

    #[test]
    fn rejects_ancestors_of_protected_paths() {
        let p = test_policy();
        for bad in [r"C:\Users", r"C:\Users\Bob\AppData", r"C:\Program"] {
            let result = p.check_root(Path::new(bad));
            // C:\Program is not an ancestor (different component), so it is fine.
            if bad == r"C:\Program" {
                assert!(result.is_ok(), "{bad}");
            } else {
                assert!(
                    matches!(result, Err(SafetyError::ContainsProtected(_))),
                    "{bad}: {result:?}"
                );
            }
        }
    }

    #[test]
    fn rejects_roots_relative_and_traversal_paths() {
        let p = test_policy();
        assert!(matches!(
            p.check_root(Path::new(r"C:\")),
            Err(SafetyError::DriveRoot(_))
        ));
        assert!(matches!(
            p.check_root(Path::new(r"\\server\share")),
            Err(SafetyError::DriveRoot(_))
        ));
        assert!(matches!(
            p.check_root(Path::new(r"Temp\x")),
            Err(SafetyError::NotAbsolute(_))
        ));
        assert!(matches!(
            p.check_root(Path::new(r"C:\Windows\Temp\..\System32")),
            Err(SafetyError::Traversal(_))
        ));
    }

    #[test]
    fn items_inside_protected_subtrees_are_rejected() {
        let p = test_policy();
        assert!(p.check_item(Path::new(r"C:\Windows\Temp\a.tmp")).is_ok());
        assert!(p
            .check_item(Path::new(r"C:\Windows\System32\a.dll"))
            .is_err());
        assert!(p
            .check_item(Path::new(r"C:\Users\Bob\Documents\a.docx"))
            .is_err());
        assert!(p.check_item(Path::new(r"C:\Users\Bob")).is_err());
    }

    #[test]
    fn scope_check_is_strict() {
        let root = Path::new(r"C:\Users\Bob\AppData\Local\Temp");
        assert!(check_in_scope(root, &root.join("a.tmp")).is_ok());
        assert!(check_in_scope(root, &root.join("x").join("y")).is_ok());
        assert!(check_in_scope(root, root).is_err());
        assert!(check_in_scope(root, Path::new(r"C:\Users\Bob\AppData\Local\Temp2\a")).is_err());
        assert!(check_in_scope(root, Path::new(r"C:\Windows\a")).is_err());
    }

    #[test]
    fn system_policy_protects_real_user_folders_and_allows_temp() {
        let p = Policy::system();
        let docs = known_folder(KnownFolder::Documents).unwrap();
        let system32 = known_folder(KnownFolder::System).unwrap();
        let profile = known_folder(KnownFolder::Profile).unwrap();
        let windows = known_folder(KnownFolder::Windows).unwrap();
        assert!(p.check_root(&docs).is_err());
        assert!(p.check_root(&system32).is_err());
        assert!(p.check_root(&profile).is_err());
        assert!(p.check_root(&windows).is_err());
        assert!(p.check_root(&windows.join("Temp")).is_ok());
        assert!(p.check_root(&std::env::temp_dir()).is_ok());
    }
}
