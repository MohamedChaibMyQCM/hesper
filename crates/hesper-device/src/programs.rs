//! Programs and Steam games in the Start menu and on the desktop.
//!
//! Only shortcuts that start a program without arguments: a device can then
//! start exactly what the name says, and nothing else.

use serde::Serialize;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::{Interface, GUID, HSTRING, PCWSTR};
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_PublicDesktop, IShellLinkW,
    SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT,
};

const DEEPEST: usize = 6;
const STEAM: &str = "steam://rungameid/";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Program {
    pub name: String,
    pub path: String,
}

/// Everything found, by name.
pub fn list() -> Vec<Program> {
    // On its own thread, so it can't disturb how others use COM.
    std::thread::spawn(look).join().unwrap_or_default()
}

fn look() -> Vec<Program> {
    let mut files = Vec::new();
    // A desktop can hold whole projects. Only shortcuts right on it count.
    for (folder, deeper) in [
        (&FOLDERID_CommonPrograms, DEEPEST),
        (&FOLDERID_Programs, DEEPEST),
        (&FOLDERID_PublicDesktop, 0),
        (&FOLDERID_Desktop, 0),
    ] {
        if let Some(folder) = known(folder) {
            shortcuts(&folder, deeper, &mut files);
        }
    }
    // SAFETY: a new thread, and balanced below.
    let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let found = files.iter().filter_map(|f| read(f)).collect();
    if started.is_ok() {
        // SAFETY: every COM object is gone by now.
        unsafe { CoUninitialize() };
    }
    tidy(found)
}

fn known(id: &GUID) -> Option<PathBuf> {
    // SAFETY: Windows gives a text that we copy and free once.
    unsafe {
        let text = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = text.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(text.0.cast()));
        path
    }
}

fn shortcuts(folder: &Path, deeper: usize, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        // Links to folders are not followed, so this can't go round in circles.
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            if deeper > 0 {
                shortcuts(&path, deeper - 1, found);
            }
        } else if extension(&path, "lnk") || extension(&path, "url") {
            found.push(path);
        }
    }
}

fn extension(path: &Path, wanted: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(wanted))
}

fn read(shortcut: &Path) -> Option<Program> {
    let name = shortcut.file_stem()?.to_str()?.trim().to_owned();
    let path = if extension(shortcut, "url") {
        steam_game(&String::from_utf8_lossy(&std::fs::read(shortcut).ok()?))?
    } else {
        target(shortcut)?
    };
    Some(Program { name, path })
}

fn steam_game(file: &str) -> Option<String> {
    let address = file.lines().find_map(|l| l.trim().strip_prefix("URL="))?;
    let number = address.strip_prefix(STEAM)?;
    (!number.is_empty() && number.len() <= 20 && number.bytes().all(|b| b.is_ascii_digit())).then(|| address.to_owned())
}

/// The program behind a shortcut, if it starts without arguments.
fn target(shortcut: &Path) -> Option<String> {
    let file: Vec<u16> = shortcut.as_os_str().encode_wide().chain([0]).collect();
    let (mut path, mut arguments) = ([0u16; 1024], [0u16; 1024]);
    // SAFETY: COM runs on this thread, and the texts live long enough. The
    // shortcut is only read: `Resolve` would look for a lost program.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>()
            .ok()?
            .Load(PCWSTR(file.as_ptr()), STGM_READ)
            .ok()?;
        link.GetPath(&mut path, std::ptr::null_mut(), 0).ok()?;
        link.GetArguments(&mut arguments).ok()?;
    }
    let path = crate::windows_pc::text(&path);
    (arguments[0] == 0 && is_program(&path) && is_on_this_pc(&path) && Path::new(&path).is_file()).then_some(path)
}

/// A network drive that is away would keep us waiting for each shortcut.
fn is_on_this_pc(path: &str) -> bool {
    // 4: a network drive.
    // SAFETY: the text lives until the call returns.
    path.get(..3)
        .is_some_and(|drive| unsafe { GetDriveTypeW(&HSTRING::from(drive)) } != 4)
}

/// What the engine accepts too.
fn is_program(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() <= 1024
        && b.len() >= 8
        && b[0].is_ascii_alphabetic()
        && &b[1..3] == br":\"
        && extension(Path::new(path), "exe")
        && !path.contains(['"', '$', '/'])
        && !path.contains(r"\..\")
        // Windows Installer gives the picture of some shortcuts, not their program.
        && !path.to_lowercase().contains(r":\windows\installer\")
}

fn tidy(mut found: Vec<Program>) -> Vec<Program> {
    found.retain(|p| {
        let name = p.name.to_lowercase();
        let ends = ["uninstall", "désinstaller", "unins0"];
        !p.name.is_empty()
            && p.name.len() <= 128
            && !p.name.contains('$')
            && !p.name.chars().any(char::is_control)
            && !ends
                .iter()
                .any(|w| name.contains(w) || p.path.to_lowercase().contains(w))
    });
    found.sort_by_cached_key(|p| (p.name.to_lowercase(), p.path.to_lowercase()));
    // The same program is often in the Start menu and on the desktop. Two
    // programs with one name could not be told apart on a device.
    found.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_programs_and_steam_games() {
        assert!(is_program(r"C:\Program Files\App\App.EXE"));
        for bad in [
            "",
            r"C:\a.bat",
            r"\\server\share\a.exe",
            r"C:\x\..\a.exe",
            r"C:\WINDOWS\Installer\{0AF7}\app.exe",
            r"C:\$(X)\a.exe",
            "C:/dir/a.exe",
            r"%windir%\explorer.exe",
        ] {
            assert!(!is_program(bad), "{bad}");
        }
        let game = |url: &str| steam_game(&format!("[InternetShortcut]\r\nIconIndex=0\r\nURL={url}\r\n"));
        assert_eq!(game("steam://rungameid/620").as_deref(), Some("steam://rungameid/620"));
        for bad in [
            "steam://rungameid/",
            "steam://rungameid/6 -x",
            "steam://install/6",
            "https://a.example",
        ] {
            assert_eq!(game(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_list_is_tidy() {
        let p = |name: &str, path: &str| Program {
            name: name.into(),
            path: path.into(),
        };
        let list = tidy(vec![
            p("Zed", r"C:\z.exe"),
            p("Uninstall Zed", r"C:\u.exe"),
            p("app", r"C:\a.exe"),
            p("App", r"C:\b.exe"),
        ]);
        assert_eq!(list, [p("app", r"C:\a.exe"), p("Zed", r"C:\z.exe")]);
    }

    #[test]
    fn the_real_start_menu_can_be_read() {
        assert!(list().iter().all(|p| p.path.starts_with(STEAM) || is_program(&p.path)));
    }
}
