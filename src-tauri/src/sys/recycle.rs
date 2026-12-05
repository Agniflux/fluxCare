//! Moves files and folders to the Recycle Bin with the Windows shell.

use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::UI::Shell::{
    SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMMKDIR, FOF_NOERRORUI, FOF_SILENT,
    FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW,
};

/// Builds the double-NUL-terminated list the shell expects.
pub fn wide_list(paths: &[&Path]) -> Vec<u16> {
    let mut buffer = Vec::new();
    for path in paths {
        buffer.extend(path.as_os_str().encode_wide_compat());
        buffer.push(0);
    }
    buffer.push(0);
    buffer
}

trait EncodeWide {
    fn encode_wide_compat(&self) -> Vec<u16>;
}

impl EncodeWide for std::ffi::OsStr {
    fn encode_wide_compat(&self) -> Vec<u16> {
        std::os::windows::ffi::OsStrExt::encode_wide(self).collect()
    }
}

/// Sends the paths to the Recycle Bin in one operation.
///
/// `FOF_ALLOWUNDO` is what makes this a move to the bin instead of a delete.
/// `FOF_WANTNUKEWARNING` makes Windows ask first if an item is too big for the
/// bin and would be destroyed instead, so nothing is permanently lost silently.
pub fn move_to_recycle_bin(paths: &[&Path]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    let from = wide_list(paths);
    let flags = FOF_ALLOWUNDO.0
        | FOF_NOERRORUI.0
        | FOF_SILENT.0
        | FOF_NOCONFIRMMKDIR.0
        | FOF_WANTNUKEWARNING.0;
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: flags as u16,
        ..Default::default()
    };
    // SAFETY: `op` and `from` outlive the call, and `from` is a valid
    // double-NUL-terminated list. SHFileOperationW only reads them.
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 {
        return Err(format!(
            "Windows could not move it to the Recycle Bin (code {code:#x})"
        ));
    }
    if op.fAnyOperationsAborted.as_bool() {
        return Err("the operation was cancelled by Windows".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_is_double_nul_terminated() {
        let a = Path::new(r"C:\a");
        let b = Path::new(r"C:\bb");
        let list = wide_list(&[a, b]);
        let text: String = String::from_utf16_lossy(&list);
        assert_eq!(text, "C:\\a\0C:\\bb\0\0");
    }

    #[test]
    fn empty_list_does_nothing() {
        assert!(move_to_recycle_bin(&[]).is_ok());
    }

    /// Touches the real Recycle Bin, so it only runs when asked:
    /// `cargo test recycle_real -- --ignored`
    #[test]
    #[ignore]
    fn recycle_real_file_leaves_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("fluxcare-recycle-test.txt");
        std::fs::write(&file, b"test").unwrap();
        move_to_recycle_bin(&[file.as_path()]).unwrap();
        assert!(!file.exists());
    }
}
