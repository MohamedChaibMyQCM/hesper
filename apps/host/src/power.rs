//! Staying reachable (specification FR-012): awake when it matters, waking up
//! by itself, and coming back after a restart.

use crate::{now, Shared};
use hesper_config::{Kind, Settings, Store};
use hesper_device::power::{self, Alarm, Card};
use hesper_device::{Awake, Pc};
use hesper_network::{Status, Tailscale};
use hesper_telemetry::{Advice, Level};
use serde_json::{json, Value};
use std::time::Duration;

const STARTED_AT: &str = "pc-started";
const TICK: Duration = Duration::from_secs(3);

/// What was found out about sleep and wake-up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Power {
    /// Tailscale connects while nobody is signed in. `None` = not known.
    pub before_sign_in: Option<bool>,
    /// Windows lets programs wake this PC.
    pub may_wake_itself: Option<bool>,
    /// Those that can wake this PC from home.
    pub cards: Vec<Card>,
    pub next_wake: Option<u64>,
    /// Why the last alarm could not be set.
    pub problem: Option<String>,
}

impl Power {
    pub fn look(tailscale: &Tailscale) -> Self {
        Self {
            before_sign_in: tailscale.before_sign_in(),
            may_wake_itself: power::may_wake_itself(),
            cards: power::cards().into_iter().filter(|c| c.may_wake).collect(),
            next_wake: None,
            problem: None,
        }
    }

    pub fn view(&self) -> Value {
        json!({
            "before_sign_in": self.before_sign_in,
            "next_wake": self.next_wake,
            "cable": self.cards.iter().any(|c| c.wired),
            "wifi": self.cards.iter().any(|c| !c.wired),
        })
    }

    pub fn advice(&self, pc: &Pc, settings: &Settings, network: Status) -> Vec<Advice> {
        let mut out = Vec::new();
        if network == Status::Ready && self.before_sign_in == Some(false) {
            out.push(Advice::new(
                Level::Improve,
                "After a restart, you can't reach this PC from away until someone signs in.",
                "Turn on Connect before sign-in, under While you're away.",
            ));
        }
        if settings.keep_awake && settings.awake_hours {
            if let Some(why) = &self.problem {
                out.push(Advice::new(
                    Level::Problem,
                    why.clone(),
                    "Keep it awake all day instead, under While you're away.",
                ));
            } else if self.may_wake_itself == Some(false) {
                out.push(Advice::new(
                    Level::Problem,
                    "Windows doesn't let programs wake this PC, so it won't wake up at the time you set.",
                    "In Windows' advanced power settings, under Sleep, set Allow wake timers to Enable.",
                ));
            }
            if pc.sleep_minutes == Some(0) {
                out.push(Advice::new(
                    Level::Note,
                    "You set times for this PC to be awake, but Windows never puts it to sleep anyway.",
                    "To save power, choose a sleep time in Windows Settings, Power.",
                ));
            }
        }
        out
    }
}

/// Everything about this PC, most urgent first.
pub fn all_advice(pc: &Pc, power: &Power, settings: &Settings, network: Status) -> Vec<Advice> {
    // Outside the chosen hours it may sleep: the person wanted that.
    let mut out = pc.advice(settings.keep_awake);
    out.extend(power.advice(pc, settings, network));
    out.sort_by_key(|a| a.level);
    out
}

/// Whether to hold off sleep now.
fn stay_awake(settings: &Settings, minute: Option<u16>, on_battery: bool, streaming: bool) -> bool {
    // Without a clock, reachable is better than asleep.
    let wanted = minute.map_or(settings.keep_awake, |m| settings.awake_at(m));
    streaming || (wanted && !on_battery)
}

/// When this PC should wake itself next.
fn alarm_time(settings: &Settings, now: u64) -> Option<u64> {
    (settings.keep_awake && settings.awake_hours)
        .then(|| power::next_time(settings.awake_from, now))
        .flatten()
}

/// Whether Windows started since the time that was written down.
/// The clock may have been corrected by a little in between.
fn is_a_new_start(before: Option<u64>, started: u64) -> bool {
    before.is_some_and(|b| b.abs_diff(started) > 120)
}

/// Call this once when Hesper starts.
pub fn note_restart(shared: &Shared) {
    let started = now().saturating_sub(power::since_start());
    let brain = shared.brain();
    if is_a_new_start(brain.store().kept(STARTED_AT), started) {
        brain.note(started, Kind::Restarted, "", "");
    }
    write_down(brain.store(), started);
}

fn write_down(store: &Store, started: u64) {
    if let Err(e) = store.keep(STARTED_AT, &started) {
        eprintln!("The time of the start could not be written down: {e}");
    }
}

pub fn follow(shared: &Shared) {
    let tailscale = Tailscale::find();
    let mut awake: Option<Awake> = None;
    let mut refused = false;
    let mut alarm = Alarm::new().inspect_err(|e| eprintln!("No alarm: {e}")).ok();
    let mut slept = power::slept();
    let mut round = 0u64;
    loop {
        if round.is_multiple_of(100) {
            look_again(shared, &tailscale);
        }
        round += 1;
        let (settings, streaming) = {
            let brain = shared.brain();
            (brain.settings().clone(), !brain.streams().is_empty())
        };
        let time = now();
        // First, so that a PC that was just woken does not fall asleep again.
        if !stay_awake(&settings, power::minute_of_day(time), Pc::on_battery_now(), streaming) {
            awake = None;
        } else if awake.is_none() && !refused {
            match Awake::hold() {
                Ok(a) => awake = Some(a),
                Err(e) => {
                    refused = true;
                    eprintln!("Windows would not keep this PC awake: {e}");
                }
            }
        }
        if let Some(alarm) = &mut alarm {
            let next = alarm_time(&settings, time);
            let before = shared.power().next_wake;
            if next != before {
                let problem = alarm.set(next).err();
                let mut power = shared.power();
                (power.next_wake, power.problem) = (next, problem);
            }
        }
        let total = power::slept();
        if total >= slept + 30 {
            shared.note(Kind::Slept, "", &(total - slept).to_string());
            // Things may have changed while it slept.
            round = 0;
        }
        slept = total;
        std::thread::sleep(TICK);
    }
}

fn look_again(shared: &Shared, tailscale: &Tailscale) {
    let found = Power::look(tailscale);
    let mut power = shared.power();
    *power = Power {
        next_wake: power.next_wake,
        problem: power.problem.take(),
        ..found
    };
}

/// The person switched "Connect before sign-in".
pub fn set_before_sign_in(shared: &Shared, on: bool) -> Result<(), String> {
    let tailscale = Tailscale::find();
    tailscale.set_before_sign_in(on)?;
    look_again(shared, &tailscale);
    Ok(())
}

/// `hesper-host wake AA-BB-CC-DD-EE-FF`, on another PC in the same home.
pub fn wake_another(mac: Option<&str>) -> Result<(), String> {
    let cards = power::cards();
    let Some(mac) = mac else {
        println!("To wake another PC at home:  hesper-host wake AA-BB-CC-DD-EE-FF\n");
        println!("To wake this PC from another one, use one of these there:");
        for c in cards.iter().filter(|c| c.may_wake) {
            println!("  {}  {}", c.mac, if c.wired { "cable" } else { "Wi-Fi" });
        }
        if !cards.iter().any(|c| c.may_wake) {
            println!("  None. Windows doesn't let any network card wake this PC.");
        }
        return Ok(());
    };
    let from: Vec<_> = cards
        .iter()
        .filter_map(|c| c.address)
        .filter(|a| !a.is_link_local())
        .collect();
    hesper_network::wake(mac, &from)?;
    println!("The wake-up signal was sent. A sleeping PC needs up to a minute.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hours() -> Settings {
        Settings {
            awake_hours: true,
            ..Settings::default()
        }
    }

    #[test]
    fn it_stays_awake_only_when_wanted() {
        let always = Settings::default();
        let never = Settings {
            keep_awake: false,
            ..Settings::default()
        };
        let (noon, night) = (Some(12 * 60), Some(3 * 60));
        assert!(stay_awake(&always, night, false, false) && stay_awake(&always, None, false, false));
        assert!(!stay_awake(&always, noon, true, false), "a battery runs empty");
        assert!(stay_awake(&hours(), noon, false, false) && !stay_awake(&hours(), night, false, false));
        assert!(!stay_awake(&never, noon, false, false));
        for settings in [always, never, hours()] {
            assert!(
                stay_awake(&settings, night, true, true),
                "never in the middle of a stream"
            );
        }
    }

    #[test]
    fn the_alarm_is_only_for_chosen_times() {
        let time = now();
        assert_eq!(alarm_time(&Settings::default(), time), None);
        let off = Settings {
            keep_awake: false,
            ..hours()
        };
        assert_eq!(alarm_time(&off, time), None);
        let next = alarm_time(&hours(), time).unwrap();
        assert_eq!(power::minute_of_day(next), Some(8 * 60));
    }

    #[test]
    fn a_restart_is_written_down_once() {
        assert!(!is_a_new_start(None, 5_000));
        assert!(!is_a_new_start(Some(5_000), 5_090), "a corrected clock");
        assert!(is_a_new_start(Some(5_000), 90_000));
        let shared = Shared::new(Store::in_memory().unwrap());
        let count = || shared.brain().store().events(10).unwrap().len();
        note_restart(&shared);
        assert_eq!(count(), 0, "the first time there is nothing to compare");
        write_down(shared.brain().store(), 1_000);
        note_restart(&shared);
        note_restart(&shared);
        assert_eq!(count(), 1);
    }

    #[test]
    fn advice_fits_the_settings() {
        let pc = Pc::look();
        let mut power = Power {
            before_sign_in: Some(false),
            may_wake_itself: Some(false),
            ..Power::default()
        };
        let says =
            |p: &Power, s: &Settings, text: &str| p.advice(&pc, s, Status::Ready).iter().any(|a| a.what.contains(text));
        assert!(says(&power, &Settings::default(), "After a restart"));
        assert!(!says(&power, &Settings::default(), "wake"));
        assert!(says(&power, &hours(), "doesn't let programs wake"));
        assert!(power.advice(&pc, &Settings::default(), Status::NotInstalled).is_empty());
        (power.before_sign_in, power.may_wake_itself) = (None, None);
        assert!(!says(&power, &hours(), "After a restart") && !says(&power, &hours(), "doesn't let"));
    }
}
