//! Live figures, session summaries, and advice in plain words
//! (specification 16).

use hesper_network::Path;
use serde::{Deserialize, Serialize};

/// Totals as the engine reports them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Totals {
    pub at_ms: u64,
    pub rtt_ms: u32,
    pub kbps: u32,
    pub frames_sent: u64,
    pub frames_lost: u64,
    pub bytes_sent: u64,
    pub picture_bytes: u64,
}

/// Figures for about the last second.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Live {
    pub fps: f64,
    pub loss: f64,
    pub rtt_ms: u32,
    /// What may go out, including repair data.
    pub target_kbps: u32,
    /// What really went out, including repair data.
    pub sent_kbps: u32,
    /// The part of it that is picture. 0 with an older engine.
    pub picture_kbps: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// Seconds since 1970.
    pub started: u64,
    pub seconds: u64,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub codec: String,
    pub average_kbps: u32,
    pub lowest_kbps: u32,
    pub highest_kbps: u32,
    pub average_rtt_ms: u32,
    pub loss: f64,
    pub path: Path,
    pub bitrate_changes: u32,
}

/// Follows one stream from its first sample to its last.
#[derive(Debug, Clone)]
pub struct Meter {
    first: Totals,
    last: Totals,
    recent: std::collections::VecDeque<Totals>,
    rtt_sum: u64,
    rtt_count: u64,
    lowest: u32,
    highest: u32,
    changes: u32,
    time_on: [(Path, u64); 4],
}

impl Meter {
    pub fn new(first: Totals) -> Self {
        Self {
            first,
            last: first,
            recent: [first].into(),
            rtt_sum: 0,
            rtt_count: 0,
            lowest: first.kbps,
            highest: first.kbps,
            changes: 0,
            time_on: [(Path::Home, 0), (Path::Direct, 0), (Path::Relay, 0), (Path::Unknown, 0)],
        }
    }

    pub fn add(&mut self, t: Totals, path: Path) {
        let step = t.at_ms.saturating_sub(self.last.at_ms);
        if step == 0 {
            return;
        }
        if let Some((_, ms)) = self.time_on.iter_mut().find(|(p, _)| *p == path) {
            *ms += step;
        }
        if t.rtt_ms > 0 {
            self.rtt_sum += u64::from(t.rtt_ms);
            self.rtt_count += 1;
        }
        if t.kbps != self.last.kbps {
            self.changes += 1;
        }
        self.lowest = self.lowest.min(t.kbps);
        self.highest = self.highest.max(t.kbps);
        self.last = t;
        self.recent.push_back(t);
        while self.recent.len() > 2 && self.recent[1].at_ms + 1_000 <= t.at_ms {
            self.recent.pop_front();
        }
    }

    pub fn live(&self) -> Live {
        let a = self.recent.front().unwrap_or(&self.last);
        let b = &self.last;
        let ms = b.at_ms.saturating_sub(a.at_ms);
        let mut live = Live {
            rtt_ms: b.rtt_ms,
            target_kbps: b.kbps,
            ..Live::default()
        };
        if ms > 0 {
            let sent = b.frames_sent.saturating_sub(a.frames_sent);
            live.fps = sent as f64 * 1000.0 / ms as f64;
            live.loss = share(b.frames_lost.saturating_sub(a.frames_lost), sent);
            live.sent_kbps = (b.bytes_sent.saturating_sub(a.bytes_sent) * 8 / ms) as u32;
            live.picture_kbps = (b.picture_bytes.saturating_sub(a.picture_bytes) * 8 / ms) as u32;
        }
        live
    }

    pub fn seconds(&self) -> u64 {
        self.last.at_ms.saturating_sub(self.first.at_ms) / 1000
    }

    /// The path used for most of the session.
    pub fn main_path(&self) -> Path {
        self.time_on
            .iter()
            .filter(|(_, ms)| *ms > 0)
            .max_by_key(|(_, ms)| *ms)
            .map_or(Path::Unknown, |(p, _)| *p)
    }

    pub fn summary(&self, started: u64, width: u32, height: u32, fps: u32, codec: &str) -> Summary {
        let ms = self.last.at_ms.saturating_sub(self.first.at_ms).max(1);
        let bytes = self.last.bytes_sent.saturating_sub(self.first.bytes_sent);
        Summary {
            started,
            seconds: self.seconds(),
            width,
            height,
            fps,
            codec: codec.to_owned(),
            average_kbps: (bytes * 8 / ms) as u32,
            lowest_kbps: self.lowest,
            highest_kbps: self.highest,
            average_rtt_ms: self.rtt_sum.checked_div(self.rtt_count).unwrap_or(0) as u32,
            loss: share(
                self.last.frames_lost.saturating_sub(self.first.frames_lost),
                self.last.frames_sent.saturating_sub(self.first.frames_sent),
            ),
            path: self.main_path(),
            bitrate_changes: self.changes,
        }
    }
}

fn share(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        (part as f64 / whole as f64).min(1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Something stops Hesper from working.
    Problem,
    /// It works, but could be better.
    Improve,
    /// Good to know.
    Note,
}

/// What happened, and what the person can do about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Advice {
    pub level: Level,
    pub what: String,
    pub action: String,
}

impl Advice {
    pub fn new(level: Level, what: impl Into<String>, action: impl Into<String>) -> Self {
        Self {
            level,
            what: what.into(),
            action: action.into(),
        }
    }
}

/// Advice about a running stream.
/// `fewer`: the frame rate used instead of the full one, when it was lowered.
/// `smaller`: the same for the size of the picture.
/// `old_codec`: the stream uses H.264, which needs more room than HEVC and AV1.
pub fn advise(
    live: &Live,
    path: Path,
    adjustable: bool,
    max_kbps: u32,
    fewer: Option<u32>,
    smaller: Option<(u32, u32)>,
    old_codec: bool,
) -> Vec<Advice> {
    let mut out = Vec::new();
    if !adjustable {
        out.push(Advice::new(
            Level::Improve,
            "This encoder can't change quality while you stream.",
            "Choose NVIDIA or Intel encoding in the engine's settings.",
        ));
    }
    if live.loss > 0.05 {
        out.push(Advice::new(
            Level::Improve,
            format!("{:.0}% of frames are getting lost.", live.loss * 100.0),
            if adjustable {
                "Hesper is lowering the quality now. The picture should be smooth again within seconds."
            } else {
                "Choose a lower bitrate in Moonlight."
            },
        ));
    }
    if path == Path::Relay {
        out.push(Advice::new(
            Level::Note,
            "You are connected through a relay, which can be slower.",
            "It is still encrypted. Another network, or a cable at home, may allow a direct connection.",
        ));
    }
    if live.rtt_ms >= 1_000 {
        out.push(Advice::new(
            Level::Improve,
            format!("The picture arrives {} seconds late.", (live.rtt_ms + 500) / 1_000),
            "The connection is stuck. Hesper sends almost nothing until it is free again. Move to a place with a better signal.",
        ));
    } else if live.rtt_ms > 120 {
        out.push(Advice::new(
            Level::Note,
            format!("The network adds {} ms of delay.", live.rtt_ms),
            "Work and films are fine. Fast games will feel slow.",
        ));
    }
    if let Some((width, height)) = smaller {
        out.push(Advice::new(
            Level::Note,
            format!("Hesper is sending a smaller picture, {width} x {height}, to keep it moving."),
            "This connection is very slow. The full size comes back by itself.",
        ));
    } else if let Some(fps) = fewer {
        out.push(Advice::new(
            Level::Note,
            format!("Hesper is sending {fps} frames a second to keep the picture clear."),
            "The connection has little room now. The frames come back by themselves.",
        ));
    }
    if smaller.is_none() && live.fps > 20.0 && max_kbps >= 4_000 && live.target_kbps < 2_500 {
        out.push(Advice::new(
            Level::Improve,
            "This connection is very slow, so the picture is soft.",
            "Choose 720p in Moonlight for sharper text at this speed.",
        ));
    }
    if old_codec && adjustable && live.fps > 20.0 && max_kbps >= 6_000 && live.target_kbps < 5_000 {
        out.push(Advice::new(
            Level::Note,
            "This stream uses H.264, which looks less sharp on a slow connection.",
            "If your device can play HEVC, choose Automatic or HEVC as its video codec, then connect again.",
        ));
    }
    out.sort_by_key(|a| a.level);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64, kbps: u32, lost: u64) -> Totals {
        Totals {
            at_ms: ms,
            rtt_ms: 70,
            kbps,
            frames_sent: ms * 60 / 1000,
            frames_lost: lost,
            bytes_sent: ms * 1000, // 8,000 kbps
            picture_bytes: ms * 800,
        }
    }

    #[test]
    fn live_figures_cover_the_last_second() {
        let mut m = Meter::new(at(0, 6000, 0));
        for i in 1..=100 {
            m.add(at(i * 100, 6000, if i > 50 { 100 } else { 0 }), Path::Direct);
        }
        let live = m.live();
        assert!((live.fps - 60.0).abs() < 1.0, "{live:?}");
        assert_eq!((live.loss, live.sent_kbps, live.rtt_ms), (0.0, 8000, 70));
        assert_eq!(live.picture_kbps, 6400);
    }

    #[test]
    fn a_summary_adds_up() {
        let mut m = Meter::new(at(0, 6000, 0));
        for i in 1..=100u64 {
            let path = if i <= 70 { Path::Relay } else { Path::Direct };
            m.add(at(i * 100, if i < 50 { 6000 } else { 9000 }, i / 10), path);
        }
        let s = m.summary(1, 1920, 1080, 60, "HEVC");
        assert_eq!(
            (s.seconds, s.average_kbps, s.lowest_kbps, s.highest_kbps),
            (10, 8000, 6000, 9000)
        );
        assert_eq!((s.path, s.bitrate_changes, s.average_rtt_ms), (Path::Relay, 1, 70));
        assert!((s.loss - 10.0 / 600.0).abs() < 1e-9);
    }

    #[test]
    fn an_empty_session_is_not_a_crash() {
        let m = Meter::new(at(5, 6000, 0));
        assert_eq!(m.live().fps, 0.0);
        assert_eq!(m.summary(0, 0, 0, 0, "").path, Path::Unknown);
    }

    #[test]
    fn a_healthy_stream_needs_no_advice() {
        let live = Live {
            fps: 60.0,
            loss: 0.0,
            rtt_ms: 8,
            target_kbps: 20_000,
            sent_kbps: 20_000,
            picture_kbps: 0,
        };
        assert_eq!(advise(&live, Path::Home, true, 20_000, None, None, false), vec![]);
    }

    #[test]
    fn a_bad_stream_gets_the_most_useful_advice_first() {
        let live = Live {
            fps: 25.0,
            loss: 0.5,
            rtt_ms: 200,
            target_kbps: 1_500,
            sent_kbps: 2_000,
            picture_kbps: 0,
        };
        let a = advise(&live, Path::Relay, true, 20_000, None, None, false);
        assert_eq!(a.len(), 4);
        assert_eq!(a[0].what, "50% of frames are getting lost.");
        assert!(a.iter().all(|a| !a.action.is_empty()));
    }
}
