//! The shared clipboard: cuts copied text into parts and puts parts together.
//!
//! No Windows in here. See "Clipboard" in `docs/PROTOCOL.md`.

use hesper_engine::Command;
use std::collections::{HashMap, VecDeque};

/// Longest text in bytes. The Clients have the same limit.
pub const MAX: usize = 64 * 1024;
const PART: usize = 1_000;
const HEADER: usize = 12;

#[derive(Default)]
pub struct Clips {
    to_send: VecDeque<(u32, Command)>,
    transfer: u32,
    coming: HashMap<u32, Coming>,
    received: Option<String>,
}

struct Coming {
    transfer: u32,
    total: usize,
    bytes: Vec<u8>,
}

impl Clips {
    /// Send a text that was copied on this PC to these streams.
    pub fn copied(&mut self, text: &str, streams: &[u32]) {
        // What was copied before is out of date.
        self.to_send.clear();
        if text.is_empty() || text.len() > MAX {
            return;
        }
        self.transfer = self.transfer.wrapping_add(1);
        for &id in streams {
            for (i, bytes) in text.as_bytes().chunks(PART).enumerate() {
                let mut part = Vec::with_capacity(HEADER + bytes.len());
                for number in [self.transfer, text.len() as u32, (i * PART) as u32] {
                    part.extend(number.to_be_bytes());
                }
                part.extend(bytes);
                let part = part.iter().map(|b| format!("{b:02x}")).collect();
                self.to_send.push_back((id, Command::Clip { id, part }));
            }
        }
    }

    pub fn next(&mut self, count: usize) -> impl Iterator<Item = Command> + '_ {
        let count = count.min(self.to_send.len());
        self.to_send.drain(..count).map(|(_, command)| command)
    }

    /// Add a part from a device. The link is in order, so anything unexpected
    /// belongs to a text that was given up.
    pub fn on_part(&mut self, stream: u32, part: &str) {
        let Some(part) = from_hex(part).filter(|p| p.len() > HEADER && p.len() <= HEADER + PART) else {
            return;
        };
        let number = |at: usize| u32::from_be_bytes([part[at], part[at + 1], part[at + 2], part[at + 3]]);
        let (transfer, total, offset) = (number(0), number(4) as usize, number(8) as usize);
        if offset == 0 {
            self.coming.remove(&stream);
            if (1..=MAX).contains(&total) {
                let bytes = Vec::with_capacity(total);
                self.coming.insert(stream, Coming { transfer, total, bytes });
            }
        }
        let Some(coming) = self.coming.get_mut(&stream) else {
            return;
        };
        let bytes = &part[HEADER..];
        let fits = coming.transfer == transfer && coming.total == total && coming.bytes.len() == offset;
        if !fits || offset + bytes.len() > total {
            return;
        }
        coming.bytes.extend(bytes);
        if coming.bytes.len() == total {
            let text = self
                .coming
                .remove(&stream)
                .and_then(|c| String::from_utf8(c.bytes).ok());
            // A NUL would end the text early in Windows.
            self.received = text.filter(|t| !t.contains('\0'));
        }
    }

    /// The last text a device copied, once.
    pub fn take_received(&mut self) -> Option<String> {
        self.received.take()
    }

    /// Forget everything about streams that no longer share.
    pub fn keep(&mut self, sharing: &[u32]) {
        self.to_send.retain(|(id, _)| sharing.contains(id));
        self.coming.retain(|id, _| sharing.contains(id));
        if sharing.is_empty() {
            self.received = None;
        }
    }
}

fn from_hex(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) || !hex.is_ascii() {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(clips: &mut Clips) -> Vec<String> {
        clips
            .next(usize::MAX)
            .map(|c| match c {
                Command::Clip { part, .. } => part,
                other => panic!("{other:?}"),
            })
            .collect()
    }

    fn travel(text: &str) -> Option<String> {
        let (mut here, mut there) = (Clips::default(), Clips::default());
        here.copied(text, &[7]);
        for part in parts(&mut here) {
            there.on_part(7, &part);
        }
        there.take_received()
    }

    #[test]
    fn text_arrives_whole_even_when_cut_inside_a_letter() {
        for text in ["a", "سلام 🌙", &"é🌙".repeat(5_000), &"x".repeat(MAX)] {
            assert_eq!(travel(text).as_deref(), Some(text));
        }
        assert_eq!(travel(""), None);
        assert_eq!(travel(&"x".repeat(MAX + 1)), None);
        assert_eq!(travel("a\0b"), None);
    }

    #[test]
    fn a_part_is_what_the_engine_expects() {
        let mut clips = Clips::default();
        clips.copied("€", &[1]);
        assert_eq!(parts(&mut clips), ["000000010000000300000000e282ac"]);
    }

    #[test]
    fn a_newer_text_replaces_one_that_is_still_leaving() {
        let (mut here, mut there) = (Clips::default(), Clips::default());
        here.copied(&"old".repeat(2_000), &[1]);
        for command in here.next(2).collect::<Vec<_>>() {
            let Command::Clip { part, .. } = command else { panic!() };
            there.on_part(1, &part);
        }
        here.copied("new", &[1]);
        for part in parts(&mut here) {
            there.on_part(1, &part);
        }
        assert_eq!(there.take_received().as_deref(), Some("new"));
    }

    #[test]
    fn broken_parts_and_other_streams_do_no_harm() {
        let (mut here, mut there) = (Clips::default(), Clips::default());
        here.copied(&"abc".repeat(1_000), &[1]);
        let all = parts(&mut here);
        for bad in [
            "",
            "zz",
            "é",
            "00",
            "000000010000000300000000",
            "0000000100000003ffffffff61",
        ] {
            there.on_part(1, bad);
        }
        there.on_part(1, &all[0]);
        there.on_part(2, &all[1]);
        there.on_part(1, &all[2]);
        assert_eq!(there.take_received(), None);
        there.keep(&[]);
        there.on_part(1, &all[1]);
        assert!(there.coming.is_empty());
    }
}
