//! Windows' own folder picker. The chosen path stays in Rust; the page only
//! ever sees a display name and a token for it.

use std::path::PathBuf;

use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};

/// Shows the folder picker. `None` if the user cancels. Blocks until closed,
/// so call it from a worker thread.
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    // SAFETY: COM is initialised and released on this thread; the dialog and
    // the returned string are used and freed here.
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let options = dialog.GetOptions().ok()?;
            dialog
                .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                .ok()?;
            dialog.SetTitle(&windows::core::HSTRING::from(title)).ok()?;
            dialog.Show(None).ok()?;
            let item = dialog.GetResult().ok()?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = name.to_string().ok();
            CoTaskMemFree(Some(name.0 as *const _));
            path.filter(|p| !p.is_empty()).map(PathBuf::from)
        })();
        if init.is_ok() {
            CoUninitialize();
        }
        result
    }
}
