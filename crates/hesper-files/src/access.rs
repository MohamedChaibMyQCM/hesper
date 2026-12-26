use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a code works, and how many wrong ones end it.
const CODE_LIVES: Duration = Duration::from_secs(5 * 60);
const TRIES: u8 = 5;
const MOST_DEVICES: usize = 20;

/// A device as it is kept on this PC. Its secret is not here, only a
/// fingerprint of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    pub id: String,
    pub name: String,
    /// Seconds since 1970.
    pub added: u64,
    secret: String,
}

/// A device that asked for something. `allowed` turns false when it is removed.
#[derive(Debug, Clone)]
pub struct Device {
    pub id: String,
    pub name: String,
    allowed: Arc<AtomicBool>,
}

impl Device {
    pub fn allowed(&self) -> bool {
        self.allowed.load(Ordering::Relaxed)
    }
}

struct Code {
    digits: String,
    until: Instant,
    tries: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Joined {
    /// What the device must show from now on.
    Yes(String),
    WrongCode,
    /// There is no code, it is too old, or it was guessed too often.
    NoCode,
    TooMany,
}

/// Who may use the folder.
pub struct Access {
    devices: Vec<(Known, Arc<AtomicBool>)>,
    code: Option<Code>,
}

impl Access {
    pub fn new(known: Vec<Known>) -> Self {
        let devices = known
            .into_iter()
            .map(|k| (k, Arc::new(AtomicBool::new(true))))
            .collect();
        Self { devices, code: None }
    }

    pub fn known(&self) -> Vec<Known> {
        self.devices.iter().map(|(k, _)| k.clone()).collect()
    }

    /// Make a new code. An older one stops working.
    pub fn invite(&mut self, now: Instant) -> Result<(), String> {
        // Below the largest multiple of 10^8, so that every code is equally likely.
        let number = loop {
            let n = u32::from_be_bytes(random()?);
            if n < 4_200_000_000 {
                break n % 100_000_000;
            }
        };
        self.code = Some(Code {
            digits: format!("{number:08}"),
            until: now + CODE_LIVES,
            tries: TRIES,
        });
        Ok(())
    }

    pub fn stop_inviting(&mut self) {
        self.code = None;
    }

    /// The code to show, and the seconds it still works.
    pub fn code(&self, now: Instant) -> Option<(&str, u64)> {
        let code = self.code.as_ref()?;
        let left = code.until.checked_duration_since(now)?.as_secs();
        (left > 0).then_some((&*code.digits, left))
    }

    pub fn join(&mut self, digits: &str, name: &str, today: u64, now: Instant) -> Result<Joined, String> {
        if self.code(now).is_none() {
            self.code = None;
            return Ok(Joined::NoCode);
        }
        let Some(code) = &mut self.code else {
            return Ok(Joined::NoCode);
        };
        if !same(digits.as_bytes(), code.digits.as_bytes()) {
            code.tries -= 1;
            if code.tries == 0 {
                self.code = None;
            }
            return Ok(Joined::WrongCode);
        }
        if self.devices.len() >= MOST_DEVICES {
            return Ok(Joined::TooMany);
        }
        let (id, secret) = (hex(&random::<8>()?), hex(&random::<32>()?));
        self.code = None; // It works once.
        let known = Known {
            id: id.clone(),
            name: name.chars().filter(|c| !c.is_control()).take(40).collect(),
            added: today,
            secret: fingerprint(&secret),
        };
        self.devices.push((known, Arc::new(AtomicBool::new(true))));
        Ok(Joined::Yes(format!("{id}.{secret}")))
    }

    /// The device that shows this, if it may still come in.
    pub fn device(&self, shown: &str) -> Option<Device> {
        let (id, secret) = shown.split_once('.')?;
        let (known, allowed) = self.devices.iter().find(|(k, _)| k.id == id)?;
        same(fingerprint(secret).as_bytes(), known.secret.as_bytes()).then(|| Device {
            id: known.id.clone(),
            name: known.name.clone(),
            allowed: allowed.clone(),
        })
    }

    /// Also ends what the device is doing now.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|(k, allowed)| {
            let stays = k.id != id;
            if !stays {
                allowed.store(false, Ordering::Relaxed);
            }
            stays
        });
        self.devices.len() < before
    }
}

fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|e| format!("Windows gave no random numbers: {e}"))?;
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn fingerprint(secret: &str) -> String {
    hex(&Sha256::digest(secret))
}

/// Compare without revealing how much was right.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invited() -> (Access, String, Instant) {
        let now = Instant::now();
        let mut a = Access::new(Vec::new());
        a.invite(now).unwrap();
        let code = a.code(now).unwrap().0.to_owned();
        (a, code, now)
    }

    fn wrong(code: &str) -> String {
        format!("{:08}", (code.parse::<u32>().unwrap() + 1) % 100_000_000)
    }

    #[test]
    fn a_code_lets_one_device_in_once() {
        let (mut a, code, now) = invited();
        assert_eq!(code.len(), 8);
        let Joined::Yes(shown) = a.join(&code, "Pixel", 5, now).unwrap() else {
            panic!()
        };
        assert_eq!(a.device(&shown).unwrap().name, "Pixel");
        assert_eq!(a.join(&code, "Second", 5, now).unwrap(), Joined::NoCode);
        for bad in [
            "",
            ".",
            &shown[..shown.len() - 1],
            &shown.replace('.', ""),
            &format!("{shown}0"),
        ] {
            assert!(a.device(bad).is_none(), "{bad}");
        }
        // After a restart it still knows the device, without having kept its secret.
        let kept = a.known();
        assert!(!shown.contains(&kept[0].secret));
        assert!(Access::new(kept).device(&shown).is_some());
    }

    #[test]
    fn guessing_and_waiting_end_the_code() {
        let (mut a, code, now) = invited();
        for _ in 0..TRIES {
            assert_eq!(a.join(&wrong(&code), "x", 0, now).unwrap(), Joined::WrongCode);
        }
        assert_eq!(a.join(&code, "x", 0, now).unwrap(), Joined::NoCode);

        let (mut a, code, now) = invited();
        let later = now + CODE_LIVES;
        assert_eq!(a.code(later), None);
        assert_eq!(a.join(&code, "x", 0, later).unwrap(), Joined::NoCode);

        let (mut a, code, now) = invited();
        a.stop_inviting();
        assert_eq!(a.join(&code, "x", 0, now).unwrap(), Joined::NoCode);
    }

    #[test]
    fn a_removed_device_is_out_at_once() {
        let (mut a, code, now) = invited();
        let Joined::Yes(shown) = a.join(&code, "Pixel", 5, now).unwrap() else {
            panic!()
        };
        let device = a.device(&shown).unwrap();
        assert!(device.allowed());
        assert!(!a.remove("other"));
        assert!(a.remove(&device.id));
        assert!(!device.allowed());
        assert!(a.device(&shown).is_none());
    }
}
