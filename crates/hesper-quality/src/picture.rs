//! How many frames, and how large, a bitrate can carry (specification 6.5).
//!
//! At a low bitrate, 60 full frames a second leave too little for each one and
//! text turns to blocks. Hesper gives up frames first, because that costs
//! nothing to undo. A smaller picture is the last step: the encoder must start
//! again for it, and small text gets softer.

/// Never go below this, unless the stream itself is slower.
const LOWEST_FPS: u32 = 30;
/// The very last step. Every frame costs a few whole packets, however small it
/// is, so on the worst connections only fewer frames save anything.
const LAST_FPS: u32 = 15;
/// While everything is stuck in a queue, only enough to see that it lives.
const JAMMED_FPS: u32 = 5;
/// Sending this much more than asked means that the frames themselves, with
/// their padding and repair data, are what costs.
const TOO_MANY_FRAMES: f64 = 1.5;
/// Above this bitrate, padding is only a small part of what is sent.
const PADDING_MATTERS_KBPS: u32 = 700;
/// Never make the picture smaller than this.
const LOWEST_HEIGHT: u32 = 360;
/// Parts of the full width and height. 1080p becomes 720p, then 540p.
const SMALLER: [(u32, u32); 2] = [(2, 3), (1, 2)];
/// How long frames may have too few bits before the next step down.
const SHORT_FOR_MS: u64 = 1_000;
/// The room must last before a step back up, or the picture would flicker.
const ROOM_FOR_MS: u64 = 5_000;
/// The same two for a change of size, which the user can see.
const SHORT_FOR_SIZE_MS: u64 = 2_000;
const ROOM_FOR_SIZE_MS: u64 = 8_000;
/// A size that failed again this soon is not tried again so quickly.
const FAILED_SOON_MS: u64 = 30_000;
const MOST_PATIENCE: u64 = 8;
const ROOM: f64 = 1.4;
/// A simple moving picture leaves bitrate unused, so it is clear already.
/// Below the first share it is standing still, which proves nothing.
const MOVING: f64 = 0.10;
const LIGHT: f64 = 0.80;
/// Every stream starts low and climbs. That is not a weak connection.
const START_MS: u64 = 8_000;

/// What to send now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

impl Picture {
    fn pixels_per_second(self) -> f64 {
        f64::from(self.width) * f64::from(self.height) * f64::from(self.fps)
    }

    fn same_size(self, other: Self) -> bool {
        (self.width, self.height) == (other.width, other.height)
    }
}

/// What may be given up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allowed {
    pub fewer_frames: bool,
    pub smaller: bool,
}

#[derive(Debug, Clone)]
pub struct PictureControl {
    full: Picture,
    allowed: Allowed,
    /// Pictures to choose from, best first.
    steps: Vec<Picture>,
    now: usize,
    /// Bits a pixel needs before text stays readable in motion.
    bits: f64,
    /// When the stream started, and with what bitrate.
    start: Option<(u64, u32)>,
    short_since: Option<u64>,
    room_since: Option<u64>,
    grew_at: Option<u64>,
    patience: u64,
}

impl PictureControl {
    /// `codec`: 0 H.264, 1 HEVC, 2 AV1.
    pub fn new(width: u32, height: u32, fps: u32, codec: u32) -> Self {
        let full = Picture {
            width: width.max(1),
            height: height.max(1),
            fps: fps.max(1),
        };
        Self {
            full,
            allowed: Allowed {
                fewer_frames: false,
                smaller: false,
            },
            steps: vec![full],
            now: 0,
            bits: match codec {
                0 => 0.045,
                1 => 0.030,
                _ => 0.025,
            },
            start: None,
            short_since: None,
            room_since: None,
            grew_at: None,
            patience: 1,
        }
    }

    pub fn full(&self) -> Picture {
        self.full
    }

    pub fn picture(&self) -> Picture {
        self.steps[self.now]
    }

    /// The picture for a connection where everything waits in a long queue. The
    /// size stays, because a change needs a large fresh picture.
    pub fn jammed(&self) -> Picture {
        let now = self.picture();
        Picture {
            fps: now.fps.min(JAMMED_FPS),
            ..now
        }
    }

    /// Say what may be given up. Starts again from the full picture when that
    /// changed.
    pub fn allow(&mut self, allowed: Allowed) {
        if allowed == self.allowed {
            return;
        }
        self.allowed = allowed;
        self.now = 0;
        self.short_since = None;
        self.room_since = None;
        self.steps = vec![self.full];
        if allowed.fewer_frames {
            // Whole steps keep motion even.
            let slower = (2..=8).filter(|d| self.full.fps.is_multiple_of(*d));
            let rates = slower.map(|d| self.full.fps / d).filter(|f| *f >= LOWEST_FPS);
            self.steps.extend(rates.map(|fps| Picture { fps, ..self.full }));
        }
        if allowed.smaller {
            let fps = self.picture_at_the_end().fps;
            let sizes = SMALLER.map(|(part, of)| Picture {
                // Encoders work in blocks of 8 or 16.
                width: self.full.width * part / of / 8 * 8,
                height: self.full.height * part / of / 2 * 2,
                fps,
            });
            self.steps
                .extend(sizes.into_iter().filter(|p| p.height >= LOWEST_HEIGHT));
            let last = self.picture_at_the_end();
            if allowed.fewer_frames && last.fps >= 2 * LAST_FPS && !last.same_size(self.full) {
                self.steps.push(Picture {
                    fps: last.fps / (last.fps / LAST_FPS),
                    ..last
                });
            }
        }
    }

    fn picture_at_the_end(&self) -> Picture {
        self.steps.last().copied().unwrap_or(self.full)
    }

    /// Follow the bitrate and what the picture really used of it. Returns the
    /// picture to send now.
    pub fn follow(&mut self, at_ms: u64, kbps: u32, sent_kbps: u32) -> Picture {
        let has = f64::from(kbps) * 1000.0;
        let used = f64::from(sent_kbps) / f64::from(kbps.max(1));
        let moving = used >= MOVING;
        let light = moving && used <= LIGHT;
        let (started, first) = *self.start.get_or_insert((at_ms, kbps));
        let climbing = kbps >= first && at_ms < started.saturating_add(START_MS);

        let now = self.picture();
        let worse = self.steps.get(self.now + 1).copied();
        // Straight to the best picture with clear room, not step by step.
        let fits = |p: &Picture| has >= self.bits * p.pixels_per_second() * ROOM;
        let up = self.steps[..self.now].iter().position(fits).or(self.now.checked_sub(1));
        let better = up.map(|i| self.steps[i]);

        let frames_cost =
            kbps <= PADDING_MATTERS_KBPS && used > TOO_MANY_FRAMES && worse.is_some_and(|p| p.same_size(now));
        let few_bits = has < self.bits * now.pixels_per_second();
        let short = worse.is_some() && !climbing && !light && (few_bits || frames_cost);
        let room = better.is_some_and(|p| {
            // More of the same costs at most as much per pixel, so it still fits.
            let grown = used * p.pixels_per_second() / now.pixels_per_second();
            (moving && grown <= LIGHT * 0.9) || fits(&p)
        });
        let resizes = |p: Option<Picture>| p.is_some_and(|p| !p.same_size(now));
        let short_for = if resizes(worse) {
            SHORT_FOR_SIZE_MS
        } else {
            SHORT_FOR_MS
        };
        let room_for = if resizes(better) {
            ROOM_FOR_SIZE_MS * self.patience
        } else {
            ROOM_FOR_MS
        };

        if held(&mut self.short_since, short, at_ms, short_for) {
            if resizes(worse) {
                let soon = self.grew_at.is_some_and(|t| at_ms < t.saturating_add(FAILED_SOON_MS));
                self.patience = if soon {
                    (self.patience * 2).min(MOST_PATIENCE)
                } else {
                    1
                };
            }
            self.now += 1;
        } else if held(&mut self.room_since, room, at_ms, room_for) {
            if resizes(better) {
                self.grew_at = Some(at_ms);
            }
            self.now = up.unwrap_or(0);
        }
        self.picture()
    }
}

/// True once `on` has lasted `ms`. Then it starts again.
fn held(since: &mut Option<u64>, on: bool, now: u64, ms: u64) -> bool {
    if !on {
        *since = None;
        return false;
    }
    let start = *since.get_or_insert(now);
    let done = now.saturating_sub(start) >= ms;
    if done {
        *since = None;
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAMES: Allowed = Allowed {
        fewer_frames: true,
        smaller: false,
    };
    const BOTH: Allowed = Allowed {
        fewer_frames: true,
        smaller: true,
    };
    const SIZE: Allowed = Allowed {
        fewer_frames: false,
        smaller: true,
    };

    fn control(width: u32, height: u32, fps: u32, codec: u32, allowed: Allowed) -> PictureControl {
        let mut c = PictureControl::new(width, height, fps, codec);
        c.allow(allowed);
        c
    }

    /// Feed one bitrate for a while, ten times a second.
    fn hold(c: &mut PictureControl, at: &mut u64, seconds: u64, kbps: u32) -> (u32, u32) {
        for _ in 0..seconds * 10 {
            *at += 100;
            c.follow(*at, kbps, kbps);
        }
        (c.picture().height, c.picture().fps)
    }

    #[test]
    fn a_weak_connection_gets_fewer_and_better_frames() {
        let (mut c, mut at) = (control(1920, 1080, 60, 1, FRAMES), 0);
        assert_eq!(hold(&mut c, &mut at, 10, 8_000), (1080, 60));
        assert_eq!(hold(&mut c, &mut at, 2, 2_500), (1080, 30));
        // A little more room is not enough, and one good moment neither.
        assert_eq!(hold(&mut c, &mut at, 30, 4_500), (1080, 30));
        assert_eq!(hold(&mut c, &mut at, 3, 9_000), (1080, 30));
        assert_eq!(hold(&mut c, &mut at, 1, 4_500), (1080, 30));
        assert_eq!(hold(&mut c, &mut at, 6, 9_000), (1080, 60));
    }

    #[test]
    fn a_very_weak_one_also_gets_a_smaller_picture() {
        let (mut c, mut at) = (control(1920, 1080, 60, 0, BOTH), 0);
        assert_eq!(hold(&mut c, &mut at, 10, 15_000), (1080, 60));
        assert_eq!(hold(&mut c, &mut at, 10, 3_500), (1080, 30));
        assert_eq!(hold(&mut c, &mut at, 10, 1_800), (720, 30));
        assert_eq!(c.picture().width, 1280);
        assert_eq!(hold(&mut c, &mut at, 10, 1_000), (540, 30));
        assert_eq!(hold(&mut c, &mut at, 5, 500), (540, 15));
        // Size comes back first, in one step. Frames come last.
        assert_eq!(hold(&mut c, &mut at, 9, 4_500), (1080, 30));
        assert_eq!(hold(&mut c, &mut at, 6, 15_000), (1080, 60));
    }

    #[test]
    fn games_keep_every_frame() {
        let (mut c, mut at) = (control(1920, 1080, 60, 0, SIZE), 0);
        assert_eq!(hold(&mut c, &mut at, 20, 1_000), (540, 60));
        assert_eq!(hold(&mut c, &mut at, 40, 15_000), (1080, 60));
    }

    #[test]
    fn a_size_that_keeps_failing_is_tried_less_often() {
        let (mut c, mut at) = (control(1920, 1080, 30, 0, BOTH), 0);
        let mut changes = 0;
        let mut last = c.picture();
        // Room for 1080p exactly until 1080p is used.
        for _ in 0..3_000 {
            at += 100;
            let kbps = if last.height == 1080 { 2_000 } else { 4_500 };
            let next = c.follow(at, kbps, kbps);
            changes += u32::from(next != last);
            last = next;
        }
        assert!(changes <= 14, "{changes} changes in 5 minutes");
    }

    #[test]
    fn a_climbing_start_is_not_weak_but_a_falling_one_is() {
        let (mut c, mut at) = (control(2560, 1600, 60, 1, BOTH), 0);
        assert_eq!(hold(&mut c, &mut at, 7, 6_000), (1600, 60));
        assert_eq!(hold(&mut c, &mut at, 5, 9_000), (1600, 60));
        let (mut c, mut at) = (control(2560, 1600, 60, 1, BOTH), 0);
        assert_eq!(hold(&mut c, &mut at, 1, 6_000), (1600, 60));
        assert_eq!(hold(&mut c, &mut at, 2, 5_000), (1600, 30));
    }

    #[test]
    fn a_short_dip_changes_nothing() {
        let (mut c, mut at) = (control(1920, 1080, 60, 1, BOTH), 0);
        for _ in 0..20 {
            at += 500;
            assert_eq!(c.follow(at, 1_000, 1_000), c.full());
            at += 200;
            assert_eq!(c.follow(at, 8_000, 8_000), c.full());
        }
    }

    #[test]
    fn a_simple_picture_gets_its_frames_back() {
        let (mut c, mut at) = (control(1920, 1080, 60, 0, FRAMES), 0);
        assert_eq!(hold(&mut c, &mut at, 12, 4_000), (1080, 30));
        let mut use_only = |sent: u32, seconds: u64| {
            for _ in 0..seconds * 10 {
                at += 100;
                c.follow(at, 4_000, sent);
            }
            c.picture().fps
        };
        // Standing still proves nothing, and twice 2 Mbps would not fit.
        assert_eq!(use_only(100, 20), 30);
        assert_eq!(use_only(2_000, 20), 30);
        assert_eq!(use_only(1_200, 6), 60);
        // It stays, although every frame now costs the same again.
        assert_eq!(use_only(2_400, 20), 60);
        assert_eq!(use_only(3_900, 2), 30);
    }

    #[test]
    fn steps_are_whole_and_never_too_small() {
        for (fps, steps) in [
            (60, vec![60, 30]),
            (120, vec![120, 60, 40, 30]),
            (144, vec![144, 72, 48, 36]),
            (30, vec![30]),
            (24, vec![24]),
            (0, vec![1]),
        ] {
            let c = control(1920, 1080, fps, 1, FRAMES);
            assert_eq!(c.steps.iter().map(|p| p.fps).collect::<Vec<_>>(), steps, "{fps}");
        }
        for (w, h, sizes) in [
            (1920, 1080, vec![(1920, 1080), (1280, 720), (960, 540)]),
            (2560, 1600, vec![(2560, 1600), (1704, 1066), (1280, 800)]),
            (1280, 720, vec![(1280, 720), (848, 480), (640, 360)]),
            (640, 480, vec![(640, 480)]),
            (0, 0, vec![(1, 1)]),
        ] {
            let mut c = control(w, h, 30, 1, BOTH);
            c.steps.retain(|p| p.fps >= 30);
            assert_eq!(c.steps.iter().map(|p| (p.width, p.height)).collect::<Vec<_>>(), sizes);
        }
    }

    #[test]
    fn changing_what_is_allowed_starts_from_the_full_picture() {
        let (mut c, mut at) = (control(1920, 1080, 60, 0, BOTH), 0);
        assert_eq!(hold(&mut c, &mut at, 20, 800), (540, 30));
        c.allow(BOTH);
        assert_eq!(c.picture().height, 540);
        c.allow(FRAMES);
        assert_eq!(c.picture(), c.full());
    }
}
