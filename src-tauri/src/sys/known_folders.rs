//! Windows Known Folders (read-only). These follow redirections such as
//! OneDrive-backed Documents, which environment variables do not.

use std::ffi::c_void;
use std::path::PathBuf;

use windows::core::GUID;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData,
    FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_ProgramData,
    FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Recent, FOLDERID_RoamingAppData,
    FOLDERID_System, FOLDERID_SystemX86, FOLDERID_Videos, FOLDERID_Windows, SHGetKnownFolderPath,
    KF_FLAG_DEFAULT,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnownFolder {
    Desktop,
    Documents,
    Downloads,
    LocalAppData,
    Music,
    Pictures,
    ProgramData,
    ProgramFiles,
    ProgramFilesX86,
    Profile,
    Recent,
    RoamingAppData,
    System,
    SystemX86,
    Videos,
    Windows,
}

impl KnownFolder {
    fn guid(self) -> &'static GUID {
        match self {
            Self::Desktop => &FOLDERID_Desktop,
            Self::Documents => &FOLDERID_Documents,
            Self::Downloads => &FOLDERID_Downloads,
            Self::LocalAppData => &FOLDERID_LocalAppData,
            Self::Music => &FOLDERID_Music,
            Self::Pictures => &FOLDERID_Pictures,
            Self::ProgramData => &FOLDERID_ProgramData,
            Self::ProgramFiles => &FOLDERID_ProgramFiles,
            Self::ProgramFilesX86 => &FOLDERID_ProgramFilesX86,
            Self::Profile => &FOLDERID_Profile,
            Self::Recent => &FOLDERID_Recent,
            Self::RoamingAppData => &FOLDERID_RoamingAppData,
            Self::System => &FOLDERID_System,
            Self::SystemX86 => &FOLDERID_SystemX86,
            Self::Videos => &FOLDERID_Videos,
            Self::Windows => &FOLDERID_Windows,
        }
    }
}

/// Returns the folder's current path, or `None` if Windows does not know it.
pub fn known_folder(folder: KnownFolder) -> Option<PathBuf> {
    // SAFETY: the GUID reference is valid, no token is passed, and the returned
    // string is freed with CoTaskMemFree exactly once.
    unsafe {
        let raw = SHGetKnownFolderPath(folder.guid(), KF_FLAG_DEFAULT, None).ok()?;
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const c_void));
        text.filter(|s| !s.is_empty()).map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_folders_resolve_to_absolute_paths() {
        for folder in [
            KnownFolder::Windows,
            KnownFolder::Profile,
            KnownFolder::LocalAppData,
            KnownFolder::Documents,
            KnownFolder::ProgramFiles,
        ] {
            let path = known_folder(folder).unwrap_or_else(|| panic!("{folder:?} not found"));
            assert!(path.is_absolute(), "{folder:?}: {path:?}");
        }
    }

    #[test]
    fn windows_folder_contains_system32() {
        let windows = known_folder(KnownFolder::Windows).unwrap();
        let system = known_folder(KnownFolder::System).unwrap();
        assert!(system.starts_with(&windows));
    }
}
