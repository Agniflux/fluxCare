use crate::models::system::{DiskInfo, DiskKind};
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};

// Values of GetDriveTypeW (winbase.h).
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOTE: u32 = 4;
const DRIVE_CDROM: u32 = 5;
const DRIVE_RAMDISK: u32 = 6;

pub fn kind_from_code(code: u32) -> Option<DiskKind> {
    match code {
        DRIVE_FIXED => Some(DiskKind::Fixed),
        DRIVE_REMOVABLE => Some(DiskKind::Removable),
        DRIVE_REMOTE => Some(DiskKind::Network),
        DRIVE_CDROM => Some(DiskKind::Optical),
        DRIVE_RAMDISK => Some(DiskKind::RamDisk),
        _ => None,
    }
}

/// Drive letters (`'A'..='Z'`) present in a `GetLogicalDrives` bitmask.
pub fn letters_from_mask(mask: u32) -> Vec<char> {
    (0..26u8)
        .filter(|bit| mask & (1u32 << bit) != 0)
        .map(|bit| (b'A' + bit) as char)
        .collect()
}

fn wide_to_string(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

fn disk_for(letter: char) -> Option<DiskInfo> {
    let root = format!("{letter}:\\");
    let root_w = HSTRING::from(root.as_str());
    // SAFETY: `root_w` is a valid, NUL-terminated wide string.
    let code = unsafe { GetDriveTypeW(&root_w) };
    let kind = kind_from_code(code)?;
    // Mapped network drives can block for a long time when the server is gone,
    // and they are not part of this PC's health, so they are not listed.
    if kind == DiskKind::Network {
        return None;
    }

    // Optical and empty removable drives fail here. Skip them instead of
    // showing a drive with no size.
    let (mut free_to_caller, mut total, mut total_free) = (0u64, 0u64, 0u64);
    // SAFETY: all three pointers are valid for the call.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            &root_w,
            Some(&mut free_to_caller),
            Some(&mut total),
            Some(&mut total_free),
        )
    };
    if ok.is_err() || total == 0 {
        return None;
    }

    let mut label = [0u16; 261];
    let mut fs = [0u16; 32];
    // SAFETY: buffers are valid and their lengths are passed implicitly as slices.
    let have_info = unsafe {
        GetVolumeInformationW(&root_w, Some(&mut label), None, None, None, Some(&mut fs))
    }
    .is_ok();
    let label = have_info
        .then(|| wide_to_string(&label))
        .filter(|s| !s.is_empty());
    let file_system = have_info
        .then(|| wide_to_string(&fs))
        .filter(|s| !s.is_empty());

    Some(DiskInfo {
        mount: root,
        label,
        file_system,
        kind,
        total_bytes: total,
        free_bytes: total_free.min(total),
    })
}

/// Free bytes on one drive right now, or `None` if it cannot be read.
pub fn free_bytes(letter: char) -> Option<u64> {
    let root = HSTRING::from(format!("{letter}:\\"));
    let (mut caller, mut total, mut free) = (0u64, 0u64, 0u64);
    // SAFETY: all pointers are valid for the call.
    unsafe { GetDiskFreeSpaceExW(&root, Some(&mut caller), Some(&mut total), Some(&mut free)) }
        .ok()?;
    Some(free)
}

/// All mounted drives that report a size.
pub fn list_disks() -> Vec<DiskInfo> {
    // SAFETY: no arguments, no side effects.
    let mask = unsafe { GetLogicalDrives() };
    letters_from_mask(mask)
        .into_iter()
        .filter_map(disk_for)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_to_letters() {
        assert_eq!(letters_from_mask(0b101), vec!['A', 'C']);
        assert_eq!(letters_from_mask(0), Vec::<char>::new());
        assert_eq!(letters_from_mask(1 << 25), vec!['Z']);
    }

    #[test]
    fn drive_type_codes() {
        assert_eq!(kind_from_code(3), Some(DiskKind::Fixed));
        assert_eq!(kind_from_code(5), Some(DiskKind::Optical));
        assert_eq!(kind_from_code(0), None);
        assert_eq!(kind_from_code(1), None);
    }

    #[test]
    fn wide_buffer_stops_at_nul() {
        let buf: Vec<u16> = "NTFS\0junk".encode_utf16().collect();
        assert_eq!(wide_to_string(&buf), "NTFS");
    }

    #[test]
    fn lists_at_least_one_fixed_disk_with_sane_numbers() {
        let disks = list_disks();
        assert!(disks.iter().any(|d| d.kind == DiskKind::Fixed));
        for d in &disks {
            assert!(d.free_bytes <= d.total_bytes);
            assert!(d.mount.ends_with(":\\"));
        }
    }
}
