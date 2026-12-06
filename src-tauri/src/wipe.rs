//! Free-space wipe: overwrites the unused space of a drive with zeros so that
//! deleted files cannot be recovered from it. It only ever writes inside one
//! folder it creates itself (`<drive>:\fluxCare-wipe`) and removes that folder
//! when it ends, is stopped, or fails.
//!
//! A reserve of free space is always left (so Windows and other programs never
//! run out of room), which means that last slice of free space is not wiped.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const FOLDER: &str = "fluxCare-wipe";
const FILE_SIZE: u64 = 256 * 1024 * 1024;
const BLOCK: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub written: u64,
    pub cancelled: bool,
}

/// How much free space is left alone: 2 GB, or 2% of the drive if that is more.
pub fn reserve_for(total_bytes: u64) -> u64 {
    (2u64 * 1024 * 1024 * 1024).max(total_bytes / 50)
}

pub fn folder_for(drive: char) -> PathBuf {
    PathBuf::from(format!("{}:\\{FOLDER}", drive.to_ascii_uppercase()))
}

/// Removes the wipe folder if a previous run left it behind.
pub fn clean_up(folder: &Path) {
    if folder.file_name().is_some_and(|n| n == FOLDER) && folder.is_dir() {
        let _ = fs::remove_dir_all(folder);
    }
}

struct Cleanup<'a>(&'a Path);

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        clean_up(self.0);
    }
}

/// Writes zeros into `folder` until `free()` reports no more than `reserve`
/// bytes free, the disk refuses more data, or `cancel` is set. `progress` gets
/// the bytes written so far. Each file is flushed to the disk before the next
/// one, so the zeros really reach it before the files are deleted.
pub fn wipe(
    folder: &Path,
    reserve: u64,
    free: &dyn Fn() -> Option<u64>,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<Outcome, String> {
    if !matches!(folder.file_name(), Some(n) if n == FOLDER) {
        return Err("The wipe folder name is not valid.".into());
    }
    clean_up(folder);
    fs::create_dir_all(folder).map_err(|e| format!("Could not create the wipe folder: {e}"))?;
    let _cleanup = Cleanup(folder);
    let zeros = vec![0u8; BLOCK];
    let mut written = 0u64;
    let mut index = 0u32;
    'files: loop {
        let Some(available) = free() else {
            return Err("Windows did not report the free space of this drive.".into());
        };
        if available <= reserve {
            break;
        }
        index += 1;
        let mut file = match File::create(folder.join(format!("wipe-{index:05}.tmp"))) {
            Ok(f) => f,
            Err(_) => break,
        };
        let mut in_file = 0u64;
        while in_file < FILE_SIZE {
            if cancel.load(Ordering::Relaxed) {
                let _ = file.sync_all();
                return Ok(Outcome {
                    written,
                    cancelled: true,
                });
            }
            let room = free().unwrap_or(0).saturating_sub(reserve);
            if room == 0 {
                let _ = file.sync_all();
                break 'files;
            }
            let n = (BLOCK as u64).min(room).min(FILE_SIZE - in_file) as usize;
            if file.write_all(&zeros[..n]).is_err() {
                break 'files;
            }
            in_file += n as u64;
            written += n as u64;
            progress(written);
        }
        file.sync_all()
            .map_err(|e| format!("Windows could not write the data to the disk: {e}"))?;
    }
    Ok(Outcome {
        written,
        cancelled: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn reserve_is_two_gb_or_two_percent() {
        assert_eq!(
            reserve_for(100 * 1024 * 1024 * 1024),
            2 * 1024 * 1024 * 1024
        );
        assert_eq!(
            reserve_for(1000 * 1024 * 1024 * 1024),
            20 * 1024 * 1024 * 1024
        );
    }

    #[test]
    fn it_writes_until_only_the_reserve_is_left_then_removes_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(FOLDER);
        // A pretend drive with 10 MB free that shrinks as data is written.
        let written_now = Cell::new(0u64);
        let free = || Some(10_000_000u64.saturating_sub(written_now.get()));
        let progress = |w: u64| written_now.set(w);
        let out = wipe(
            &folder,
            4_000_000,
            &free,
            &AtomicBool::new(false),
            &progress,
        )
        .unwrap();
        assert_eq!(out.written, 6_000_000);
        assert!(!out.cancelled);
        assert!(!folder.exists(), "the wipe folder must be removed");
    }

    #[test]
    fn cancelling_stops_and_still_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(FOLDER);
        let out = wipe(
            &folder,
            0,
            &|| Some(1 << 40),
            &AtomicBool::new(true),
            &|_| {},
        )
        .unwrap();
        assert!(out.cancelled);
        assert!(!folder.exists());
    }

    #[test]
    fn it_refuses_any_folder_that_is_not_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("Documents");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("keep.txt"), b"x").unwrap();
        assert!(wipe(&other, 0, &|| Some(1), &AtomicBool::new(false), &|_| {}).is_err());
        clean_up(&other);
        assert!(
            other.join("keep.txt").exists(),
            "clean_up must not touch other folders"
        );
    }

    #[test]
    fn a_missing_free_space_reading_is_an_error_not_a_guess() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(FOLDER);
        assert!(wipe(&folder, 0, &|| None, &AtomicBool::new(false), &|_| {}).is_err());
        assert!(!folder.exists());
    }
}
