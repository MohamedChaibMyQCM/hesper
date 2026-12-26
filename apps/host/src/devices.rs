//! Which devices may connect: the ones waiting to be paired, and the paired ones.

use hesper_engine::{Answer, Command, Device};
use hesper_network::Network;
use serde_json::{json, Value};
use std::collections::VecDeque;

/// The engine's own limit, in bytes.
const MAX_NAME: usize = 128;
/// Moonlight gives this name for every device.
const NO_NAME: &str = "roth";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Pair,
    Refuse,
    Forget,
}

/// What the person at this PC asked the engine to do.
pub struct Asked {
    pub wish: Wish,
    pub device: Device,
}

#[derive(Default)]
pub struct Desk {
    waiting: Vec<Device>,
    /// Nothing until the engine tells: an older one never does.
    paired: Option<Vec<Device>>,
    to_send: VecDeque<Command>,
    /// What an answer is expected for.
    asked: Option<Asked>,
    answer: Option<Answer>,
}

impl Desk {
    pub fn set_waiting(&mut self, devices: Vec<Device>) {
        self.waiting = devices;
    }

    pub fn set_paired(&mut self, devices: Vec<Device>) {
        self.paired = Some(devices);
    }

    pub fn waiting(&self) -> &[Device] {
        &self.waiting
    }

    /// Gives back what was asked, when this answers it.
    pub fn on_answer(&mut self, answer: Answer) -> Option<Asked> {
        let asked = self.asked.take_if(|a| a.device.id == answer.id);
        self.answer = Some(answer);
        asked
    }

    pub fn next_command(&mut self) -> Option<Command> {
        self.to_send.pop_front()
    }

    pub fn is_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    pub fn paired_count(&self) -> Option<usize> {
        self.paired.as_ref().map(Vec::len)
    }

    /// Accept a waiting device with the number it shows.
    pub fn pair(&mut self, id: &str, pin: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        if pin.len() != 4 || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err("Type the 4 digits shown on the device.".into());
        }
        if name.is_empty() || name.len() > MAX_NAME || name.chars().any(char::is_control) {
            return Err("Give the device a shorter, simple name.".into());
        }
        self.ask_about_waiting(id, Wish::Pair)?;
        self.to_send.push_back(Command::Pair {
            id: id.into(),
            pin: pin.into(),
            name: name.into(),
        });
        Ok(())
    }

    /// Turn a waiting device away.
    pub fn refuse(&mut self, id: &str) -> Result<(), String> {
        self.ask_about_waiting(id, Wish::Refuse)?;
        self.to_send.push_back(Command::Refuse { id: id.into() });
        Ok(())
    }

    /// Remove a paired device. The engine also ends its stream.
    pub fn forget(&mut self, id: &str) -> Result<(), String> {
        let Some(device) = self.paired.iter().flatten().find(|d| d.id == id).cloned() else {
            return Err("That device is already removed.".into());
        };
        self.ask(device, Wish::Forget)?;
        self.to_send.push_back(Command::Forget { id: id.into() });
        Ok(())
    }

    fn ask_about_waiting(&mut self, id: &str, wish: Wish) -> Result<(), String> {
        let Some(device) = self.waiting.iter().find(|d| d.id == id).cloned() else {
            return Err("That device stopped waiting. Start again on the device.".into());
        };
        self.ask(device, wish)
    }

    fn ask(&mut self, device: Device, wish: Wish) -> Result<(), String> {
        if self.asked.is_some() {
            return Err("Hesper is still busy with the last device. Try again in a moment.".into());
        }
        self.asked = Some(Asked { wish, device });
        self.answer = None;
        Ok(())
    }

    /// For Hesper's page.
    pub fn view(&self, network: &Network) -> Value {
        let waiting: Vec<_> = self
            .waiting
            .iter()
            .map(|d| json!({ "id": d.id, "name": name(d, network), "address": d.address.map(|a| a.to_canonical()) }))
            .collect();
        let paired = self.paired.as_ref().map(|list| {
            list.iter()
                .map(|d| json!({ "id": d.id, "name": d.name }))
                .collect::<Vec<_>>()
        });
        json!({
            "waiting": waiting,
            "paired": paired,
            "asked": self.asked.as_ref().map(|a| &a.device.id),
            "answer": self.answer.as_ref().map(|a| json!({ "id": a.id, "ok": a.ok, "what": explain(a) })),
        })
    }
}

/// The name in the private network is the one its owner chose.
pub fn name(device: &Device, network: &Network) -> String {
    let address = device.address.map(|a| a.to_canonical());
    let known = network
        .devices
        .iter()
        .find(|d| address.is_some_and(|a| d.addresses.contains(&a)));
    match (known, device.name.trim()) {
        (Some(d), _) => d.name.clone(),
        (None, "" | NO_NAME) => String::new(),
        (None, given) => given.chars().filter(|c| !c.is_control()).take(40).collect(),
    }
}

fn explain(answer: &Answer) -> &'static str {
    match (answer.ok, answer.why.as_str()) {
        (true, _) => "",
        (_, "wrong-number") => "The number was wrong, or the device stopped waiting. Start again on the device.",
        (_, "not-allowed") => "Only an administrator of this PC can do this.",
        (_, "busy") => "Hesper is still busy with the last device. Try again in a moment.",
        (_, "gone") => "That device is no longer there.",
        _ => "That did not work. Start again on the device.",
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use hesper_engine::Message;
    use hesper_network::{Path, Status};

    fn device(id: &str, name: &str) -> Device {
        Device {
            id: id.into(),
            name: name.into(),
            address: "::ffff:100.64.0.2".parse().ok(),
        }
    }

    pub fn waiting(id: &str, name: &str) -> Message {
        Message::Waiting {
            devices: vec![device(id, name)],
        }
    }

    fn network(names: &[&str]) -> Network {
        Network {
            status: Status::Ready,
            address: None,
            devices: names
                .iter()
                .map(|name| hesper_network::Device {
                    name: (*name).into(),
                    system: "android".into(),
                    online: true,
                    addresses: vec!["100.64.0.2".parse().unwrap()],
                    path: Path::Direct,
                    relay: None,
                })
                .collect(),
        }
    }

    fn desk() -> Desk {
        let mut desk = Desk::default();
        desk.set_waiting(vec![device("a1", "roth")]);
        desk.set_paired(vec![device("b2", "Old phone")]);
        desk
    }

    #[test]
    fn a_good_number_is_sent_once() {
        let mut d = desk();
        d.pair("a1", "0412", " My phone ").unwrap();
        assert!(d.pair("a1", "0412", "My phone").is_err());
        let expected = Command::Pair {
            id: "a1".into(),
            pin: "0412".into(),
            name: "My phone".into(),
        };
        assert_eq!(d.next_command(), Some(expected));
        assert_eq!(d.next_command(), None);
    }

    #[test]
    fn nonsense_is_never_sent() {
        let mut d = desk();
        for (id, pin, name) in [
            ("a1", "", "x"),
            ("a1", "041", "x"),
            ("a1", "04121", "x"),
            ("a1", "04a2", "x"),
            ("a1", "٠٤", "x"),
            ("a1", "0412", "  "),
            ("a1", "0412", "a\nb"),
            ("a1", "0412", &"é".repeat(65)),
            ("b2", "0412", "x"),
        ] {
            assert!(d.pair(id, pin, name).is_err(), "{id} {pin} {name}");
        }
        assert!(d.refuse("b2").is_err() && d.forget("a1").is_err());
        assert_eq!(d.next_command(), None);
        d.forget("b2").unwrap();
        assert_eq!(d.next_command(), Some(Command::Forget { id: "b2".into() }));
    }

    #[test]
    fn a_refusal_from_the_engine_is_explained_and_can_be_tried_again() {
        let mut d = desk();
        d.pair("a1", "0412", "x").unwrap();
        d.on_answer(Answer {
            id: "a1".into(),
            ok: false,
            why: "wrong-number".into(),
        });
        let view = d.view(&network(&[]));
        assert_eq!(view["asked"], Value::Null);
        assert!(view["answer"]["what"].as_str().unwrap().contains("wrong"));
        d.pair("a1", "0413", "x").unwrap();
        assert_eq!(d.view(&network(&[]))["answer"], Value::Null);
    }

    #[test]
    fn the_best_known_name_is_suggested() {
        let mut d = desk();
        assert_eq!(
            d.view(&network(&["marias-phone"]))["waiting"][0]["name"],
            "marias-phone"
        );
        assert_eq!(d.view(&network(&[]))["waiting"][0]["name"], "");
        d.set_waiting(vec![device("a1", "Pixel 9\u{7}")]);
        assert_eq!(d.view(&network(&[]))["waiting"][0]["name"], "Pixel 9");
        assert_eq!(d.view(&network(&[]))["waiting"][0]["address"], "100.64.0.2");
    }

    #[test]
    fn an_older_engine_shows_no_list() {
        assert_eq!(Desk::default().view(&network(&[]))["paired"], Value::Null);
    }
}
