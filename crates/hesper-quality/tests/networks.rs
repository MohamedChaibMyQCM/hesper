//! Runs the controller against simulated networks, packet by packet.
//! The targets come from section 6.5 of the specification.

use hesper_quality::{Controller, Limits, Sample};

const FPS: u64 = 60;
const PACKET: u64 = 1_250; // bytes
const FEC: f64 = 0.20; // Sunshine's default share of repair packets

/// A connection with one narrow point.
struct Net {
    kbps: Box<dyn Fn(u64) -> f64>,
    base_rtt: u32,
    /// Delay added at some moments, by the route or by one late reply.
    extra_rtt: fn(u64) -> i32,
    /// Queue before packets are dropped, in ms. Small = drops at once.
    queue_ms: f64,
    random_loss: f64,
}

/// Share of the bitrate the picture really needs: 1.0 = video, 0.05 = still.
type Motion = Box<dyn Fn(u64) -> f64>;

trait Policy {
    fn kbps(&self) -> f64;
    fn sample(&mut self, s: Sample);
}
struct Hesper(Controller);
impl Policy for Hesper {
    fn kbps(&self) -> f64 {
        f64::from(self.0.target_kbps())
    }
    fn sample(&mut self, s: Sample) {
        self.0.on_sample(s);
    }
}
struct Fixed(f64);
impl Policy for Fixed {
    fn kbps(&self) -> f64 {
        self.0
    }
    fn sample(&mut self, _: Sample) {}
}
/// Watches only delay: over 100 ms for 2 seconds, then 70%.
struct DelayOnly(f64, u64);
impl Policy for DelayOnly {
    fn kbps(&self) -> f64 {
        self.0
    }
    fn sample(&mut self, s: Sample) {
        if s.rtt_ms <= 100 {
            self.1 = s.at_ms;
        } else if s.at_ms >= self.1 + 2_000 {
            self.0 *= 0.7;
            self.1 = s.at_ms;
        }
    }
}

#[derive(Clone, Copy)]
struct Second {
    lost: f64,
    kbps: f64,
    rtt: u32,
}
struct Run {
    seconds: Vec<Second>,
    /// (time, target) every 100 ms.
    targets: Vec<(u64, f64)>,
}
impl Run {
    fn lost(&self, from: usize, to: usize) -> f64 {
        let s = &self.seconds[from..to];
        s.iter().map(|x| x.lost).sum::<f64>() / s.len() as f64
    }
    /// Picture sent, without repair data.
    fn kbps(&self, from: usize, to: usize) -> f64 {
        let s = &self.seconds[from..to];
        s.iter().map(|x| x.kbps).sum::<f64>() / s.len() as f64
    }
    fn worst_rtt(&self, from: usize, to: usize) -> u32 {
        self.seconds[from..to].iter().map(|x| x.rtt).max().unwrap()
    }
    /// Time from `at` until the target first is at or under `limit`.
    fn time_under(&self, at: u64, limit: f64) -> u64 {
        self.targets
            .iter()
            .find(|(t, k)| *t >= at && *k <= limit)
            .map_or(u64::MAX, |(t, _)| t - at)
    }
}

/// Small repeatable random numbers, so a failure can always be replayed.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn run(net: &Net, motion: &Motion, policy: &mut dyn Policy, secs: u64) -> Run {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut backlog = 0.0f64; // bytes waiting at the narrow point
    let mut out = Run {
        seconds: vec![],
        targets: vec![],
    };
    // Loss reports reach the Host one round trip later.
    let mut reports: std::collections::VecDeque<(u64, u32)> = Default::default();
    let (mut sent, mut bytes) = (0u32, 0u64);
    // The engine asks for the delay again 100 ms after it asked before, once it
    // has the answer. Until then it repeats the last one.
    let (mut asked, mut answer, mut known) = (0u64, None, 0u32);
    let (mut s_sent, mut s_lost, mut s_bytes, mut s_rtt) = (0u32, 0u32, 0u64, 0u32);

    for ms in 0..secs * 1000 {
        let rate = (net.kbps)(ms) / 8.0; // bytes per ms
        backlog = (backlog - rate).max(0.0);

        if ms * FPS / 1000 != (ms + 1) * FPS / 1000 {
            // Real frames vary in size. The engine keeps room for repair data.
            let size = policy.kbps() * (1.0 - FEC) * 125.0 / FPS as f64 * motion(ms) * (0.85 + 0.3 * rng.next());
            let data = ((size / PACKET as f64).ceil() as u64).max(1);
            let repair = ((data as f64 * FEC).ceil() as u64).max(1);
            let mut missing = 0;
            // A frame is spread over about 12 ms, as Sunshine does.
            for _ in 0..data + repair {
                let room = rate * net.queue_ms.max(4.0) + rate * 12.0;
                if backlog + PACKET as f64 > room || rng.next() < net.random_loss {
                    missing += 1;
                } else {
                    backlog += PACKET as f64;
                }
            }
            let queue = (backlog / rate.max(1.0)) as u64;
            sent += 1;
            s_sent += 1;
            bytes += (data + repair) * PACKET;
            s_bytes += data * PACKET;
            if missing > repair {
                s_lost += 1;
                reports.push_back((ms + u64::from(net.base_rtt) + queue, 1));
            }
        }
        if ms % 100 == 99 {
            // The queue always holds part of the current frame; ignore that.
            let queue = (backlog / rate.max(1.0) - 12.0).max(0.0);
            let rtt = (net.base_rtt + queue as u32).saturating_add_signed((net.extra_rtt)(ms));
            s_rtt = s_rtt.max(rtt);
            if let Some((_, rtt)) = answer.filter(|(at, _)| *at <= ms) {
                known = rtt;
                answer = None;
            }
            if answer.is_none() && ms >= asked + 100 {
                asked = ms;
                answer = Some((ms + u64::from(rtt), rtt));
            }
            let mut lost = 0;
            while reports.front().is_some_and(|(t, _)| *t <= ms) {
                lost += reports.pop_front().unwrap().1;
            }
            // After a loss a real Client waits for a fresh picture, and says
            // nothing about the frames in between.
            lost = lost.min(2);
            policy.sample(Sample {
                at_ms: ms + 1,
                rtt_ms: known,
                frames_sent: sent,
                frames_lost: lost,
                bytes_sent: bytes,
                silent_ms: 0,
            });
            (sent, bytes) = (0, 0);
            out.targets.push((ms + 1, policy.kbps()));
        }
        if ms % 1000 == 999 {
            out.seconds.push(Second {
                lost: f64::from(s_lost) / f64::from(s_sent.max(1)),
                kbps: s_bytes as f64 * 8.0 / 1000.0,
                rtt: s_rtt,
            });
            (s_sent, s_lost, s_bytes, s_rtt) = (0, 0, 0, 0);
        }
    }
    out
}

fn hesper(max: u32) -> Hesper {
    Hesper(Controller::new(Limits::for_session(max)))
}
fn video() -> Motion {
    Box::new(|_| 1.0)
}
fn steady(kbps: f64, queue_ms: f64, rtt: u32) -> Net {
    Net {
        kbps: Box::new(move |_| kbps),
        base_rtt: rtt,
        extra_rtt: |_| 0,
        queue_ms,
        random_loss: 0.0,
    }
}
/// 20 Mbps, then 10 from second 20, then 20 again from second 40.
fn halving(queue_ms: f64) -> Net {
    Net {
        kbps: Box::new(|ms| {
            if (20_000..40_000).contains(&ms) {
                10_000.0
            } else {
                20_000.0
            }
        }),
        base_rtt: 70,
        extra_rtt: |_| 0,
        queue_ms,
        random_loss: 0.0,
    }
}

fn show(name: &str, r: &Run) {
    let line: Vec<String> = r
        .seconds
        .iter()
        .step_by(5)
        .map(|s| format!("{:.1}M/{:.0}%/{}ms", s.kbps / 1000.0, s.lost * 100.0, s.rtt))
        .collect();
    println!("{name:<28} {}", line.join("  "));
}

/// The test of 26 December 2026: a route that drops the excess while delay
/// stays flat. Fixed and delay-only control must fail here, as they did for real.
#[test]
fn mobile_relay_that_drops_the_excess() {
    let net = steady(8_000.0, 0.0, 70);
    let fixed = run(&net, &video(), &mut Fixed(15_000.0), 60);
    let delay = run(&net, &video(), &mut DelayOnly(15_000.0, 0), 60);
    let ours = run(&net, &video(), &mut hesper(20_000), 60);
    show("drop: fixed 15M", &fixed);
    show("drop: delay only", &delay);
    show("drop: hesper", &ours);
    assert!(
        fixed.lost(5, 60) > 0.40,
        "the simulation should be as bad as the real test"
    );
    assert!(delay.lost(5, 60) > 0.40);
    assert!(ours.lost(10, 60) < 0.01, "lost {}", ours.lost(10, 60));
    assert!(ours.kbps(10, 60) > 8_000.0 * 0.55, "used {}", ours.kbps(10, 60));
}

#[test]
fn router_that_queues() {
    let net = steady(8_000.0, 300.0, 40);
    let fixed = run(&net, &video(), &mut Fixed(15_000.0), 60);
    let ours = run(&net, &video(), &mut hesper(20_000), 60);
    show("queue: fixed 15M", &fixed);
    show("queue: hesper", &ours);
    assert!(ours.lost(10, 60) < 0.01, "lost {}", ours.lost(10, 60));
    assert!(ours.worst_rtt(10, 60) < 160, "rtt {}", ours.worst_rtt(10, 60));
    assert!(ours.kbps(10, 60) > 8_000.0 * 0.55, "used {}", ours.kbps(10, 60));
}

#[test]
fn bandwidth_halves_then_returns() {
    for (name, queue) in [("halving, drops", 0.0), ("halving, queues", 200.0)] {
        let r = run(&halving(queue), &video(), &mut hesper(20_000), 80);
        show(name, &r);
        // The target includes repair data.
        let t = r.time_under(20_000, 10_000.0);
        assert!(t <= 1_000, "{name}: took {t} ms");
        assert!(r.lost(23, 40) < 0.01, "{name}: lost {}", r.lost(23, 40));
        let before = r.kbps(15, 20);
        assert!(
            r.kbps(57, 62) > before * 0.8,
            "{name}: {} then {}",
            before,
            r.kbps(57, 62)
        );
    }
}

#[test]
fn still_page_then_video() {
    let motion: Motion = Box::new(|ms| if ms < 20_000 { 0.05 } else { 1.0 });
    let r = run(&steady(8_000.0, 0.0, 70), &motion, &mut hesper(20_000), 50);
    show("still then video", &r);
    assert!(r.lost(0, 20) < 0.001);
    assert!(r.lost(22, 50) < 0.01, "lost {}", r.lost(22, 50));
}

#[test]
fn good_connection_reaches_full_quality() {
    let r = run(&steady(200_000.0, 50.0, 7), &video(), &mut hesper(20_000), 40);
    show("home wi-fi", &r);
    assert!(r.kbps(20, 40) > 19_000.0 * (1.0 - FEC), "used {}", r.kbps(20, 40));
    assert!(r.lost(0, 40) < 0.001);
}

/// A weak radio link loses packets whatever we send. The picture must not be
/// pushed down to the minimum for nothing.
#[test]
fn weak_radio_link_is_not_congestion() {
    let mut net = steady(100_000.0, 50.0, 20);
    net.random_loss = 0.04;
    let r = run(&net, &video(), &mut hesper(20_000), 90);
    show("4% random loss", &r);
    assert!(r.kbps(30, 90) > 5_000.0, "used {}", r.kbps(30, 90));
}

#[test]
fn very_poor_connection_stays_usable() {
    let r = run(&steady(2_500.0, 100.0, 120), &video(), &mut hesper(20_000), 60);
    show("2.5 Mbps", &r);
    assert!(r.lost(15, 60) < 0.02, "lost {}", r.lost(15, 60));
}

/// Seen in a real stream: one reply came very late, and that number
/// was used again and again. The connection itself had plenty of room.
#[test]
fn one_very_late_reply_is_not_a_weak_connection() {
    let mut net = steady(40_000.0, 50.0, 60);
    net.extra_rtt = |ms| if ms / 100 == 300 { 2_000 } else { 0 };
    let r = run(&net, &video(), &mut hesper(15_000), 50);
    show("one late reply", &r);
    assert!(r.kbps(30, 34) > 5_000.0, "used {}", r.kbps(30, 34));
    assert!(r.kbps(40, 50) > 12_000.0, "used {}", r.kbps(40, 50));
}

/// Two answers that arrive together can look like one that was very fast.
#[test]
fn one_wrong_low_delay_changes_nothing() {
    let mut net = steady(40_000.0, 50.0, 60);
    net.extra_rtt = |ms| match ms / 100 {
        300 | 301 => -31,
        n => [4, 3, 4, 3, -3][n as usize % 5],
    };
    let r = run(&net, &video(), &mut hesper(15_000), 60);
    show("one wrong low delay", &r);
    assert!(r.kbps(30, 60) > 14_000.0 * (1.0 - FEC), "used {}", r.kbps(30, 60));
}

/// A phone that changes masts gets a longer route for good.
#[test]
fn a_longer_route_is_not_a_weak_connection() {
    let mut net = steady(40_000.0, 50.0, 50);
    net.extra_rtt = |ms| if ms > 30_000 { 90 } else { 0 };
    let r = run(&net, &video(), &mut hesper(15_000), 60);
    show("longer route", &r);
    assert!(r.kbps(30, 40) > 4_000.0, "used {}", r.kbps(30, 40));
    assert!(r.kbps(45, 60) > 12_000.0, "used {}", r.kbps(45, 60));
}

/// Leaving home Wi-Fi: suddenly an eighth of the room, and the excess is dropped.
#[test]
fn a_sudden_drop_is_followed_within_a_second() {
    let mut net = steady(40_000.0, 0.0, 60);
    net.kbps = Box::new(|ms| if ms < 30_000 { 40_000.0 } else { 5_000.0 });
    let r = run(&net, &video(), &mut hesper(15_000), 60);
    show("sudden drop", &r);
    let t = r.time_under(30_000, 4_200.0);
    println!("under the new limit after {t} ms");
    assert!(t <= 1_100, "took {t} ms");
    assert!(r.lost(32, 60) < 0.02, "lost {}", r.lost(32, 60));
    assert!(r.kbps(40, 60) > 2_700.0, "used {}", r.kbps(40, 60));
}

/// Asking for more room at a known limit loses a few frames. That is not a drop.
#[test]
fn testing_a_known_limit_costs_little() {
    let r = run(&steady(1_600.0, 0.0, 60), &video(), &mut hesper(15_000), 120);
    show("1.6 Mbps", &r);
    let low = r.targets.iter().filter(|(t, _)| *t > 40_000).map(|(_, k)| *k);
    let low = low.fold(f64::MAX, f64::min);
    println!("lowest {low}");
    assert!(low > 700.0, "fell to {low}");
}

/// Mobile data on 26 December 2026: the delay jumped for a second and nothing
/// was lost, but the bitrate needed more than 20 seconds to come back.
#[test]
fn a_passing_jam_is_soon_forgotten() {
    let mut net = steady(9_000.0, 400.0, 75);
    net.extra_rtt = |ms| match ms {
        30_000..30_400 => 250,
        30_400..31_400 => 600,
        _ => 0,
    };
    let r = run(&net, &video(), &mut hesper(15_000), 60);
    show("passing jam", &r);
    let average = |from: u64, to: u64| {
        let some = r.targets.iter().filter(|(t, _)| (from..to).contains(t));
        some.clone().map(|(_, k)| *k).sum::<f64>() / some.count() as f64
    };
    let (before, after) = (average(29_000, 30_000), average(30_000, 40_000));
    // It was 44% before Hesper remembered the bitrate from before the jam.
    assert!(after > before * 0.6, "{before} then {after}");
}
