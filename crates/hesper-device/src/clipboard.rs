//! Text on the Windows clipboard. Lines end with `\n` here and `\r\n` in Windows.

use std::io;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
    OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};

const TEXT: u32 = 13; // CF_UNICODETEXT

/// Password managers add one of these to say "don't pass this on".
const PRIVATE: PCWSTR = w!("ExcludeClipboardContentFromMonitorProcessing");
const MAY_SYNC: PCWSTR = w!("CanUploadToCloudClipboard");
const MAY_REMEMBER: PCWSTR = w!("CanIncludeInClipboardHistory");

/// Changes every time anything is copied.
pub fn version() -> u32 {
    // SAFETY: no arguments, only returns a number.
    unsafe { GetClipboardSequenceNumber() }
}

/// Windows lets one program at a time use the clipboard.
struct Opened;

impl Opened {
    fn open() -> io::Result<Self> {
        // SAFETY: closed again by `Drop`.
        unsafe { OpenClipboard(None)? };
        Ok(Self)
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: this thread opened it.
        let _ = unsafe { CloseClipboard() };
    }
}

/// The copied text. `None` when it isn't text, is longer than `max` bytes, or
/// was marked as private. An error means that another program is using the
/// clipboard, so try again.
pub fn read(max: usize) -> io::Result<Option<String>> {
    let open = Opened::open()?;
    if is_private(&open) {
        return Ok(None);
    }
    let text = look(&open, TEXT, |bytes| {
        let units: Vec<u16> = bytes
            .as_chunks()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .take_while(|&u| u != 0)
            // Every unit is at least one byte of text; line ends lose one.
            .take(2 * max + 1)
            .collect();
        String::from_utf16_lossy(&units).replace("\r\n", "\n")
    });
    Ok(text.filter(|t| t.len() <= max))
}

/// Replace what is on the clipboard.
pub fn write(text: &str) -> io::Result<()> {
    let units: Vec<u16> = text
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain([0])
        .collect();
    let _open = Opened::open()?;
    // SAFETY: the memory is as long as the text, and Windows owns it only if
    // SetClipboardData accepts it.
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2)?;
        let target = GlobalLock(memory).cast::<u16>();
        if target.is_null() {
            let e = io::Error::last_os_error();
            let _ = GlobalFree(Some(memory));
            return Err(e);
        }
        target.copy_from_nonoverlapping(units.as_ptr(), units.len());
        let _ = GlobalUnlock(memory);
        if let Err(e) = EmptyClipboard().and_then(|()| SetClipboardData(TEXT, Some(HANDLE(memory.0)))) {
            let _ = GlobalFree(Some(memory));
            return Err(e.into());
        }
    }
    Ok(())
}

fn is_private(open: &Opened) -> bool {
    // SAFETY: the names are static text, and the clipboard is open.
    let present = |name| unsafe {
        let format = RegisterClipboardFormatW(name);
        (format != 0 && IsClipboardFormatAvailable(format).is_ok()).then_some(format)
    };
    if present(PRIVATE).is_some() {
        return true;
    }
    [MAY_SYNC, MAY_REMEMBER].into_iter().filter_map(present).any(|format| {
        // Marked, but not readable: better not to pass it on.
        look(open, format, |b| b.iter().take(4).all(|&x| x == 0)).unwrap_or(true)
    })
}

/// Look at what the clipboard holds in one format.
fn look<T>(_open: &Opened, format: u32, look: impl FnOnce(&[u8]) -> T) -> Option<T> {
    // SAFETY: the clipboard is open, so nobody frees this memory while it is
    // locked, and Windows knows its size.
    unsafe {
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let start = GlobalLock(memory).cast::<u8>();
        if start.is_null() {
            return None;
        }
        let result = look(std::slice::from_raw_parts(start, GlobalSize(memory)));
        let _ = GlobalUnlock(memory);
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::StationsAndDesktops::{
        CreateWindowStationW, GetProcessWindowStation, GetUserObjectInformationW, SetProcessWindowStation, UOI_NAME,
    };

    /// A window station of our own has its own clipboard, so the test never
    /// touches what the person at this PC copied.
    #[test]
    fn copies_text_and_respects_private_marks() {
        unsafe {
            let station = CreateWindowStationW(PCWSTR::null(), 0, 0x37F, None).unwrap();
            SetProcessWindowStation(station).unwrap();
            let mut name = [0u16; 64];
            let now = HANDLE(GetProcessWindowStation().unwrap().0);
            GetUserObjectInformationW(now, UOI_NAME, Some(name.as_mut_ptr().cast()), 128, None).unwrap();
            assert!(!String::from_utf16_lossy(&name).starts_with("WinSta0"));
            // Windows may keep the station, and its clipboard, from the last run.
            let _open = Opened::open().unwrap();
            EmptyClipboard().unwrap();
        }
        assert_eq!(read(100).unwrap(), None);
        let before = version();
        write("Żółć\nسلام 🌙").unwrap();
        assert_ne!(version(), before);
        assert_eq!(read(100).unwrap().as_deref(), Some("Żółć\nسلام 🌙"));
        assert_eq!(read(5).unwrap(), None);

        for (name, value) in [(PRIVATE, 1u32), (MAY_SYNC, 0), (MAY_REMEMBER, 0)] {
            write("secret").unwrap();
            mark(name, value);
            assert_eq!(read(100).unwrap(), None);
        }
        write("not secret").unwrap();
        mark(MAY_SYNC, 1);
        assert_eq!(read(100).unwrap().as_deref(), Some("not secret"));
    }

    fn mark(name: PCWSTR, value: u32) {
        let _open = Opened::open().unwrap();
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, 4).unwrap();
            GlobalLock(memory).cast::<u32>().write_unaligned(value);
            let _ = GlobalUnlock(memory);
            SetClipboardData(RegisterClipboardFormatW(name), Some(HANDLE(memory.0))).unwrap();
        }
    }
}
