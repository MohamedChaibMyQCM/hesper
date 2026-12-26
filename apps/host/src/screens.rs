//! Keeping something on that can be streamed, and choosing which screen is.

use crate::Shared;
use hesper_device::screens::{self, Kind};
use hesper_device::{virtual_driver, Pc};
use std::path::PathBuf;
use std::time::Duration;

const TICK: Duration = Duration::from_secs(3);
/// Turning screens on is tried this often, then left to the person.
const TRIES: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Do {
    Nothing,
    /// A real screen came back, so the virtual one goes off.
    Rest,
    /// Nothing is on although a virtual screen is there.
    TurnOn,
}

#[derive(Debug, Default)]
struct Watch {
    /// No real screen was on, and nothing was tidied up since.
    was_alone: bool,
    dark: u32,
    tries: u32,
}

impl Watch {
    /// Only a change is acted on. Somebody who turns the virtual screen on next
    /// to a real one wants it there.
    fn next(&mut self, real: bool, is_virtual: bool, installed: bool, streaming: bool) -> Do {
        if real {
            (self.dark, self.tries) = (0, 0);
            if !self.was_alone || streaming {
                return Do::Nothing;
            }
            self.was_alone = false;
            return if is_virtual { Do::Rest } else { Do::Nothing };
        }
        self.was_alone = true;
        if is_virtual || !installed {
            (self.dark, self.tries) = (0, 0);
            return Do::Nothing;
        }
        // Windows needs a moment after the lid was closed.
        self.dark += 1;
        if self.dark < 3 || self.tries >= TRIES {
            return Do::Nothing;
        }
        (self.dark, self.tries) = (0, self.tries + 1);
        Do::TurnOn
    }
}

pub fn follow(shared: &Shared) {
    let mut watch = Watch::default();
    loop {
        std::thread::sleep(TICK);
        let Ok(on) = screens::active() else {
            continue;
        };
        let has = |wanted| on.iter().any(|(_, kind)| *kind == wanted);
        let (real, is_virtual) = (has(Kind::Real), has(Kind::Virtual));
        let installed = is_virtual || (!real && screens::has_virtual());
        let streaming = !shared.brain().streams().is_empty();
        let result = match watch.next(real, is_virtual, installed, streaming) {
            Do::Nothing => Ok(()),
            Do::Rest => screens::rest_virtual(),
            Do::TurnOn => screens::use_all(),
        };
        if let Err(e) = result {
            eprintln!("Screens: {e}");
        }
    }
}

/// `hesper-host install-screen <MttVDD.inf>`, from the installer script.
pub fn install(driver: Option<&str>) -> Result<(), String> {
    let driver = PathBuf::from(driver.ok_or("Say where the driver is.")?);
    let pc = Pc::look();
    let chip = virtual_driver::best_chip(&pc.graphics).map(|g| g.name.as_str());
    // Somebody who uses this driver already keeps their own settings.
    if !virtual_driver::is_installed()? || virtual_driver::uses_our_settings() {
        virtual_driver::write_settings(chip)?;
    }
    let restart = virtual_driver::install(&driver).inspect_err(|_| {
        if virtual_driver::is_installed() == Ok(false) {
            virtual_driver::remove_settings();
        }
    })?;
    println!(
        "The virtual screen is installed. {} draws it.",
        chip.unwrap_or("Windows chooses what")
    );
    if restart {
        println!("Windows needs a restart to finish it.");
    }
    // Windows adds it to the desktop when it is new.
    std::thread::sleep(Duration::from_secs(5));
    if let Err(e) = screens::rest_virtual() {
        println!("It is still on next to your real screen. You can turn it off in Windows Settings, Display. ({e})");
    }
    Ok(())
}

pub fn remove() -> Result<(), String> {
    virtual_driver::remove()?;
    virtual_driver::remove_settings();
    println!("The virtual screen is removed.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_laptop_gets_its_virtual_screen_and_loses_it_again() {
        let mut w = Watch::default();
        assert_eq!(w.next(true, false, true, false), Do::Nothing);
        // The lid closes, and Windows does not help.
        let steps: Vec<_> = (0..3).map(|_| w.next(false, false, true, false)).collect();
        assert_eq!(steps, [Do::Nothing, Do::Nothing, Do::TurnOn]);
        assert_eq!(w.next(false, true, true, true), Do::Nothing);
        // The lid opens during a stream: the picture must not jump.
        assert_eq!(w.next(true, true, true, true), Do::Nothing);
        assert_eq!(w.next(true, true, true, false), Do::Rest);
        assert_eq!(
            w.next(true, true, true, false),
            Do::Nothing,
            "turned on by hand, so it stays"
        );
    }

    #[test]
    fn it_does_not_try_for_ever() {
        let mut w = Watch::default();
        let tries = (0..100)
            .filter(|_| w.next(false, false, true, false) == Do::TurnOn)
            .count();
        assert_eq!(tries, 3);
        // Without the driver there is nothing to turn on.
        assert!((0..20).all(|_| Watch::default().next(false, false, false, false) == Do::Nothing));
        // Both from the start: maybe wanted.
        assert_eq!(Watch::default().next(true, true, true, false), Do::Nothing);
    }
}
