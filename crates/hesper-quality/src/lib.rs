//! Real-time bitrate control (specification 6.5).
//!
//! The rule: a softer picture that moves is better than a sharp picture that
//! breaks. The controller is a pure state machine. It never reads a clock and
//! never touches the network, so every decision can be replayed in a test.
//!
//! Two independent signals mean "too much":
//! * **frames are being lost**, even if delay looks normal (a relay or mobile
//!   network that simply drops the excess);
//! * **delay is rising** above its usual level (a router that queues it).

mod picture;

pub use picture::{Allowed, Picture, PictureControl};

use std::collections::VecDeque;

/// What happened on the network since the previous sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// Time on any clock that only moves forward, in milliseconds.
    pub at_ms: u64,
    /// Latest round-trip time, or 0 when it is not known yet.
    pub rtt_ms: u32,
    /// How long the Client has said nothing. It normally speaks every 100 ms.
    pub silent_ms: u64,
    pub frames_sent: u32,
    pub frames_lost: u32,
    /// Everything sent for video, including error-correction data.
    pub bytes_sent: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub min_kbps: u32,
    pub max_kbps: u32,
    pub start_kbps: u32,
}

impl Limits {
    /// Limits for a session where the Client allows at most `max_kbps`.
    /// Starts carefully: a fixed high starting value is never trusted.
    pub fn for_session(max_kbps: u32) -> Self {
        let max_kbps = max_kbps.max(MIN_KBPS);
        Self {
            min_kbps: MIN_KBPS,
            max_kbps,
            start_kbps: max_kbps.min(START_KBPS),
        }
    }
}

/// Small frames travel in padded packets with repair data, so this low target
/// still sends about 1.2 Mbps at 30 frames a second.
const MIN_KBPS: u32 = 500;
/// For a connection where everything waits in a long queue.
pub const JAMMED_KBPS: u32 = 100;
const START_KBPS: u32 = 6_000;

/// How far back the controller looks.
const WINDOW_MS: u64 = 500;
/// Share of frames lost that counts as congestion.
const LOSS_LIMIT: f64 = 0.03;
/// Above this share the measured delivery rate is trusted more than the target.
const HEAVY_LOSS: f64 = 0.10;
/// So many frames lost in the last moments mean that most of what we send does
/// not fit. A Client waits for a fresh picture after a loss and stays silent
/// about the frames in between, so the real loss is far higher.
const FLOOD: f64 = 0.20;
const FLOOD_WINDOW_MS: u64 = 300;
const FLOOD_CUT: f64 = 0.5;
const MOST_DEEP_CUTS: u32 = 2;
/// A Client that says nothing for this long can no longer report trouble.
const SILENT_MS: u64 = 500;
/// From here on, halve the bitrate each second until it speaks again.
const SILENT_CUT_MS: u64 = 1_000;
/// Smallest cut, and the headroom left under a measured limit.
const CUT: f64 = 0.80;
/// Clean time needed before the first raise after a cut.
const CALM_MS: u64 = 1_500;
const RAISE_EVERY_MS: u64 = 500;
/// After a jam that lost nothing, go back quickly to this share of the bitrate
/// from before it. Half still fits if the connection really got twice as slow.
const AFTER_JAM: f64 = 0.5;
const AFTER_JAM_RAISE: f64 = 1.35;
/// A late reply while we send far less than allowed is no sign that the target
/// was too much: we never tried it. Only be careful with the next movement.
const UNPROVEN: f64 = 0.7;
const CAREFUL: f64 = 0.5;
/// So late that everything sent now waits behind old pictures. Then only
/// sending almost nothing helps.
const JAMMED_MS: u32 = 1_000;
const FREE_MS: u32 = 500;
/// How long a failed level is remembered as the likely limit.
const CEILING_MEMORY_MS: u64 = 20_000;
/// Cuts in a row that did not help: the loss is not caused by our bitrate.
const USELESS_CUTS: u32 = 3;
/// A cut needs time to empty the queue, so it is judged by whether the delay
/// falls. This long without falling means that it did not help.
const STILL_HIGH_MS: u64 = 1_000;
/// Then one deep cut: if nothing arrives whole any more, nobody reports a loss,
/// and small steps would leave the picture frozen for seconds.
const STILL_HIGH_CUT: f64 = 0.4;
/// Mobile networks answer now early, now late. A full connection makes every
/// reply late, so there the quickest of the last few replies tells the truth.
const JUMPY_LOOK: usize = 3;
/// A route is jumpy if one in four replies comes so much earlier than the last.
const JUMPY_MS: u32 = 20;
const JUMPY_REPLIES: usize = 16;
/// The engine measures about every 500 ms and repeats the last delay until then.
/// The same number only counts as news after this time.
const SAME_RTT_MS: u64 = 400;
/// On a jumpy route one late reply must not count twice.
const SAME_RTT_JUMPY_MS: u64 = 800;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Frames were lost.
    Loss,
    /// Delay rose clearly above its usual level.
    Delay,
    /// The Client says nothing any more, so nobody could report a loss.
    Silence,
    /// The connection is clean and has room.
    Room,
    /// The route changed, so earlier measurements no longer apply.
    Route,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decision {
    pub kbps: u32,
    pub reason: Reason,
}

#[derive(Debug, Clone)]
pub struct Controller {
    limits: Limits,
    target: f64,
    window: VecDeque<Sample>,
    /// Lowest recent delay: one minimum per 10 seconds, for one minute.
    rtt_floor: VecDeque<(u64, u32)>,
    high_rtt_samples: u32,
    /// The last delay that was measured, and when.
    last_rtt: (u32, u64),
    /// The last few delays, for how much they jump.
    replies: VecDeque<u32>,
    /// The last delay that was not high, and when.
    normal_rtt: Option<(u32, u64)>,
    /// The delay we wait to see fall, since when, and cuts that did not help.
    waiting: Option<(u32, u64, u32)>,
    settle_until: u64,
    last_trouble: u64,
    last_raise: u64,
    /// Level that recently failed, and when.
    ceiling: Option<(f64, u64)>,
    useless_cuts: u32,
    loss_before_cut: f64,
    /// Deep cuts since the last calm moment.
    deep_cuts: u32,
    ignore_loss_until: u64,
    /// The bitrate before a jam that only delayed, and whether we went up again.
    jam: Option<(f64, bool)>,
    /// Shortest delay of this route, and whether pictures now wait far longer.
    shortest: u32,
    jammed: bool,
    started: bool,
}

impl Controller {
    pub fn new(limits: Limits) -> Self {
        let min = limits.min_kbps.max(1);
        let max = limits.max_kbps.max(min);
        let limits = Limits {
            min_kbps: min,
            max_kbps: max,
            start_kbps: limits.start_kbps.clamp(min, max),
        };
        Self {
            target: f64::from(limits.start_kbps),
            limits,
            window: VecDeque::new(),
            rtt_floor: VecDeque::new(),
            high_rtt_samples: 0,
            last_rtt: (0, 0),
            replies: VecDeque::new(),
            normal_rtt: None,
            waiting: None,
            settle_until: 0,
            last_trouble: 0,
            last_raise: 0,
            ceiling: None,
            useless_cuts: 0,
            loss_before_cut: 0.0,
            deep_cuts: 0,
            ignore_loss_until: 0,
            jam: None,
            shortest: 0,
            jammed: false,
            started: false,
        }
    }

    pub fn target_kbps(&self) -> u32 {
        self.target.round() as u32
    }

    /// Whether pictures wait so long on the way that new ones only add to it.
    pub fn is_jammed(&self) -> bool {
        self.jammed
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// The connection moved, for example from direct to relay. Old delay and
    /// limits say nothing about the new route, so start carefully again.
    pub fn route_changed(&mut self, at_ms: u64) -> Option<Decision> {
        self.window.clear();
        self.rtt_floor.clear();
        self.high_rtt_samples = 0;
        self.waiting = None;
        self.normal_rtt = None;
        self.last_rtt = (0, 0);
        self.replies.clear();
        self.ceiling = None;
        self.useless_cuts = 0;
        self.ignore_loss_until = 0;
        self.jam = None;
        self.shortest = 0;
        self.jammed = false;
        self.last_trouble = at_ms;
        self.settle_until = at_ms + WINDOW_MS;
        let careful = self.target.min(f64::from(self.limits.start_kbps));
        self.set(careful, Reason::Route)
    }

    /// Feed one sample, ideally every 100 to 250 ms. Returns a new bitrate
    /// only when it should change.
    pub fn on_sample(&mut self, s: Sample) -> Option<Decision> {
        if !self.started {
            self.started = true;
            self.last_trouble = s.at_ms;
            self.last_raise = s.at_ms;
        }
        if self.window.back().is_some_and(|last| s.at_ms <= last.at_ms) {
            return None; // Repeated or out of order.
        }
        self.window.push_back(s);
        while self.window.front().is_some_and(|f| f.at_ms + WINDOW_MS <= s.at_ms) {
            self.window.pop_front();
        }

        if s.silent_ms >= SILENT_MS {
            // The delay and the losses are old news now.
            self.last_trouble = s.at_ms;
            if s.silent_ms < SILENT_CUT_MS || s.at_ms < self.settle_until {
                return None;
            }
            self.settle_until = s.at_ms + SILENT_CUT_MS;
            return self.set(self.target * 0.5, Reason::Silence);
        }

        let rtt_high = self.rtt_is_high(s);
        let s = Sample {
            rtt_ms: self.honest_rtt(s),
            ..s
        };
        let (loss, sent_kbps) = self.measure();

        if s.at_ms < self.settle_until {
            return None; // The last change has not reached the Client yet.
        }

        let losing = loss > LOSS_LIMIT && s.at_ms >= self.ignore_loss_until;
        if losing {
            return self.cut(s, loss, sent_kbps, true);
        }
        if rtt_high {
            let first = self.waiting.is_none();
            if self.should_cut_for_delay(s) {
                if first && sent_kbps < self.target * UNPROVEN {
                    return self.be_careful(s, sent_kbps);
                }
                return self.cut(s, loss, sent_kbps, false);
            }
            // Still too high to ask for more.
            self.last_trouble = self.last_trouble.max(s.at_ms.saturating_sub(CALM_MS - RAISE_EVERY_MS));
            return None;
        }
        if self.jammed {
            self.last_trouble = s.at_ms;
            return None;
        }
        if loss <= LOSS_LIMIT {
            self.deep_cuts = 0;
            self.useless_cuts = 0;
        }
        self.maybe_raise(s.at_ms, sent_kbps)
    }

    fn measure(&self) -> (f64, f64) {
        let (mut sent, mut lost, mut bytes) = (0u64, 0u64, 0u64);
        for s in &self.window {
            sent += u64::from(s.frames_sent);
            lost += u64::from(s.frames_lost);
            bytes += s.bytes_sent;
        }
        // One lost frame on a nearly still screen is not a trend.
        let loss = if lost < 2 || sent == 0 {
            0.0
        } else {
            (lost as f64 / sent as f64).min(1.0)
        };
        let span = match (self.window.front(), self.window.back()) {
            (Some(a), Some(b)) if b.at_ms > a.at_ms => {
                // The first sample covers the interval before it.
                let n = self.window.len() as f64;
                (b.at_ms - a.at_ms) as f64 * n / (n - 1.0)
            }
            _ => WINDOW_MS as f64,
        };
        (loss, bytes as f64 * 8.0 / span)
    }

    /// Whether the connection suddenly carries far less than before. The usual
    /// window still holds good moments then, which hide how bad it is.
    fn is_flooded(&self, now: u64) -> bool {
        // Count from the first loss: what came before it was another connection.
        let recent = self.window.iter().filter(|s| s.at_ms + FLOOD_WINDOW_MS > now);
        let (sent, lost) = recent
            .skip_while(|s| s.frames_lost == 0)
            .fold((0u64, 0u64), |(sent, lost), s| {
                (sent + u64::from(s.frames_sent), lost + u64::from(s.frames_lost))
            });
        lost >= 2 && lost as f64 >= sent as f64 * FLOOD
    }

    fn rtt_is_high(&mut self, s: Sample) -> bool {
        if s.rtt_ms == 0 {
            return false;
        }
        let same = s.rtt_ms == self.last_rtt.0;
        let wait = if self.is_jumpy() {
            SAME_RTT_JUMPY_MS
        } else {
            SAME_RTT_MS
        };
        let news = !same || s.at_ms >= self.last_rtt.1 + wait;
        if news {
            self.shortest = match self.shortest {
                0 => s.rtt_ms,
                low => low.min(s.rtt_ms),
            };
            // A satellite is always slow; that is not a jam.
            let longer = self.shortest.saturating_mul(2);
            self.jammed = if self.jammed {
                s.rtt_ms > FREE_MS.max(longer)
            } else {
                s.rtt_ms >= JAMMED_MS.max(longer.saturating_mul(2))
            };
            if !same {
                self.replies.push_back(s.rtt_ms);
            }
            if self.replies.len() > JUMPY_REPLIES {
                self.replies.pop_front();
            }
            // Two measurements must agree on a new low. One can be wrong, and
            // everything after it would look slow. That includes the first.
            if self.last_rtt.0 == 0 {
                self.last_rtt = (s.rtt_ms, s.at_ms);
                return false;
            }
            let sure = s.rtt_ms.max(self.last_rtt.0);
            match self.rtt_floor.back_mut() {
                Some((t, low)) if s.at_ms < *t + 10_000 => *low = (*low).min(sure),
                _ => self.rtt_floor.push_back((s.at_ms, sure)),
            }
        }
        while self.rtt_floor.len() > 6 {
            self.rtt_floor.pop_front();
        }
        let floor = self.rtt_floor.iter().map(|(_, r)| *r).min().unwrap_or(0);
        // At least 30 ms of queue, or half as much again on a slow route.
        let limit = floor.saturating_add((floor / 2).max(30));
        let honest = self.honest_rtt(s);
        if honest <= limit {
            self.high_rtt_samples = 0;
            self.waiting = None;
            self.normal_rtt = Some((honest, s.at_ms));
        } else if news {
            self.high_rtt_samples += 1;
        }
        if news {
            self.last_rtt = (s.rtt_ms, s.at_ms);
        }
        // Two in a row: a single late reply is normal on Wi-Fi.
        // After a cut, every high delay is part of the same trouble.
        self.high_rtt_samples >= 2 || self.waiting.is_some()
    }

    /// Whether a high delay is new trouble, or only what is left of the old.
    fn should_cut_for_delay(&mut self, s: Sample) -> bool {
        let Some((seen, since, useless)) = self.waiting else {
            self.waiting = Some((s.rtt_ms, s.at_ms, 0));
            return true;
        };
        if s.rtt_ms + (seen / 16).max(5) < seen {
            // Falling: the queue drains, or one late reply fades away.
            self.waiting = Some((s.rtt_ms, s.at_ms, 0));
            return false;
        }
        if s.rtt_ms > seen + (seen / 4).max(20) {
            self.waiting = Some((s.rtt_ms, s.at_ms, useless));
            return true;
        }
        if s.at_ms < since + STILL_HIGH_MS {
            return false;
        }
        if useless + 1 >= USELESS_CUTS {
            // The delay does not care what we send: the route got longer.
            self.accept_delay(s.at_ms, s.rtt_ms);
            return false;
        }
        self.waiting = Some((s.rtt_ms, s.at_ms, useless + 1));
        true
    }

    fn accept_delay(&mut self, now: u64, rtt_ms: u32) {
        self.rtt_floor.clear();
        self.rtt_floor.push_back((now, rtt_ms));
        self.high_rtt_samples = 0;
        self.waiting = None;
        self.ceiling = None;
    }

    fn is_jumpy(&self) -> bool {
        let mut falls: Vec<u32> = self
            .replies
            .iter()
            .zip(self.replies.iter().skip(1))
            .map(|(a, b)| a.saturating_sub(*b))
            .collect();
        falls.sort_unstable();
        falls.len() >= JUMPY_REPLIES / 4 && falls[falls.len() * 3 / 4] > JUMPY_MS
    }

    /// The delay to judge by: the last one, or on a jumpy route the quickest of
    /// the last few.
    fn honest_rtt(&self, s: Sample) -> u32 {
        if !self.is_jumpy() {
            return s.rtt_ms;
        }
        let recent = self.replies.iter().rev().take(JUMPY_LOOK);
        recent.copied().min().unwrap_or(s.rtt_ms).min(s.rtt_ms)
    }

    /// How fast delay grew since it was last normal: ms of new queue per ms.
    fn rtt_growth(&self, s: Sample) -> f64 {
        match self.normal_rtt {
            Some((low, at)) if s.at_ms > at && s.rtt_ms > low => f64::from(s.rtt_ms - low) / (s.at_ms - at) as f64,
            _ => 0.0,
        }
    }

    /// A late reply on a nearly still screen. If it stays late, the next look
    /// cuts for real.
    fn be_careful(&mut self, s: Sample, sent_kbps: f64) -> Option<Decision> {
        self.last_trouble = s.at_ms;
        self.settle_until = s.at_ms + u64::from(s.rtt_ms.clamp(50, 400)) + 200;
        let start = f64::from(self.limits.start_kbps);
        let careful = (start * CAREFUL).max(sent_kbps / UNPROVEN);
        self.set(self.target.min(careful), Reason::Delay)
    }

    fn cut(&mut self, s: Sample, loss: f64, sent_kbps: f64, losing: bool) -> Option<Decision> {
        self.last_trouble = s.at_ms;

        if losing {
            // Did the previous cut change anything?
            if self.loss_before_cut > 0.0 && loss > self.loss_before_cut * 0.7 {
                self.useless_cuts += 1;
            } else {
                self.useless_cuts = 0;
            }
            self.loss_before_cut = loss;
            // Light loss that ignores our cuts is a poor radio link, not a
            // full one. Cutting further would only make the picture worse.
            if self.useless_cuts >= USELESS_CUTS && loss < HEAVY_LOSS {
                self.useless_cuts = 0;
                self.loss_before_cut = 0.0;
                self.ignore_loss_until = s.at_ms + CEILING_MEMORY_MS;
                self.last_trouble = 0;
                return None;
            }
        }

        // On a still page we send far less than the target, so the target is
        // unproven and what we really sent is the better starting point.
        let real = if sent_kbps > 0.0 {
            self.target.min(sent_kbps)
        } else {
            self.target
        };
        // Frames break from a few lost packets, so frame loss overstates packet
        // loss. Light loss says little about how much too much we send.
        let lost = if losing && loss > HEAVY_LOSS { loss } else { 0.0 };
        // A queue that grows by 40 ms every 100 ms means that 40% of what we
        // send does not fit. Never cut to less than 40% in one step.
        let keep = 1.0 - lost.max(self.rtt_growth(s));
        // Two deep cuts leave a quarter. After that, some of the losses we still
        // hear about are older than the last cut.
        // A loss while we test a known limit is our own doing, not a sudden drop.
        let testing = self.ceiling.is_some_and(|(bad, _)| self.target > bad * 0.8);
        let heavy = if self.deep_cuts > 0 {
            loss > HEAVY_LOSS
        } else {
            !testing && self.is_flooded(s.at_ms)
        };
        let most = if losing && heavy && self.deep_cuts < MOST_DEEP_CUTS {
            self.deep_cuts += 1;
            FLOOD_CUT
        } else if !losing && matches!(self.waiting, Some((_, at, 1)) if at == s.at_ms) && !self.is_jumpy() {
            STILL_HIGH_CUT
        } else {
            CUT
        };
        let next = real * keep.clamp(0.4, most);
        self.jam = match self.jam {
            _ if losing => None,
            None => Some((real, false)),
            Some((before, false)) => Some((before, false)),
            // It came back while we went up: that was no passing jam.
            Some((_, true)) => None,
        };
        // The second cut of one jam says nothing about a lower limit.
        self.ceiling = Some((self.jam.map_or(real, |(before, _)| before), s.at_ms));
        self.high_rtt_samples = 0;
        // Wait until the effect of this cut can be seen.
        self.settle_until = s.at_ms + u64::from(s.rtt_ms.clamp(50, 400)) + 200;
        self.window.clear();
        self.set(next, if losing { Reason::Loss } else { Reason::Delay })
    }

    fn maybe_raise(&mut self, now: u64, sent_kbps: f64) -> Option<Decision> {
        if now < self.last_trouble + CALM_MS || now < self.last_raise + RAISE_EVERY_MS {
            return None;
        }
        // A still page proves nothing about how much would fit.
        if sent_kbps < self.target * 0.7 {
            return None;
        }
        self.last_raise = now;
        // Too old, or clearly passed without trouble: the limit has moved.
        if self
            .ceiling
            .is_some_and(|(bad, t)| now > t + CEILING_MEMORY_MS || self.target > bad * 1.05)
        {
            self.ceiling = None;
        }
        if let Some((before, _)) = self.jam {
            if self.target < before * AFTER_JAM {
                self.jam = Some((before, true));
                return self.set((self.target * AFTER_JAM_RAISE).min(before * AFTER_JAM), Reason::Room);
            }
            self.jam = None;
        }
        let next = match self.ceiling {
            // Near a level that failed: test it gently.
            Some((bad, _)) if self.target >= bad * 0.85 => self.target * 1.015,
            Some((bad, _)) => (self.target * 1.08).min(bad * 0.86),
            None => self.target * 1.08,
        };
        self.set(next, Reason::Room)
    }

    fn set(&mut self, kbps: f64, reason: Reason) -> Option<Decision> {
        let next = kbps.clamp(f64::from(self.limits.min_kbps), f64::from(self.limits.max_kbps));
        let changed = next.round() != self.target.round();
        self.target = next;
        changed.then(|| Decision {
            kbps: self.target_kbps(),
            reason,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(at_ms: u64, rtt_ms: u32, lost: u32, kbps: u64) -> Sample {
        Sample {
            at_ms,
            rtt_ms,
            silent_ms: 0,
            frames_sent: 6,
            frames_lost: lost,
            bytes_sent: kbps * 100 / 8,
        }
    }

    #[test]
    fn stays_inside_its_limits() {
        let mut c = Controller::new(Limits::for_session(12_000));
        for i in 1..3_000u64 {
            let lost = if i % 400 > 200 { 6 } else { 0 };
            c.on_sample(sample(i * 100, 50, lost, u64::from(c.target_kbps())));
            assert!((MIN_KBPS..=12_000).contains(&c.target_kbps()));
        }
    }

    #[test]
    fn strange_limits_do_not_panic() {
        for (min, max, start) in [(0, 0, 0), (9_000, 100, 5), (1, u32::MAX, u32::MAX)] {
            let mut c = Controller::new(Limits {
                min_kbps: min,
                max_kbps: max,
                start_kbps: start,
            });
            for i in 0..50 {
                c.on_sample(sample(i, u32::MAX, u32::MAX, u64::from(u32::MAX)));
            }
            assert!(c.target_kbps() >= 1);
        }
    }

    #[test]
    fn silence_is_not_a_good_sign() {
        // As on mobile data on 26 December 2026: the phone stopped answering and
        // the bitrate went on rising.
        let mut c = Controller::new(Limits::for_session(15_000));
        let mut at = 0;
        let mut go = |c: &mut Controller, seconds: u64, silent: bool| {
            for i in 1..=seconds * 10 {
                at += 100;
                let mut s = sample(at, 79, 0, u64::from(c.target_kbps()));
                s.silent_ms = if silent { i * 100 } else { 60 };
                c.on_sample(s);
            }
            c.target_kbps()
        };
        let before = go(&mut c, 5, false);
        assert!(go(&mut c, 1, true) <= before);
        let after = go(&mut c, 5, true);
        assert!(after <= before / 8, "{before} then {after}");
        assert!(go(&mut c, 30, true) >= MIN_KBPS);
        assert!(go(&mut c, 30, false) > before);
    }

    #[test]
    fn a_short_silence_costs_nothing() {
        let mut c = Controller::new(Limits::for_session(15_000));
        for i in 1..=300u64 {
            let before = c.target_kbps();
            let mut s = sample(i * 100, 79, 0, u64::from(before));
            s.silent_ms = if i % 50 < 9 { i % 50 * 100 } else { 60 };
            c.on_sample(s);
            assert!(c.target_kbps() >= before);
        }
    }

    #[test]
    fn repeated_or_old_samples_are_ignored() {
        let mut c = Controller::new(Limits::for_session(20_000));
        c.on_sample(sample(1_000, 40, 0, 6_000));
        assert_eq!(c.on_sample(sample(1_000, 40, 6, 6_000)), None);
        assert_eq!(c.on_sample(sample(400, 40, 6, 6_000)), None);
    }

    #[test]
    fn one_lost_frame_or_one_late_reply_changes_nothing() {
        let mut c = Controller::new(Limits::for_session(20_000));
        for i in 1..=10 {
            c.on_sample(sample(i * 100, 40, 0, 6_000));
        }
        assert_eq!(c.on_sample(sample(1_100, 40, 1, 6_000)), None);
        assert_eq!(c.on_sample(sample(1_200, 200, 0, 6_000)), None);
        assert_eq!(c.target_kbps(), 6_000);
    }

    /// Measured on 26 December 2026: 8.8 Mbps became 0.7 on a still page.
    #[test]
    fn a_late_reply_on_a_still_page_is_no_slow_connection() {
        let mut c = Controller::new(Limits::for_session(15_000));
        let mut at = 0;
        let mut step = |c: &mut Controller, rtt, kbps| {
            at += 100;
            c.on_sample(sample(at, rtt, 0, kbps));
        };
        for _ in 0..100 {
            let now = u64::from(c.target_kbps());
            step(&mut c, 70, now);
        }
        for _ in 0..5 {
            for i in 0..50 {
                step(&mut c, if i < 5 { 150 } else { 70 + i % 3 }, 860);
            }
            assert!(c.target_kbps() >= 3_000, "{}", c.target_kbps());
        }
    }

    #[test]
    fn a_still_page_on_a_really_slow_connection_is_cut() {
        let mut c = Controller::new(Limits::for_session(15_000));
        for i in 1..=100u64 {
            c.on_sample(sample(i * 100, 70, 0, 860));
        }
        for i in 101..=140u64 {
            c.on_sample(sample(i * 100, 70 + (i as u32 - 100) * 20, 0, 860));
        }
        assert!(c.target_kbps() < 800, "{}", c.target_kbps());
    }

    /// The delays of a real stream on mobile data, 26 December 2026, 20:21. The
    /// first one was a lucky 69 ms, and the picture stayed poor for a minute.
    #[test]
    fn a_slow_and_jumpy_route_is_not_a_full_one() {
        #[rustfmt::skip]
        let seconds: [u32; 100] = [
            69, 263, 221, 207, 251, 233, 372, 192, 251, 200, 190, 289, 229, 219, 222, 217, 237, 215, 465, 231,
            207, 251, 219, 223, 250, 247, 247, 188, 206, 356, 236, 269, 446, 280, 223, 317, 204, 575, 202, 218,
            204, 267, 203, 220, 325, 218, 222, 221, 216, 231, 237, 251, 219, 216, 217, 220, 231, 238, 205, 189,
            235, 220, 309, 236, 250, 179, 223, 222, 206, 219, 283, 221, 527, 296, 344, 300, 299, 222, 207, 439,
            204, 252, 222, 278, 207, 295, 359, 234, 207, 204, 186, 424, 190, 202, 218, 188, 189, 280, 207, 251,
        ];
        let mut c = Controller::new(Limits::for_session(15_000));
        let (mut at, mut sum) = (0, 0);
        for (n, rtt) in seconds.iter().enumerate() {
            let next = seconds.get(n + 1).unwrap_or(rtt) + 37;
            for i in 0..10 {
                at += 100;
                let rtt = if i < 5 { *rtt } else { next };
                c.on_sample(sample(at, rtt, 0, u64::from(c.target_kbps())));
            }
            if n >= 15 {
                sum += c.target_kbps();
            }
        }
        let average = sum / 85;
        assert!(average >= 3_000, "{average} kbps");
    }

    /// The same kind of route, but now it is full and queues the rest.
    #[test]
    fn a_jumpy_route_that_is_full_is_still_seen() {
        let calm = [0, 3, 1, 5, 2, 0, 4];
        let jumpy = [0, 40, 15, 160, 5, 60, 25, 0, 230, 30, 10, 90];
        let wild = [20, 0, 180, 170, 10, 80, 0, 300, 45, 5, 120, 60, 0, 35, 210];
        for (name, jumps) in [("calm", &calm[..]), ("jumpy", &jumpy[..]), ("wild", &wild[..])] {
            for room in [1_000.0, 2_000.0, 6_000.0] {
                let mut c = Controller::new(Limits::for_session(15_000));
                let (mut queue_ms, mut worst, mut sum) = (0.0f64, 0.0f64, 0.0);
                for i in 1..=1_800u64 {
                    let kbps = f64::from(c.target_kbps());
                    queue_ms = (queue_ms + 100.0 * kbps / room - 100.0).max(0.0);
                    // A new reply each half second.
                    let jump = jumps[(i / 5) as usize % jumps.len()];
                    c.on_sample(sample(i * 100, 200 + jump + queue_ms as u32, 0, kbps as u64));
                    if i > 300 {
                        worst = worst.max(queue_ms);
                        sum += kbps;
                    }
                }
                let used = sum / 1_500.0 / room;
                println!("{name} {room}: {used:.2} used, {worst:.0} ms of queue");
                assert!(worst < 700.0, "{name} {room}: {worst} ms of queue");
                assert!((0.6..1.05).contains(&used), "{name} {room}: {used} used");
            }
        }
    }

    /// A full connection can hold the delay at one steady number, while nothing
    /// gets through and so nobody reports a loss. Waiting costs seconds of picture.
    #[test]
    fn a_steady_high_delay_is_seen_quickly() {
        let mut c = Controller::new(Limits::for_session(15_000));
        for i in 1..=200u64 {
            c.on_sample(sample(
                i * 100,
                58 + (i / 5 % 3) as u32 * 3,
                0,
                u64::from(c.target_kbps()),
            ));
        }
        assert_eq!(c.target_kbps(), 15_000);
        for i in 201..=210u64 {
            c.on_sample(sample(i * 100, 95, 0, u64::from(c.target_kbps())));
        }
        assert!(c.target_kbps() < 15_000, "no reaction after a second");
    }

    /// The connection drops from 40 to 5 Mbps and keeps only a short queue. No
    /// picture arrives whole, so nobody reports a loss: only the delay tells.
    #[test]
    fn a_collapse_without_loss_reports_ends_quickly() {
        let mut c = Controller::new(Limits::for_session(15_000));
        let mut fits_after = None;
        for i in 1..=300u64 {
            let kbps = c.target_kbps();
            let full = i > 200 && kbps > 5_000;
            if i > 200 && !full && fits_after.is_none() {
                fits_after = Some((i - 200) * 100);
            }
            let rtt = if full {
                90 + (i / 5 % 3) as u32
            } else {
                58 + (i / 5 % 3) as u32 * 3
            };
            c.on_sample(sample(i * 100, rtt, 0, u64::from(kbps)));
        }
        let after = fits_after.expect("never fits");
        println!("fits after {after} ms");
        assert!(after <= 2_000, "fits after {after} ms");
    }

    /// The route only got longer, and what we send still fits. That must not
    /// cost much, and must not last.
    #[test]
    fn a_longer_route_costs_little() {
        let mut c = Controller::new(Limits::for_session(15_000));
        let (mut lowest, mut back) = (15_000, 0);
        for i in 1..=600u64 {
            let rtt = if i > 200 { 95 } else { 58 } + (i / 5 % 3) as u32 * 3;
            c.on_sample(sample(i * 100, rtt, 0, u64::from(c.target_kbps())));
            if i > 200 {
                lowest = lowest.min(c.target_kbps());
                if c.target_kbps() < 14_000 {
                    back = (i - 200) * 100;
                }
            }
        }
        println!("longer route: lowest {lowest} kbps, back after {back} ms");
        assert!(lowest >= 1_500 && back <= 20_000, "{lowest} kbps, {back} ms");
    }

    #[test]
    fn a_long_queue_is_a_jam_until_it_is_empty() {
        let mut c = Controller::new(Limits::for_session(15_000));
        let mut at = 0;
        let mut hold = |c: &mut Controller, rtt: u32, n: u32| {
            for i in 0..n {
                at += 100;
                c.on_sample(sample(at, rtt + i % 3, 0, 1_100));
            }
        };
        hold(&mut c, 80, 50);
        assert!(!c.is_jammed());
        hold(&mut c, 4_000, 200);
        assert!(c.is_jammed());
        assert_eq!(c.target_kbps(), MIN_KBPS);
        hold(&mut c, 90, 5);
        assert!(!c.is_jammed());
        // A satellite is always this slow.
        let mut c = Controller::new(Limits::for_session(15_000));
        hold(&mut c, 1_100, 100);
        assert!(!c.is_jammed());
    }

    #[test]
    fn a_still_page_never_raises_the_bitrate() {
        let mut c = Controller::new(Limits::for_session(20_000));
        for i in 1..=600 {
            assert_eq!(c.on_sample(sample(i * 100, 40, 0, 300)), None);
        }
    }

    #[test]
    fn a_new_route_starts_carefully() {
        let mut c = Controller::new(Limits::for_session(20_000));
        for i in 1..=300 {
            c.on_sample(sample(i * 100, 8, 0, u64::from(c.target_kbps())));
        }
        assert_eq!(c.target_kbps(), 20_000);
        let d = c.route_changed(30_100).unwrap();
        assert_eq!((d.kbps, d.reason), (6_000, Reason::Route));
        // The relay's higher delay is the new normal, not congestion.
        for i in 302..=330 {
            let d = c.on_sample(sample(i * 100, 70, 0, u64::from(c.target_kbps())));
            assert!(d.is_none_or(|d| d.reason == Reason::Room));
        }
    }
}
