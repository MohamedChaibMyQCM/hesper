//! How many frames a second a bitrate can carry (specification 6.5).
//!
//! At a low bitrate, 60 frames a second leave too little for each one and text
//! turns to blocks. Fewer frames with more detail are easier to use.

/// Never go below this, unless the stream itself is slower.
const LOWEST_FPS: u32 = 30;
/// How long frames may be too small before some are left out.
const SHORT_FOR_MS: u64 = 1_000;
/// The room must last before frames come back, or the rate would flicker.
const ROOM_FOR_MS: u64 = 5_000;
const ROOM: f64 = 1.4;
/// A simple moving picture leaves bitrate unused, so it is clear already.
/// Below the first share it is standing still, which proves nothing.
const MOVING: f64 = 0.10;
const LIGHT: f64 = 0.80;
/// Every stream starts low and climbs. That is not a weak connection.
const START_MS: u64 = 8_000;

#[derive(Debug, Clone)]
pub struct FrameRate {
    /// Rates to choose from, highest first. Whole steps keep motion even.
    steps: Vec<u32>,
    now: usize,
    /// Bits a frame needs before text stays readable in motion.
    bits: f64,
    /// When the stream started, and with what bitrate.
    start: Option<(u64, u32)>,
    short_since: Option<u64>,
    room_since: Option<u64>,
}

impl FrameRate {
    /// `codec`: 0 H.264, 1 HEVC, 2 AV1.
    pub fn new(width: u32, height: u32, fps: u32, codec: u32) -> Self {
        let fps = fps.max(1);
        let per_pixel = match codec {
            0 => 0.045,
            1 => 0.030,
            _ => 0.025,
        };
        let slower = (2..=8).filter(|d| fps.is_multiple_of(*d)).map(|d| fps / d);
        let mut steps = vec![fps];
        steps.extend(slower.filter(|f| *f >= LOWEST_FPS));
        Self {
            steps,
            now: 0,
            bits: f64::from(width.max(1)) * f64::from(height.max(1)) * per_pixel,
            start: None,
            short_since: None,
            room_since: None,
        }
    }

    pub fn fps(&self) -> u32 {
        self.steps[self.now]
    }

    /// Follow the bitrate and what the picture really used of it. Returns the
    /// rate to use now.
    pub fn follow(&mut self, at_ms: u64, kbps: u32, sent_kbps: u32) -> u32 {
        let has = f64::from(kbps) * 1000.0;
        let used = f64::from(sent_kbps) / f64::from(kbps.max(1));
        let moving = used >= MOVING;
        let light = moving && used <= LIGHT;
        let (started, first) = *self.start.get_or_insert((at_ms, kbps));
        let climbing = kbps >= first && at_ms < started.saturating_add(START_MS);
        let short = !climbing && !light && self.now + 1 < self.steps.len() && has < self.bits * f64::from(self.fps());
        let room = self.now > 0 && {
            let faster = f64::from(self.steps[self.now - 1]);
            // Each frame costs at most what it costs now, so this still fits.
            let still_light = moving && used * faster / f64::from(self.fps()) <= LIGHT * 0.9;
            still_light || has >= self.bits * faster * ROOM
        };
        if held(&mut self.short_since, short, at_ms, SHORT_FOR_MS) {
            self.now += 1;
        } else if held(&mut self.room_since, room, at_ms, ROOM_FOR_MS) {
            self.now -= 1;
        }
        self.fps()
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

    /// Feed one bitrate for a while, ten times a second.
    fn hold(f: &mut FrameRate, at: &mut u64, seconds: u64, kbps: u32) -> u32 {
        for _ in 0..seconds * 10 {
            *at += 100;
            f.follow(*at, kbps, kbps);
        }
        f.fps()
    }

    #[test]
    fn a_weak_connection_gets_fewer_and_better_frames() {
        let (mut f, mut at) = (FrameRate::new(1920, 1080, 60, 1), 0);
        assert_eq!(hold(&mut f, &mut at, 10, 8_000), 60);
        assert_eq!(hold(&mut f, &mut at, 2, 2_500), 30);
        // A little more room is not enough, and one good moment neither.
        assert_eq!(hold(&mut f, &mut at, 30, 4_500), 30);
        assert_eq!(hold(&mut f, &mut at, 3, 9_000), 30);
        assert_eq!(hold(&mut f, &mut at, 1, 4_500), 30);
        assert_eq!(hold(&mut f, &mut at, 6, 9_000), 60);
    }

    #[test]
    fn a_climbing_start_is_not_weak_but_a_falling_one_is() {
        let (mut f, mut at) = (FrameRate::new(2560, 1600, 60, 1), 0);
        assert_eq!(hold(&mut f, &mut at, 7, 6_000), 60);
        assert_eq!(hold(&mut f, &mut at, 5, 9_000), 60);
        let (mut f, mut at) = (FrameRate::new(2560, 1600, 60, 1), 0);
        assert_eq!(hold(&mut f, &mut at, 1, 6_000), 60);
        assert_eq!(hold(&mut f, &mut at, 2, 5_000), 30);
    }

    #[test]
    fn a_short_dip_changes_nothing() {
        let (mut f, mut at) = (FrameRate::new(1920, 1080, 60, 1), 0);
        for _ in 0..20 {
            at += 500;
            assert_eq!(f.follow(at, 2_000, 2_000), 60);
            at += 200;
            assert_eq!(f.follow(at, 8_000, 8_000), 60);
        }
    }

    #[test]
    fn a_simple_picture_gets_its_frames_back() {
        let (mut f, mut at) = (FrameRate::new(1920, 1080, 60, 0), 0);
        assert_eq!(hold(&mut f, &mut at, 12, 4_000), 30);
        let mut use_only = |sent: u32, seconds: u64| {
            for _ in 0..seconds * 10 {
                at += 100;
                f.follow(at, 4_000, sent);
            }
            f.fps()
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
    fn steps_are_whole_and_never_too_slow() {
        for (fps, steps) in [
            (60, vec![60, 30]),
            (120, vec![120, 60, 40, 30]),
            (144, vec![144, 72, 48, 36]),
            (30, vec![30]),
            (24, vec![24]),
            (0, vec![1]),
        ] {
            assert_eq!(FrameRate::new(1920, 1080, fps, 1).steps, steps, "{fps}");
        }
    }

    #[test]
    fn small_pictures_need_less() {
        let (mut small, mut large) = (FrameRate::new(1280, 720, 60, 1), FrameRate::new(2560, 1600, 60, 1));
        assert_eq!(hold(&mut small, &mut 0, 12, 3_000), 60);
        assert_eq!(hold(&mut large, &mut 0, 12, 3_000), 30);
    }
}
