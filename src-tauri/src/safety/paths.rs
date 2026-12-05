//! Path helpers. Windows compares paths case-insensitively, accepts `/` as a
//! separator and may add a `\\?\` prefix when canonicalizing, so every
//! comparison goes through `normalize`.

use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// Lower-cased, `\`-separated form without `\\?\` prefix or trailing
/// separator (a drive root keeps its `\`).
pub fn normalize(path: &Path) -> String {
    let mut text = path.to_string_lossy().replace('/', "\\");
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        text = format!(r"\\{rest}");
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        text = rest.to_string();
    }
    let trimmed = text.trim_end_matches('\\');
    let mut out = trimmed.to_string();
    // "c:" means "current directory on c:". Keep the root form "c:\".
    if out.len() == 2 && out.ends_with(':') {
        out.push('\\');
    }
    out.to_lowercase()
}

/// True if `child` is strictly inside `parent` (both already normalized).
pub fn inside_normalized(child: &str, parent: &str) -> bool {
    if child == parent {
        return false;
    }
    let prefix = if parent.ends_with('\\') {
        parent.to_string()
    } else {
        format!("{parent}\\")
    };
    child.starts_with(&prefix)
}

/// True if `child` is strictly inside `parent`.
pub fn is_inside(child: &Path, parent: &Path) -> bool {
    inside_normalized(&normalize(child), &normalize(parent))
}

pub fn is_same(a: &Path, b: &Path) -> bool {
    normalize(a) == normalize(b)
}

/// True if the path has a `..` component.
pub fn has_parent_dir(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

/// `a:\` or a network share root such as `\\server\share`.
pub fn is_root(normalized: &str) -> bool {
    let bytes = normalized.as_bytes();
    if bytes.len() == 3 && bytes[1] == b':' && bytes[2] == b'\\' {
        return true;
    }
    if let Some(rest) = normalized.strip_prefix(r"\\") {
        return rest.split('\\').filter(|p| !p.is_empty()).count() <= 2;
    }
    false
}

/// Junctions, symbolic links and other reparse points. They can point
/// anywhere, so scans never follow them.
pub fn is_reparse_point(metadata: &Metadata) -> bool {
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn normalize_handles_case_slashes_prefix_and_trailing() {
        assert_eq!(normalize(Path::new(r"C:\Users\Bob\")), r"c:\users\bob");
        assert_eq!(normalize(Path::new("C:/Users/Bob")), r"c:\users\bob");
        assert_eq!(
            normalize(Path::new(r"\\?\C:\Windows\Temp")),
            r"c:\windows\temp"
        );
        assert_eq!(
            normalize(Path::new(r"\\?\UNC\srv\share\x")),
            r"\\srv\share\x"
        );
        assert_eq!(normalize(Path::new(r"C:\")), r"c:\");
        assert_eq!(normalize(Path::new("C:")), r"c:\");
    }

    #[test]
    fn inside_is_strict_and_component_aware() {
        let parent = Path::new(r"C:\Temp");
        assert!(is_inside(Path::new(r"c:\temp\a\b"), parent));
        assert!(!is_inside(Path::new(r"C:\Temp"), parent));
        assert!(!is_inside(Path::new(r"C:\Temporary"), parent)); // prefix trap
        assert!(!is_inside(Path::new(r"C:\Other"), parent));
        assert!(is_inside(Path::new(r"C:\Temp"), Path::new(r"C:\")));
    }

    #[test]
    fn parent_dir_components_are_detected() {
        assert!(has_parent_dir(Path::new(r"C:\Temp\..\Windows")));
        assert!(!has_parent_dir(Path::new(r"C:\Temp\a..b")));
        assert!(!has_parent_dir(&PathBuf::from(r"C:\Temp\.hidden")));
    }

    #[test]
    fn roots_are_recognised() {
        assert!(is_root(r"c:\"));
        assert!(is_root(r"\\server\share"));
        assert!(!is_root(r"c:\users"));
        assert!(!is_root(r"\\server\share\folder"));
    }

    #[test]
    fn plain_directory_is_not_a_reparse_point() {
        let dir = tempfile::tempdir().unwrap();
        let meta = std::fs::symlink_metadata(dir.path()).unwrap();
        assert!(!is_reparse_point(&meta));
    }
}
