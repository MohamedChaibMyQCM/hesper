//! `hesper`: the same app without a terminal window: an icon next to the clock.
#![windows_subsystem = "windows"]

fn main() -> std::process::ExitCode {
    let word = std::env::args().nth(1).unwrap_or_default();
    hesper_host::run(&word, hesper_host::Look::Tray).unwrap_or_else(|why| {
        // At sign-in nobody asked for a window, so stay quiet.
        if word.is_empty() {
            tell(&why);
        }
        std::process::ExitCode::FAILURE
    })
}

#[cfg(windows)]
fn tell(why: &str) {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION};
    // SAFETY: both strings live until the call returns.
    unsafe { MessageBoxW(None, &HSTRING::from(why), w!("Hesper"), MB_ICONINFORMATION) };
}

#[cfg(not(windows))]
fn tell(why: &str) {
    eprintln!("{why}");
}
