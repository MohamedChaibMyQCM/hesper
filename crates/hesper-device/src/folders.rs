//! Where Windows keeps things.

use std::path::{Path, PathBuf};
use windows::core::GUID;
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_System, FOLDERID_Windows,
    SHGetKnownFolderPath, KF_FLAG_DEFAULT,
};

/// The person's Downloads folder, also when it was moved to another disk.
pub fn downloads() -> Option<PathBuf> {
    known(&FOLDERID_Downloads)
}

// Asked from Windows and not read from variables such as %ProgramFiles%: any
// program of this person can change those, also for one that runs as administrator.

pub fn programs() -> Option<PathBuf> {
    known(&FOLDERID_ProgramFiles)
}

pub fn program_data() -> Option<PathBuf> {
    known(&FOLDERID_ProgramData)
}

pub fn windows() -> Option<PathBuf> {
    known(&FOLDERID_Windows)
}

pub fn system() -> Option<PathBuf> {
    known(&FOLDERID_System)
}

fn known(folder: &GUID) -> Option<PathBuf> {
    // SAFETY: Windows allocates the text; it is read once and then freed.
    unsafe {
        let text = SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None).ok()?;
        let path = text.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(text.0 as _));
        path
    }
}

/// Bytes that this person can still write on the disk of `folder`.
pub fn free_space(folder: &Path) -> Option<u64> {
    let mut free = 0;
    // SAFETY: `free` is valid for writing, and the text ends with a zero.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_knows_its_folders() {
        for folder in [downloads(), programs(), program_data(), windows(), system()] {
            assert!(folder.unwrap().is_absolute());
        }
        assert!(system().unwrap().join("tar.exe").is_file());
        assert!(free_space(&std::env::temp_dir()).unwrap() > 0);
        assert_eq!(free_space(Path::new(r"C:\no\such\folder")), None);
    }
}
