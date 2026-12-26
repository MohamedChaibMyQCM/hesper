//! The icon next to the clock: says how Hesper is doing, opens the page, quits.

use crate::Shared;
use std::cell::RefCell;
use std::sync::Arc;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_SUCCESS, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NIN_SELECT, NOTIFYICONDATAW, NOTIFYICONDATAW_0, NOTIFYICON_VERSION_4,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DispatchMessageW, GetCursorPos, GetMessageW, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, SetTimer,
    TrackPopupMenu, HICON, LR_DEFAULTCOLOR, MF_STRING, MSG, TPM_LAYOUTRTL, TPM_NONOTIFY, TPM_RETURNCMD,
    WINDOW_EX_STYLE, WM_APP, WM_CONTEXTMENU, WM_ENDSESSION, WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
};

const FROM_ICON: u32 = WM_APP + 1;
/// Also sent by the enter key; not in the `windows` crate.
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;
const OPEN: u32 = 1;
const QUIT: u32 = 2;
const LIGHT: &[u8] = include_bytes!("../icons/tray-light.png");
const NAVY: &[u8] = include_bytes!("../icons/tray-navy.png");

struct Tray {
    shared: Arc<Shared>,
    open: Box<dyn Fn()>,
    /// What is on the taskbar now: the words, and whether it is a light taskbar.
    shown: Option<(String, bool)>,
    icon: HICON,
    /// Windows sends this when the taskbar is made again, without our icon.
    taskbar_is_new: u32,
}

thread_local! {
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

/// Show the icon until the program ends. Needs a thread of its own.
pub fn run(shared: Arc<Shared>, open: impl Fn() + 'static) -> windows::core::Result<()> {
    let class = w!("HesperTray");
    // SAFETY: the window belongs to this thread, and its strings are static.
    unsafe {
        let module = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: module.into(),
            lpszClassName: class,
            ..Default::default()
        });
        // Never shown. A message-only window would miss the taskbar's news.
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Hesper"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )?;
        let tray = Tray {
            shared,
            open: Box::new(open),
            shown: None,
            icon: HICON::default(),
            taskbar_is_new: RegisterWindowMessageW(w!("TaskbarCreated")),
        };
        TRAY.with_borrow_mut(|t| t.insert(tray).refresh(window));
        SetTimer(Some(window), 1, 2_000, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

impl Tray {
    /// Also tries again if the taskbar was not ready, as when signing in.
    fn refresh(&mut self, window: HWND) {
        let now = (words(&self.shared, in_arabic()), taskbar_is_light());
        if self.shown.as_ref() == Some(&now) {
            return;
        }
        let mut data = about(window);
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = FROM_ICON;
        // One place stays empty, for the 0 that ends the text.
        for (to, from) in data.szTip[..127].iter_mut().zip(now.0.encode_utf16()) {
            *to = from;
        }
        // SAFETY: `data` says its own size; the old icon is freed after use.
        unsafe {
            let image = if now.1 { NAVY } else { LIGHT };
            let icon = CreateIconFromResourceEx(image, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR).unwrap_or_default();
            data.hIcon = icon;
            let done = if self.shown.is_some() {
                Shell_NotifyIconW(NIM_MODIFY, &data).as_bool()
            } else {
                Shell_NotifyIconW(NIM_ADD, &data).as_bool() && Shell_NotifyIconW(NIM_SETVERSION, &data).as_bool()
            };
            let old = std::mem::replace(&mut self.icon, icon);
            if !old.is_invalid() {
                let _ = DestroyIcon(old);
            }
            self.shown = done.then_some(now);
        }
    }
}

fn about(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        Anonymous: NOTIFYICONDATAW_0 {
            uVersion: NOTIFYICON_VERSION_4,
        },
        ..Default::default()
    }
}

/// The icon can't know what language the page shows, so it follows Windows.
fn in_arabic() -> bool {
    const ARABIC: u16 = 0x01;
    // SAFETY: only reads a setting. The low 10 bits are the language.
    unsafe { GetUserDefaultUILanguage() & 0x3FF == ARABIC }
}

fn words(shared: &Shared, arabic: bool) -> String {
    let brain = shared.brain();
    let (english, in_arabic) = if brain.devices().is_waiting() {
        ("a device wants to connect", "يريد جهاز الاتصال")
    } else if let Some(s) = brain.streams().last() {
        let mbps = f64::from(s.live.target_kbps) / 1000.0;
        return if arabic {
            format!("Hesper: بث جارٍ، {mbps:.1} ميغابت/ث")
        } else {
            format!("Hesper: streaming, {mbps:.1} Mbps")
        };
    } else if brain.engine().is_some() {
        ("ready", "جاهز")
    } else {
        ("the engine is not connected", "المحرك غير متصل")
    };
    format!("Hesper: {}", if arabic { in_arabic } else { english })
}

fn taskbar_is_light() -> bool {
    let (mut light, mut size) = (0u32, 4u32);
    // SAFETY: `size` is the size of `light` in bytes.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        )
    };
    result == ERROR_SUCCESS && light == 1
}

fn open_page() {
    TRAY.with_borrow(|t| t.iter().for_each(|t| (t.open)()));
}

fn quit(window: HWND) {
    // Saves the session that is running.
    TRAY.with_borrow(|t| t.iter().for_each(|t| t.shared.brain().engine_gone(crate::now())));
    // SAFETY: removes our own icon; `about` is a complete description.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &about(window));
    }
    std::process::exit(0);
}

fn menu(window: HWND) {
    // SAFETY: the menu is made, used and destroyed here.
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let arabic = in_arabic();
        let (open, leave, side) = if arabic {
            ("فتح Hesper", "إنهاء Hesper", TPM_LAYOUTRTL)
        } else {
            ("Open Hesper", "Quit Hesper", Default::default())
        };
        for (id, text) in [(OPEN, open), (QUIT, leave)] {
            let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(HSTRING::from(text).as_ptr()));
        }
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Without this the menu stays open when you click elsewhere.
        let _ = SetForegroundWindow(window);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | side,
            at.x,
            at.y,
            None,
            window,
            None,
        );
        let _ = DestroyMenu(menu);
        chosen.0 as u32
    };
    match chosen {
        OPEN => open_page(),
        QUIT => quit(window),
        _ => {}
    }
}

extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        FROM_ICON => match l.0 as u32 & 0xFFFF {
            NIN_SELECT | NIN_KEYSELECT => open_page(),
            WM_CONTEXTMENU => menu(window),
            _ => {}
        },
        WM_TIMER => refresh(window, false),
        // Windows is shutting down or signing out.
        WM_ENDSESSION if w.0 != 0 => quit(window),
        _ if is_new_taskbar(message) => refresh(window, true),
        // SAFETY: the arguments are the ones Windows gave us.
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

/// An open menu keeps handling messages, so never hold the tray for long.
fn refresh(window: HWND, again: bool) {
    TRAY.with(|t| {
        if let Ok(mut t) = t.try_borrow_mut() {
            if let Some(tray) = t.as_mut() {
                if again {
                    tray.shown = None;
                }
                tray.refresh(window);
            }
        }
    });
}

fn is_new_taskbar(message: u32) -> bool {
    TRAY.with(|t| {
        t.try_borrow()
            .is_ok_and(|t| t.as_ref().is_some_and(|t| t.taskbar_is_new == message))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_the_same_in_both_languages() {
        let shared = Shared::new(hesper_config::Store::in_memory().unwrap());
        assert_eq!(words(&shared, false), "Hesper: the engine is not connected");
        assert_eq!(words(&shared, true), "Hesper: المحرك غير متصل");
    }
}
