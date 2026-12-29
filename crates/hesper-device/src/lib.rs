//! What this PC can do (specification 12), and what may stand in the way.

use hesper_telemetry::{Advice, Level};
use serde::Serialize;

mod awake;
#[cfg(windows)]
pub mod clipboard;
#[cfg(windows)]
pub mod folders;
#[cfg(windows)]
pub mod power;
#[cfg(windows)]
pub mod programs;
#[cfg(windows)]
pub mod screens;
#[cfg(windows)]
pub mod virtual_driver;
#[cfg(windows)]
mod windows_pc;

pub use awake::Awake;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Maker {
    Nvidia,
    Intel,
    Amd,
    Other,
}

impl Maker {
    pub fn from_id(id: u32) -> Self {
        match id {
            0x10DE => Self::Nvidia,
            0x8086 => Self::Intel,
            0x1002 | 0x1022 => Self::Amd,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Graphics {
    pub name: String,
    pub maker: Maker,
    pub memory_mb: u64,
    /// This chip draws at least one screen.
    pub drives_screen: bool,
    /// What this chip can encode, best first.
    pub encodes: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Screen {
    /// As Windows and the engine call it, such as `\\.\DISPLAY1`.
    pub name: String,
    /// Made by a driver, so that a closed laptop has something to show.
    pub is_virtual: bool,
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    pub graphics: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Service {
    Running,
    Stopped,
    NotInstalled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pc {
    pub processor: String,
    pub memory_gb: u64,
    pub windows_build: u32,
    pub graphics: Vec<Graphics>,
    pub screens: Vec<Screen>,
    /// The virtual screen is installed, on or off.
    pub virtual_screen: bool,
    /// Closing the lid puts the PC to sleep. `None` = no lid, or not known.
    pub lid_sleeps: Option<bool>,
    /// Minutes before sleep while plugged in. 0 = never, `None` = not known.
    pub sleep_minutes: Option<u32>,
    pub on_battery: bool,
    pub engine: Service,
    pub private_network: Service,
}

impl Pc {
    #[cfg(windows)]
    pub fn look() -> Self {
        windows_pc::look()
    }

    /// Quicker than `look`, for asking often.
    #[cfg(windows)]
    pub fn on_battery_now() -> bool {
        windows_pc::on_battery()
    }

    /// Everything that stops Hesper, or could make it better.
    /// `kept_awake`: Hesper is running and holds off sleep while plugged in.
    pub fn advice(&self, kept_awake: bool) -> Vec<Advice> {
        let mut out = Vec::new();
        let mut add = |level, what: String, action: &str| out.push(Advice::new(level, what, action));

        match self.engine {
            Service::Running => {}
            Service::Stopped => add(
                Level::Problem,
                "The streaming engine is not running.".into(),
                "Restart this PC. If this stays, install Hesper again.",
            ),
            Service::NotInstalled => add(
                Level::Problem,
                "The streaming engine is not installed.".into(),
                "Install the Hesper engine.",
            ),
        }
        match self.private_network {
            Service::Running => {}
            Service::Stopped => add(
                Level::Problem,
                "Your private network is off, so you can only connect at home.".into(),
                "Open Tailscale from the Start menu.",
            ),
            Service::NotInstalled => add(
                Level::Problem,
                "Your private network is not set up, so you can only connect at home.".into(),
                "Install Tailscale from tailscale.com and sign in.",
            ),
        }
        if self.windows_build != 0 && self.windows_build < 22_000 {
            add(
                Level::Improve,
                "Hesper is made for Windows 11.".into(),
                "It may work here, but we don't test it.",
            );
        }
        if self.screens.is_empty() {
            add(
                Level::Problem,
                "No screen is on, so there is nothing to stream.".into(),
                if self.virtual_screen {
                    "Hesper is turning the virtual screen on. If this stays, open the lid or connect a monitor."
                } else {
                    "Open the laptop lid, wake the screen, or connect a monitor. To stream with the lid closed, install the virtual screen: run install.ps1 -VirtualScreen from Program Files, EOSIA, Hesper Updates, current."
                },
            );
        }
        if self.lid_sleeps == Some(true) && !self.on_battery {
            add(
                Level::Improve,
                "Closing the lid puts this PC to sleep, and then you can't reach it.".into(),
                "In Windows, open Choose what closing the lid does, and set Plugged in to Do nothing.",
            );
        }
        // `Other` is left out: we can't tell a virtual adapter from a real one.
        let draws = self.graphics.iter().find(|g| g.drives_screen);
        if let Some(chip) = draws.filter(|g| g.maker != Maker::Other && g.encodes.is_empty()) {
            add(
                Level::Problem,
                format!(
                    "The {} draws the screen, but Windows finds no video encoder in it.",
                    chip.name
                ),
                "Update its graphics driver. Until then the processor does the work, which is slower.",
            );
        }
        if let Some(m) = self.sleep_minutes.filter(|m| *m > 0 && !kept_awake) {
            add(
                Level::Problem,
                format!("This PC sleeps after {m} minutes, and you can't reach it while it sleeps."),
                "Turn on Keep this PC awake in Hesper, or set sleep to Never in Windows Settings, Power.",
            );
        }
        if self.on_battery {
            add(
                Level::Improve,
                "This PC is running on its battery.".into(),
                "Plug it in before you leave. On battery it may go to sleep, and games are slower.",
            );
        }
        let nvidia_idle = self
            .graphics
            .iter()
            .find(|g| g.maker == Maker::Nvidia && !g.drives_screen);
        let other_draws = self
            .graphics
            .iter()
            .find(|g| g.maker != Maker::Nvidia && g.drives_screen);
        if let (Some(fast), Some(draws)) = (nvidia_idle, other_draws) {
            add(
                Level::Note,
                format!(
                    "The {} draws the screen, so it also encodes the stream. The {} still runs your games.",
                    draws.name, fast.name
                ),
                "Nothing to do. To encode on the NVIDIA chip, choose its display mode in the laptop's own settings.",
            );
        }
        out.sort_by_key(|a| a.level);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legion() -> Pc {
        let chip = |name: &str, maker, drives_screen| Graphics {
            name: name.into(),
            maker,
            memory_mb: 8_000,
            drives_screen,
            encodes: vec!["HEVC", "H.264"],
        };
        Pc {
            processor: "Test".into(),
            memory_gb: 32,
            windows_build: 26_300,
            graphics: vec![chip("RTX", Maker::Nvidia, false), chip("UHD", Maker::Intel, true)],
            virtual_screen: false,
            lid_sleeps: Some(false),
            screens: vec![Screen {
                name: r"\\.\DISPLAY1".into(),
                is_virtual: false,
                width: 2560,
                height: 1600,
                hz: 240,
                graphics: "UHD".into(),
            }],
            sleep_minutes: Some(0),
            on_battery: false,
            engine: Service::Running,
            private_network: Service::Running,
        }
    }

    #[test]
    fn a_ready_laptop_has_no_problems() {
        let a = legion().advice(false);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].level, Level::Note);
        assert!(a[0].what.contains("UHD"));
    }

    #[test]
    fn a_desktop_with_one_nvidia_card_needs_nothing() {
        let mut pc = legion();
        pc.graphics.remove(1);
        pc.graphics[0].drives_screen = true;
        assert_eq!(pc.advice(false), vec![]);
    }

    #[test]
    fn problems_come_first() {
        let mut pc = legion();
        pc.engine = Service::NotInstalled;
        pc.private_network = Service::Stopped;
        pc.sleep_minutes = Some(30);
        pc.on_battery = true;
        pc.screens.clear();
        let a = pc.advice(false);
        assert_eq!(a.len(), 6);
        assert!(a.windows(2).all(|w| w[0].level <= w[1].level));
        assert!(a.iter().any(|a| a.what.contains("30 minutes")));
    }

    #[test]
    fn a_chip_without_an_encoder_is_reported_only_if_it_draws_the_screen() {
        let mut pc = legion();
        pc.graphics[0].encodes.clear();
        assert_eq!(pc.advice(false).len(), 1);
        pc.graphics[1].encodes.clear();
        assert!(pc.advice(false)[0].what.contains("no video encoder"));
    }

    #[test]
    fn sleep_is_no_problem_while_hesper_holds_it_off() {
        let mut pc = legion();
        pc.sleep_minutes = Some(30);
        assert_eq!(pc.advice(true).len(), 1);
        assert_eq!(pc.advice(false).len(), 2);
    }

    #[cfg(windows)]
    #[test]
    fn windows_accepts_the_request_to_stay_awake() {
        drop(Awake::hold().unwrap());
    }

    #[test]
    fn unknown_sleep_time_is_not_reported_as_a_problem() {
        let mut pc = legion();
        pc.sleep_minutes = None;
        assert_eq!(pc.advice(false).len(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn looking_at_a_real_pc_works() {
        let pc = Pc::look();
        assert!(
            !pc.processor.is_empty() && pc.memory_gb > 0 && pc.windows_build > 10_000,
            "{pc:?}"
        );
    }
}
