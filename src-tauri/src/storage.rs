//! Storage analysis: folder sizes, large files and duplicate files.
//!
//! Everything here only reads. Links (junctions, symlinks) are never followed,
//! unreadable folders are counted instead of failing the scan, and a cancel flag
//! is checked often. Removing files is a separate, guarded step in the command
//! layer; nothing in this module deletes anything.

use std::collections::HashMap;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::safety::paths::{inside_normalized, is_reparse_point, normalize};
use crate::sys::known_folders::{known_folder, KnownFolder};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FileEntry {
    pub path: String,
    pub size: u64,
    /// Last modified, seconds since 1970 (`None` if Windows does not say).
    pub modified: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SizeEntry {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub files: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct FolderReport {
    pub root: String,
    pub entries: Vec<SizeEntry>,
    pub total_bytes: u64,
    pub total_files: u64,
    /// Folders Windows would not let fluxCare read.
    pub unreadable: u64,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct LargeFilesReport {
    pub root: String,
    pub files: Vec<FileEntry>,
    pub scanned_files: u64,
    pub unreadable: u64,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub size: u64,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct DuplicateReport {
    pub root: String,
    pub groups: Vec<DuplicateGroup>,
    /// Space that would come back if all but one copy in every group went.
    pub wasted_bytes: u64,
    pub scanned_files: u64,
    pub unreadable: u64,
    pub cancelled: bool,
}

/// Called now and then with the number of files seen so far.
pub type Progress<'a> = &'a dyn Fn(u64);

fn modified(meta: &fs::Metadata) -> Option<u64> {
    meta.modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// Folders that hold Windows and installed programs. The duplicate finder
/// skips them and nothing inside them can be removed from the Storage page.
pub fn system_folders() -> Vec<String> {
    [
        KnownFolder::Windows,
        KnownFolder::ProgramFiles,
        KnownFolder::ProgramFilesX86,
        KnownFolder::ProgramData,
    ]
    .into_iter()
    .filter_map(known_folder)
    .map(|p| normalize(&p))
    .collect()
}

pub fn in_system_folder(path: &Path, system: &[String]) -> bool {
    let n = normalize(path);
    system.iter().any(|s| inside_normalized(&n, s))
        || n.contains(r"\$recycle.bin\")
        || n.contains(r"\system volume information")
}

/// Walks a folder tree, calling `on_file` for every regular file. Links are
/// skipped. Returns (unreadable folder count, cancelled).
fn walk(
    root: &Path,
    cancel: &AtomicBool,
    skip: &dyn Fn(&Path) -> bool,
    on_file: &mut dyn FnMut(&Path, &fs::Metadata),
) -> (u64, bool) {
    let mut unreadable = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return (unreadable, true);
        }
        let Ok(read) = fs::read_dir(&dir) else {
            unreadable += 1;
            continue;
        };
        for item in read.flatten() {
            let path = item.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_reparse_point(&meta) {
                continue;
            }
            if meta.is_dir() {
                if !skip(&path) {
                    stack.push(path);
                }
            } else if meta.is_file() {
                on_file(&path, &meta);
            }
        }
    }
    (unreadable, false)
}

/// Sizes of everything directly inside `root` (folders include their contents).
pub fn folder_sizes(root: &Path, cancel: &AtomicBool, progress: Progress) -> FolderReport {
    let mut report = FolderReport {
        root: root.display().to_string(),
        ..Default::default()
    };
    let Ok(read) = fs::read_dir(root) else {
        report.unreadable += 1;
        return report;
    };
    let mut seen = 0u64;
    for item in read.flatten() {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            break;
        }
        let path = item.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if is_reparse_point(&meta) {
            continue;
        }
        let name = item.file_name().to_string_lossy().into_owned();
        let mut entry = SizeEntry {
            name,
            path: path.display().to_string(),
            size: 0,
            files: 0,
            is_dir: meta.is_dir(),
        };
        if meta.is_file() {
            entry.size = meta.len();
            entry.files = 1;
            seen += 1;
        } else if meta.is_dir() {
            let (unreadable, cancelled) = walk(&path, cancel, &|_| false, &mut |_, m| {
                entry.size += m.len();
                entry.files += 1;
                seen += 1;
                if seen % 2000 == 0 {
                    progress(seen);
                }
            });
            report.unreadable += unreadable;
            if cancelled {
                report.cancelled = true;
                break;
            }
        } else {
            continue;
        }
        report.total_bytes += entry.size;
        report.total_files += entry.files;
        report.entries.push(entry);
    }
    report
        .entries
        .sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
    report
}

/// The `limit` largest files of at least `min_size` bytes under `root`.
pub fn large_files(
    root: &Path,
    min_size: u64,
    limit: usize,
    cancel: &AtomicBool,
    progress: Progress,
) -> LargeFilesReport {
    let mut report = LargeFilesReport {
        root: root.display().to_string(),
        ..Default::default()
    };
    let mut found: Vec<FileEntry> = Vec::new();
    let mut scanned = 0u64;
    let (unreadable, cancelled) = walk(root, cancel, &|_| false, &mut |path, meta| {
        scanned += 1;
        if scanned % 2000 == 0 {
            progress(scanned);
        }
        if meta.len() >= min_size {
            found.push(FileEntry {
                path: path.display().to_string(),
                size: meta.len(),
                modified: modified(meta),
            });
            // Keep memory bounded on drives with millions of big files.
            if found.len() > limit * 4 {
                found.sort_by_key(|f| std::cmp::Reverse(f.size));
                found.truncate(limit);
            }
        }
    });
    found.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    found.truncate(limit);
    report.files = found;
    report.scanned_files = scanned;
    report.unreadable = unreadable;
    report.cancelled = cancelled;
    report
}

const SAMPLE: usize = 64 * 1024;

/// Hash of the first and last 64 KB. Cheap way to split files of one size.
fn sample_hash(path: &Path, size: u64) -> Option<u64> {
    let mut file = File::open(path).ok()?;
    let mut hasher = DefaultHasher::new();
    let mut buffer = vec![0u8; SAMPLE];
    let n = read_up_to(&mut file, &mut buffer)?;
    hasher.write(&buffer[..n]);
    if size > (SAMPLE as u64) * 2 {
        use std::io::{Seek, SeekFrom};
        file.seek(SeekFrom::End(-(SAMPLE as i64))).ok()?;
        let n = read_up_to(&mut file, &mut buffer)?;
        hasher.write(&buffer[..n]);
    }
    Some(hasher.finish())
}

fn read_up_to(file: &mut File, buffer: &mut [u8]) -> Option<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match file.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_) => return None,
        }
    }
    Some(filled)
}

fn full_hash(path: &Path, cancel: &AtomicBool) -> Option<u64> {
    let mut file = File::open(path).ok()?;
    let mut hasher = DefaultHasher::new();
    let mut buffer = vec![0u8; 256 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = file.read(&mut buffer).ok()?;
        if n == 0 {
            return Some(hasher.finish());
        }
        hasher.write(&buffer[..n]);
    }
}

/// Byte-for-byte comparison, so a hash collision can never mark two different
/// files as copies of each other.
pub fn same_content(a: &Path, b: &Path) -> bool {
    let (Ok(mut fa), Ok(mut fb)) = (File::open(a), File::open(b)) else {
        return false;
    };
    let (mut ba, mut bb) = (vec![0u8; 128 * 1024], vec![0u8; 128 * 1024]);
    loop {
        let (Some(na), Some(nb)) = (read_up_to(&mut fa, &mut ba), read_up_to(&mut fb, &mut bb))
        else {
            return false;
        };
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na == 0 {
            return true;
        }
    }
}

/// Groups of identical files under `root` that are at least `min_size` bytes.
/// Windows and program folders are skipped. Empty files are never grouped.
pub fn find_duplicates(
    root: &Path,
    min_size: u64,
    cancel: &AtomicBool,
    progress: Progress,
) -> DuplicateReport {
    let mut report = DuplicateReport {
        root: root.display().to_string(),
        ..Default::default()
    };
    let system = system_folders();
    let min_size = min_size.max(1);
    let mut by_size: HashMap<u64, Vec<(PathBuf, Option<u64>)>> = HashMap::new();
    let mut scanned = 0u64;
    let (unreadable, cancelled) = walk(
        root,
        cancel,
        &|dir| in_system_folder(dir, &system),
        &mut |path, meta| {
            scanned += 1;
            if scanned % 2000 == 0 {
                progress(scanned);
            }
            if meta.len() >= min_size {
                by_size
                    .entry(meta.len())
                    .or_default()
                    .push((path.to_path_buf(), modified(meta)));
            }
        },
    );
    report.scanned_files = scanned;
    report.unreadable = unreadable;
    if cancelled {
        report.cancelled = true;
        return report;
    }

    let mut groups: Vec<DuplicateGroup> = Vec::new();
    'sizes: for (size, files) in by_size.into_iter().filter(|(_, f)| f.len() > 1) {
        // Split by a quick sample, then by the whole file, then confirm.
        let mut by_sample: HashMap<u64, Vec<(PathBuf, Option<u64>)>> = HashMap::new();
        for (path, time) in files {
            if cancel.load(Ordering::Relaxed) {
                report.cancelled = true;
                break 'sizes;
            }
            if let Some(h) = sample_hash(&path, size) {
                by_sample.entry(h).or_default().push((path, time));
            }
        }
        for same_sample in by_sample.into_values().filter(|f| f.len() > 1) {
            let mut by_full: HashMap<u64, Vec<(PathBuf, Option<u64>)>> = HashMap::new();
            for (path, time) in same_sample {
                match full_hash(&path, cancel) {
                    Some(h) => by_full.entry(h).or_default().push((path, time)),
                    None if cancel.load(Ordering::Relaxed) => {
                        report.cancelled = true;
                        break 'sizes;
                    }
                    None => {}
                }
            }
            for same_hash in by_full.into_values().filter(|f| f.len() > 1) {
                // Confirm against a representative of each real cluster.
                let mut clusters: Vec<Vec<(PathBuf, Option<u64>)>> = Vec::new();
                for item in same_hash {
                    match clusters.iter_mut().find(|c| same_content(&c[0].0, &item.0)) {
                        Some(cluster) => cluster.push(item),
                        None => clusters.push(vec![item]),
                    }
                }
                for cluster in clusters.into_iter().filter(|c| c.len() > 1) {
                    let mut files: Vec<FileEntry> = cluster
                        .into_iter()
                        .map(|(path, time)| FileEntry {
                            path: path.display().to_string(),
                            size,
                            modified: time,
                        })
                        .collect();
                    files.sort_by(|a, b| a.path.cmp(&b.path));
                    groups.push(DuplicateGroup { size, files });
                }
            }
        }
    }
    groups.sort_by(|a, b| {
        let wa = a.size * (a.files.len() as u64 - 1);
        let wb = b.size * (b.files.len() as u64 - 1);
        wb.cmp(&wa)
            .then_with(|| a.files[0].path.cmp(&b.files[0].path))
    });
    report.wasted_bytes = groups
        .iter()
        .map(|g| g.size * (g.files.len() as u64 - 1))
        .sum();
    report.groups = groups;
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let p = dir.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, bytes).unwrap();
        p
    }

    fn quiet(_: u64) {}

    #[test]
    fn folder_sizes_add_up_and_sort_largest_first() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "big/a.bin", &[0; 5000]);
        write(dir.path(), "big/sub/b.bin", &[0; 3000]);
        write(dir.path(), "small/c.bin", &[0; 100]);
        write(dir.path(), "loose.txt", &[0; 10]);
        let report = folder_sizes(dir.path(), &AtomicBool::new(false), &quiet);
        assert_eq!(report.total_bytes, 8110);
        assert_eq!(report.total_files, 4);
        assert_eq!(report.entries[0].name, "big");
        assert_eq!(report.entries[0].size, 8000);
        assert_eq!(report.entries[0].files, 2);
        assert!(!report.entries[2].is_dir || report.entries[2].name != "loose.txt");
        assert!(!report.cancelled);
    }

    #[test]
    fn large_files_respect_the_minimum_and_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a.bin", &[0; 900]);
        write(dir.path(), "x/b.bin", &[0; 500]);
        write(dir.path(), "x/c.bin", &[0; 100]);
        let report = large_files(dir.path(), 200, 1, &AtomicBool::new(false), &quiet);
        assert_eq!(report.files.len(), 1);
        assert_eq!(report.files[0].size, 900);
        assert_eq!(report.scanned_files, 3);
        let all = large_files(dir.path(), 200, 10, &AtomicBool::new(false), &quiet);
        assert_eq!(all.files.len(), 2);
    }

    #[test]
    fn duplicates_need_identical_content_not_just_size_or_name() {
        let dir = tempfile::tempdir().unwrap();
        let same = vec![7u8; 300_000];
        let mut other = same.clone();
        let last = other.len() - 1;
        other[last] = 8; // same size, same first 64 KB, differs only at the end of the file
        let mut middle = same.clone();
        middle[150_000] = 9; // differs only in the part no sample covers
        write(dir.path(), "one/copy.bin", &same);
        write(dir.path(), "two/renamed.bin", &same);
        write(dir.path(), "three/other.bin", &other);
        write(dir.path(), "four/middle.bin", &middle);
        write(dir.path(), "five/empty1", b"");
        write(dir.path(), "five/empty2", b"");
        let report = find_duplicates(dir.path(), 1, &AtomicBool::new(false), &quiet);
        assert_eq!(report.groups.len(), 1, "{:?}", report.groups);
        assert_eq!(report.groups[0].files.len(), 2);
        assert_eq!(report.wasted_bytes, 300_000);
        assert!(report.groups[0]
            .files
            .iter()
            .all(|f| !f.path.contains("other")));
    }

    #[test]
    fn small_files_below_the_minimum_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a", &[1; 50]);
        write(dir.path(), "b", &[1; 50]);
        assert!(
            find_duplicates(dir.path(), 100, &AtomicBool::new(false), &quiet)
                .groups
                .is_empty()
        );
        assert_eq!(
            find_duplicates(dir.path(), 10, &AtomicBool::new(false), &quiet)
                .groups
                .len(),
            1
        );
    }

    #[test]
    fn a_cancelled_scan_says_so_and_returns_no_groups() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a", &[1; 50]);
        write(dir.path(), "b", &[1; 50]);
        let cancel = AtomicBool::new(true);
        let report = find_duplicates(dir.path(), 1, &cancel, &quiet);
        assert!(report.cancelled);
        assert!(report.groups.is_empty());
    }

    #[test]
    fn system_and_recycle_folders_are_recognised() {
        let system = system_folders();
        assert!(in_system_folder(
            Path::new(r"C:\$Recycle.Bin\S-1\x"),
            &system
        ));
        let windows = known_folder(KnownFolder::Windows).unwrap();
        assert!(in_system_folder(&windows.join("System32"), &system));
        assert!(!in_system_folder(
            Path::new(r"C:\Users\me\file.txt"),
            &system
        ));
    }

    #[test]
    fn same_content_is_exact() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a", b"hello world");
        let b = write(dir.path(), "b", b"hello world");
        let c = write(dir.path(), "c", b"hello worle");
        assert!(same_content(&a, &b));
        assert!(!same_content(&a, &c));
    }
}
