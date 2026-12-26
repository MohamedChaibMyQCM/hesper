//! Follows every stream and decides its bitrate.
//!
//! No pipes, clocks or windows in here: messages go in, commands come out.

use crate::apps::{self, Apps, Wish as AppWish};
use crate::clips::Clips;
use crate::devices::{self, Desk, Wish};
use hesper_config::{Event, Kind, Settings, Store};
use hesper_engine::{codec_name, Command, Message, Sample};
use hesper_network::{Network, Path, Status};
use hesper_quality::{Allowed, Controller, Limits, Picture, PictureControl, JAMMED_KBPS};
use hesper_session::{Session, State};
use hesper_telemetry::{advise, Advice, Live, Meter, Totals};
use serde::Serialize;
use std::collections::VecDeque;

/// A stream that says nothing for this long has ended.
const GONE_MS: u64 = 2_000;
/// Without a new frame for this long, the connection is interrupted.
const STILL_MS: u64 = 2_000;
/// Shorter streams are not worth a line in the history.
const WORTH_KEEPING_S: u64 = 5;
/// The paired devices as we last saw them.
const PAIRED: &str = "paired-devices";
/// One point a second, for the last two minutes.
const HISTORY: usize = 120;
/// Parts of a copied text sent with each round of the engine, so its figures
/// stay on time.
const CLIPS_A_ROUND: usize = 8;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Point {
    pub target_kbps: u32,
    pub sent_kbps: u32,
    pub loss: f64,
    pub rtt_ms: u32,
}

struct Stream {
    who: String,
    last: Sample,
    controller: Controller,
    picture: PictureControl,
    meter: Meter,
    session: Session,
    path: Path,
    started: u64,
    last_frame_ms: u64,
    points: VecDeque<Point>,
    next_point_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StreamView {
    pub id: u32,
    pub state: State,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Most frames a second sent now, and their size.
    pub now_fps: u32,
    pub now_width: u32,
    pub now_height: u32,
    pub codec: &'static str,
    pub max_kbps: u32,
    pub adjustable: bool,
    pub path: Path,
    pub relay: Option<String>,
    pub seconds: u64,
    pub live: Live,
    pub points: Vec<Point>,
    pub advice: Vec<Advice>,
}

pub struct Brain {
    streams: Vec<Stream>,
    settings: Settings,
    store: Store,
    network: Network,
    engine: Option<String>,
    devices: Desk,
    apps: Apps,
    clips: Clips,
    screens: Vec<String>,
    screen_now: usize,
    /// Another screen that the person chose, until the engine is told.
    screen_wish: Option<String>,
}

impl Brain {
    pub fn new(store: Store) -> Self {
        Self {
            streams: Vec::new(),
            settings: store.settings(),
            store,
            network: Network {
                status: Status::Off,
                address: None,
                devices: Vec::new(),
            },
            engine: None,
            devices: Desk::default(),
            apps: Apps::default(),
            clips: Clips::default(),
            screens: Vec::new(),
            screen_now: 0,
            screen_wish: None,
        }
    }

    /// The streams that share the clipboard now.
    pub fn sharing(&self) -> Vec<u32> {
        let told = |s: &&Stream| self.settings.share_clipboard && s.last.clipboard == Some(true);
        self.streams.iter().filter(told).map(|s| s.last.id).collect()
    }

    /// The person at this PC copied a text.
    pub fn copied(&mut self, text: &str) {
        let sharing = self.sharing();
        self.clips.copied(text, &sharing);
    }

    /// The last text copied on a device, once.
    pub fn take_received(&mut self) -> Option<String> {
        self.clips.take_received()
    }

    /// The screens that the engine can stream, and which one it does.
    pub fn screens(&self) -> (&[String], usize) {
        (&self.screens, self.screen_now)
    }

    pub fn apps(&self) -> &Apps {
        &self.apps
    }

    pub fn apps_mut(&mut self) -> &mut Apps {
        &mut self.apps
    }

    pub fn choose_screen(&mut self, name: &str) -> Result<(), String> {
        if self.streams.is_empty() {
            return Err("Nothing is streaming now.".into());
        }
        if !self.screens.iter().any(|s| s == name) {
            return Err("That screen is not there any more.".into());
        }
        self.screen_wish = Some(name.to_owned());
        Ok(())
    }

    /// Write something down for later. It must never stop the thing itself.
    pub fn note(&self, at: u64, kind: Kind, who: &str, what: &str) {
        if let Err(e) = self.store.add_event(&Event::new(at, kind, who, what)) {
            eprintln!("What happened could not be written down: {e}");
        }
    }

    pub fn devices(&self) -> &Desk {
        &self.devices
    }

    pub fn devices_mut(&mut self) -> &mut Desk {
        &mut self.devices
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn network(&self) -> &Network {
        &self.network
    }

    /// Version of the engine, while it is connected.
    pub fn engine(&self) -> Option<&str> {
        self.engine.as_deref()
    }

    pub fn set_settings(&mut self, settings: Settings, now: u64) -> Result<(), String> {
        settings.check()?;
        self.store
            .save_settings(&settings)
            .map_err(|e| format!("The settings could not be saved: {e}"))?;
        // The ones that change what a device can reach.
        for (name, before, after) in [
            ("clipboard", self.settings.share_clipboard, settings.share_clipboard),
            ("files", self.settings.share_files, settings.share_files),
        ] {
            if before != after {
                self.note(
                    now,
                    Kind::Setting,
                    "",
                    &format!("{name}-{}", if after { "on" } else { "off" }),
                );
            }
        }
        self.settings = settings;
        for s in &mut self.streams {
            let now = s.controller.target_kbps();
            s.controller = Controller::new(Limits {
                start_kbps: now,
                ..Limits::for_session(cap(&self.settings, s.last.max_kbps))
            });
        }
        Ok(())
    }

    pub fn set_network(&mut self, network: Network) {
        self.network = network;
        for s in &mut self.streams {
            let path = find_path(&self.network, &s.last);
            if path == s.path {
                continue;
            }
            // A path we only just learned about is not a change of route.
            if s.path != Path::Unknown && path != Path::Unknown {
                s.controller.route_changed(s.last.at_ms);
            }
            s.path = path;
        }
    }

    /// Handle one message. `now` is in seconds since 1970.
    pub fn on_message(&mut self, message: Message, now: u64) -> Vec<Command> {
        let stream = match &message {
            Message::Sample(s) => Some((s.id, s.clipboard)),
            _ => None,
        };
        let bitrate = self.follow(message, now);
        // A bitrate that has to wait is simply worked out again.
        let mut commands: Vec<_> = self.devices.next_command().or(bitrate).into_iter().collect();
        commands.extend(self.apps.next_command());
        commands.extend(self.screen_wish.take().map(|name| Command::Screen { name }));
        if let Some((id, clipboard)) = stream {
            let on = self.settings.share_clipboard;
            // Compared with what the device was told, so a lost command is sent again.
            if clipboard.is_some_and(|told| told != on) {
                commands.push(Command::Clipboard { id, on });
            }
            let sharing = self.sharing();
            self.clips.keep(&sharing);
            commands.extend(self.clips.next(CLIPS_A_ROUND));
        }
        commands
    }

    fn follow(&mut self, message: Message, now: u64) -> Option<Command> {
        match message {
            Message::Hello { engine, .. } => {
                self.engine = Some(engine);
                None
            }
            Message::Idle { at_ms } => {
                self.end_silent(at_ms, now);
                None
            }
            Message::Sample(sample) => {
                self.end_silent(sample.at_ms, now);
                self.on_sample(sample, now)
            }
            Message::Waiting { devices } => {
                for d in &devices {
                    if !self.devices.waiting().iter().any(|w| w.id == d.id) {
                        self.note(now, Kind::Asked, &self.who(d), "");
                    }
                }
                self.devices.set_waiting(devices);
                None
            }
            Message::Paired { devices } => {
                self.compare_paired(&devices, now);
                self.devices.set_paired(devices);
                None
            }
            Message::Apps { apps } => {
                self.apps.set(apps);
                None
            }
            Message::Answer(answer) if answer.id == apps::ANSWER => {
                match self.apps.on_answer(&answer) {
                    Some(AppWish::Allow { name, .. }) => self.note(now, Kind::AppAllowed, "", &name),
                    Some(AppWish::Remove { name }) => self.note(now, Kind::AppRemoved, "", &name),
                    None => {}
                }
                None
            }
            Message::Answer(answer) => {
                let (ok, wrong) = (answer.ok, answer.why == "wrong-number");
                // Paired and removed devices are written down from the engine's own list.
                if let Some(asked) = self.devices.on_answer(answer) {
                    let who = self.who(&asked.device);
                    match asked.wish {
                        Wish::Refuse if ok => self.note(now, Kind::Refused, &who, ""),
                        Wish::Pair if wrong => self.note(now, Kind::WrongNumber, &who, ""),
                        _ => {}
                    }
                }
                None
            }
            Message::Clip { id, part } => {
                if self.sharing().contains(&id) {
                    self.clips.on_part(id, &part);
                }
                None
            }
            Message::Screens { names, now } => {
                self.screens = names;
                self.screen_now = now;
                None
            }
            Message::Unknown => None,
        }
    }

    fn who(&self, device: &hesper_engine::Device) -> String {
        match devices::name(device, &self.network) {
            name if name.is_empty() => device.address.map(|a| a.to_canonical().to_string()).unwrap_or_default(),
            name => name,
        }
    }

    /// Compared with the last list we saw, also from before a restart. So a
    /// device that was let in without Hesper's page is noticed too.
    fn compare_paired(&mut self, devices: &[hesper_engine::Device], now: u64) {
        let list: Vec<(String, String)> = devices.iter().map(|d| (d.id.clone(), d.name.clone())).collect();
        let before = self.store.kept::<Vec<(String, String)>>(PAIRED);
        if before.as_ref() == Some(&list) {
            return;
        }
        // The first time, everything would look new.
        if let Some(before) = before {
            for (_, name) in list.iter().filter(|(id, _)| !before.iter().any(|(b, _)| b == id)) {
                self.note(now, Kind::Paired, name, "");
            }
            for (_, name) in before.iter().filter(|(id, _)| !list.iter().any(|(l, _)| l == id)) {
                self.note(now, Kind::Removed, name, "");
            }
        }
        if let Err(e) = self.store.keep(PAIRED, &list) {
            eprintln!("The list of devices could not be saved: {e}");
        }
    }

    pub fn engine_gone(&mut self, now: u64) {
        self.engine = None;
        self.devices = Desk::default();
        self.apps = Apps::default();
        self.clips = Clips::default();
        (self.screens, self.screen_wish) = (Vec::new(), None);
        self.end_silent(u64::MAX, now);
    }

    fn end_silent(&mut self, at_ms: u64, now: u64) {
        let ended: Vec<_> = {
            let gone = |s: &Stream| s.last.at_ms.saturating_add(GONE_MS) < at_ms;
            let (ended, live) = std::mem::take(&mut self.streams).into_iter().partition(gone);
            self.streams = live;
            ended
        };
        for s in ended {
            self.note(now, Kind::StreamEnded, &s.who, &s.meter.seconds().to_string());
            if s.meter.seconds() < WORTH_KEEPING_S || s.last.frames_sent == 0 {
                continue;
            }
            let l = &s.last;
            let summary = s
                .meter
                .summary(s.started, l.width, l.height, l.fps, codec_name(l.codec));
            if let Err(e) = self.store.add_session(&summary) {
                eprintln!("The session could not be saved: {e}");
            }
        }
    }

    fn on_sample(&mut self, sample: Sample, now: u64) -> Option<Command> {
        let cap = cap(&self.settings, sample.max_kbps);
        let index = match self.streams.iter().position(|s| s.last.id == sample.id) {
            Some(i) => i,
            None => {
                let path = find_path(&self.network, &sample);
                let who = sample.peer.map_or(String::new(), |peer| {
                    let known = self.network.device_at(peer).map(|d| d.name.clone());
                    known.unwrap_or_else(|| peer.to_canonical().to_string())
                });
                self.note(now, Kind::StreamBegan, &who, "");
                self.streams.push(Stream::new(sample.clone(), cap, path, now, who));
                self.streams.len() - 1
            }
        };
        let stream = &mut self.streams[index];
        stream.update(sample);

        if !stream.last.adjustable {
            return None;
        }
        let wanted = if self.settings.adaptive && stream.controller.is_jammed() {
            JAMMED_KBPS
        } else if self.settings.adaptive {
            stream.controller.target_kbps()
        } else {
            cap
        };
        let full = stream.picture.full();
        let picture = if self.settings.adaptive {
            stream.picture.allow(Allowed {
                fewer_frames: self.settings.adapt_frames && stream.last.now_fps.is_some(),
                smaller: stream.last.now_width.is_some(),
            });
            let picture = stream
                .picture
                .follow(stream.last.at_ms, wanted, stream.meter.live().sent_kbps);
            // Seconds late is useless for everything, so this ignores the settings.
            if stream.controller.is_jammed() {
                stream.picture.jammed()
            } else {
                picture
            }
        } else {
            full
        };
        let last = &stream.last;
        let fps = last.now_fps.map(|_| picture.fps);
        let (width, height) = match last.now_width {
            Some(_) => (Some(picture.width), Some(picture.height)),
            None => (None, None),
        };
        // Compared with what the encoder really uses, so a lost or late
        // command is simply sent again.
        let same = wanted == last.kbps && fps == last.now_fps && (width, height) == (last.now_width, last.now_height);
        (!same).then_some(Command::Bitrate {
            id: last.id,
            kbps: wanted,
            fps,
            width,
            height,
        })
    }

    pub fn streams(&self) -> Vec<StreamView> {
        self.streams
            .iter()
            .map(|s| {
                let live = s.meter.live();
                StreamView {
                    id: s.last.id,
                    state: s.session.state(),
                    width: s.last.width,
                    height: s.last.height,
                    fps: s.last.fps,
                    now_fps: now(&s.last).fps,
                    now_width: now(&s.last).width,
                    now_height: now(&s.last).height,
                    codec: codec_name(s.last.codec),
                    max_kbps: cap(&self.settings, s.last.max_kbps),
                    adjustable: s.last.adjustable,
                    path: s.path,
                    relay: (s.path == Path::Relay)
                        .then(|| {
                            let peer = s.last.peer?.to_canonical();
                            let device = self.network.devices.iter().find(|d| d.addresses.contains(&peer))?;
                            device.relay.clone()
                        })
                        .flatten(),
                    seconds: s.meter.seconds(),
                    live,
                    points: s.points.iter().copied().collect(),
                    advice: advise(
                        &live,
                        s.path,
                        s.last.adjustable,
                        s.last.max_kbps,
                        (now(&s.last).fps < s.last.fps).then(|| now(&s.last).fps),
                        (now(&s.last).height < s.last.height).then(|| (now(&s.last).width, now(&s.last).height)),
                        s.last.codec == 0,
                    ),
                }
            })
            .collect()
    }
}

fn cap(settings: &Settings, max_kbps: u32) -> u32 {
    match settings.limit_kbps {
        0 => max_kbps,
        limit => limit.min(max_kbps),
    }
}

fn now(s: &Sample) -> Picture {
    Picture {
        width: s.now_width.unwrap_or(s.width),
        height: s.now_height.unwrap_or(s.height),
        fps: s.now_fps.unwrap_or(s.fps),
    }
}

fn find_path(network: &Network, sample: &Sample) -> Path {
    sample.peer.map_or(Path::Unknown, |peer| network.path_to(peer))
}

fn totals(s: &Sample) -> Totals {
    Totals {
        at_ms: s.at_ms,
        rtt_ms: s.rtt_ms,
        kbps: s.kbps,
        frames_sent: s.frames_sent,
        frames_lost: s.frames_lost,
        bytes_sent: s.bytes_sent,
        picture_bytes: s.picture_bytes,
    }
}

impl Stream {
    fn new(first: Sample, cap: u32, path: Path, now: u64, who: String) -> Self {
        let mut session = Session::default();
        // The engine only reports a stream after it found and accepted a
        // paired device, so these steps are already behind us.
        for (state, why) in [
            (State::Discovering, "A device asked for a stream"),
            (State::Authenticating, "The engine checked its pairing"),
            (State::Connecting, "The device is paired"),
            (State::Negotiating, "Settings agreed"),
        ] {
            session
                .go(state, first.at_ms, why)
                .expect("the usual order is always allowed");
        }
        Self {
            who,
            controller: Controller::new(Limits::for_session(cap)),
            picture: PictureControl::new(first.width, first.height, first.fps, first.codec),
            meter: Meter::new(totals(&first)),
            session,
            path,
            started: now,
            last_frame_ms: first.at_ms,
            points: VecDeque::new(),
            next_point_ms: first.at_ms + 1_000,
            last: first,
        }
    }

    fn update(&mut self, s: Sample) {
        let sent = s.frames_sent.saturating_sub(self.last.frames_sent);
        let lost = s.frames_lost.saturating_sub(self.last.frames_lost);
        if sent > 0 {
            self.last_frame_ms = s.at_ms;
        }
        self.follow_state(sent > 0, s.at_ms);
        self.meter.add(totals(&s), self.path);
        self.controller.on_sample(hesper_quality::Sample {
            at_ms: s.at_ms,
            rtt_ms: s.rtt_ms,
            silent_ms: s.silent_ms,
            frames_sent: u32::try_from(sent).unwrap_or(u32::MAX),
            frames_lost: u32::try_from(lost).unwrap_or(u32::MAX),
            bytes_sent: s.bytes_sent.saturating_sub(self.last.bytes_sent),
        });
        self.last = s;
        if self.last.at_ms >= self.next_point_ms {
            self.next_point_ms = self.last.at_ms + 1_000;
            if self.points.len() == HISTORY {
                self.points.pop_front();
            }
            let live = self.meter.live();
            self.points.push_back(Point {
                target_kbps: live.target_kbps,
                sent_kbps: live.sent_kbps,
                loss: live.loss,
                rtt_ms: live.rtt_ms,
            });
        }
    }

    fn follow_state(&mut self, frames: bool, at_ms: u64) {
        let still = at_ms.saturating_sub(self.last_frame_ms) > STILL_MS;
        let steps: &[(State, &str)] = match (self.session.state(), frames) {
            (State::Negotiating, true) => &[(State::Streaming, "The first frame was sent")],
            (State::Reconnecting, true) => &[
                (State::Negotiating, "Frames are moving again"),
                (State::Streaming, "Frames are moving again"),
            ],
            (State::Streaming, false) if still => &[(State::Reconnecting, "No frames were sent")],
            _ => &[],
        };
        for (state, why) in steps {
            // These steps are allowed from the states matched above.
            let _ = self.session.go(*state, at_ms, why);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brain() -> Brain {
        Brain::new(Store::in_memory().unwrap())
    }

    /// A stream over a connection that carries `room` kbps and drops the rest.
    struct Fake {
        s: Sample,
        room: f64,
    }

    impl Fake {
        fn new(id: u32, room: f64) -> Self {
            let s = serde_json::json!({
                "id": id, "at_ms": 0, "width": 1920, "height": 1080, "fps": 60, "codec": 1,
                "max_kbps": 15000, "kbps": 15000, "adjustable": true, "rtt_ms": 70,
                "frames_sent": 0, "frames_lost": 0, "bytes_sent": 0, "peer": "100.64.0.2"
            });
            Self {
                s: serde_json::from_value(s).unwrap(),
                room,
            }
        }
        fn step(&mut self, b: &mut Brain) -> Option<Command> {
            self.s.at_ms += 100;
            self.s.frames_sent += 6;
            self.s.bytes_sent += u64::from(self.s.kbps) * 100 / 8;
            if f64::from(self.s.kbps) > self.room {
                self.s.frames_lost += 4;
            }
            let c = b.on_message(Message::Sample(self.s.clone()), 1_000).into_iter().next();
            if let Some(Command::Bitrate {
                kbps,
                fps,
                width,
                height,
                ..
            }) = c
            {
                self.s.kbps = kbps;
                self.s.now_width = width.or(self.s.now_width);
                self.s.now_height = height.or(self.s.now_height);
                self.s.now_fps = fps.or(self.s.now_fps);
            }
            c
        }
        fn run(&mut self, b: &mut Brain, seconds: u32) {
            for _ in 0..seconds * 10 {
                self.step(b);
            }
        }
    }

    fn network(path: Path) -> Network {
        Network {
            status: Status::Ready,
            address: None,
            devices: vec![hesper_network::Device {
                name: "phone".into(),
                system: "android".into(),
                online: true,
                addresses: vec!["100.64.0.2".parse().unwrap()],
                path,
                relay: (path == Path::Relay).then(|| "mad".into()),
            }],
        }
    }

    #[test]
    fn the_first_answer_is_a_careful_start() {
        let c = Fake::new(1, 50_000.0).step(&mut brain());
        assert_eq!(
            c,
            Some(Command::Bitrate {
                id: 1,
                kbps: 6_000,
                fps: None,
                width: None,
                height: None
            })
        );
    }

    #[test]
    fn it_settles_under_what_the_connection_carries() {
        let (mut b, mut f) = (brain(), Fake::new(1, 4_000.0));
        f.run(&mut b, 30);
        assert!(f.s.kbps <= 4_400, "{}", f.s.kbps);
        assert_eq!(b.streams()[0].state, State::Streaming);
        assert_eq!(b.streams()[0].points.len(), 29);
    }

    #[test]
    fn a_lost_command_is_sent_again() {
        let (mut b, mut f) = (brain(), Fake::new(1, 50_000.0));
        assert!(f.step(&mut b).is_some());
        f.s.kbps = 15_000; // The engine never got it.
        assert!(f.step(&mut b).is_some());
    }

    #[test]
    fn an_encoder_that_cannot_change_is_left_alone() {
        let (mut b, mut f) = (brain(), Fake::new(1, 4_000.0));
        f.s.adjustable = false;
        assert_eq!(f.step(&mut b), None);
        assert!(!b.streams()[0].advice.is_empty());
    }

    #[test]
    fn switched_off_means_the_chosen_bitrate() {
        let (mut b, mut f) = (brain(), Fake::new(1, 50_000.0));
        b.set_settings(
            Settings {
                adaptive: false,
                limit_kbps: 0,
                ..Settings::default()
            },
            0,
        )
        .unwrap();
        assert_eq!(f.step(&mut b), None); // Already at the Client's own value.
    }

    #[test]
    fn a_weak_connection_gets_fewer_frames_unless_switched_off() {
        let (mut b, mut f) = (brain(), Fake::new(1, 2_500.0));
        f.s.now_fps = Some(60);
        f.run(&mut b, 20);
        assert_eq!((f.s.now_fps, b.streams()[0].now_fps), (Some(30), 30));
        assert!(b.streams()[0].advice.iter().any(|a| a.what.contains("30 frames")));
        b.set_settings(
            Settings {
                adapt_frames: false,
                ..Settings::default()
            },
            0,
        )
        .unwrap();
        f.run(&mut b, 1);
        assert_eq!(f.s.now_fps, Some(60));
    }

    #[test]
    fn a_very_weak_connection_gets_a_smaller_picture_if_the_device_can_show_it() {
        let (mut b, mut f) = (brain(), Fake::new(1, 1_300.0));
        f.s.now_fps = Some(60);
        f.run(&mut b, 30);
        assert_eq!((f.s.now_width, f.s.now_fps), (None, Some(30)));

        let (mut b, mut f) = (brain(), Fake::new(1, 1_300.0));
        (f.s.now_fps, f.s.now_width, f.s.now_height) = (Some(60), Some(1920), Some(1080));
        f.run(&mut b, 30);
        assert_eq!((f.s.now_width, f.s.now_height), (Some(1280), Some(720)));
        assert_eq!((b.streams()[0].height, b.streams()[0].now_height), (1080, 720));
        assert!(b.streams()[0].advice.iter().any(|a| a.what.contains("1280 x 720")));
        f.room = 50_000.0;
        f.run(&mut b, 60);
        assert_eq!(
            (f.s.now_width, f.s.now_height, f.s.now_fps),
            (Some(1920), Some(1080), Some(60))
        );
    }

    #[test]
    fn a_data_limit_applies_at_once_and_stays() {
        let (mut b, mut f) = (brain(), Fake::new(1, 50_000.0));
        f.run(&mut b, 60);
        assert!(f.s.kbps > 12_000, "{}", f.s.kbps);
        b.set_settings(
            Settings {
                adaptive: true,
                limit_kbps: 5_000,
                ..Settings::default()
            },
            0,
        )
        .unwrap();
        f.step(&mut b);
        assert_eq!(f.s.kbps, 5_000);
        f.run(&mut b, 60);
        assert_eq!(f.s.kbps, 5_000);
        assert!(b
            .set_settings(
                Settings {
                    adaptive: true,
                    limit_kbps: 3,
                    ..Settings::default()
                },
                0
            )
            .is_err());
        assert_eq!(b.settings().limit_kbps, 5_000);
    }

    #[test]
    fn a_new_route_starts_carefully_but_a_first_look_does_not() {
        let (mut b, mut f) = (brain(), Fake::new(1, 50_000.0));
        f.run(&mut b, 60);
        let before = f.s.kbps;
        b.set_network(network(Path::Direct));
        f.step(&mut b);
        assert!(f.s.kbps >= before);
        b.set_network(network(Path::Relay));
        f.step(&mut b);
        assert_eq!(f.s.kbps, 6_000);
        let view = &b.streams()[0];
        assert_eq!((view.path, view.relay.as_deref()), (Path::Relay, Some("mad")));
    }

    #[test]
    fn a_finished_stream_is_remembered() {
        let (mut b, mut f) = (brain(), Fake::new(1, 50_000.0));
        f.run(&mut b, 10);
        b.on_message(Message::Idle { at_ms: 10_500 }, 0);
        assert_eq!(b.streams().len(), 1);
        b.on_message(Message::Idle { at_ms: 12_500 }, 0);
        assert!(b.streams().is_empty());
        let kept = b.store().sessions(10).unwrap();
        assert_eq!((kept.len(), kept[0].started, kept[0].seconds), (1, 1_000, 9));
        // A one-second stream is not.
        Fake::new(2, 50_000.0).run(&mut b, 1);
        b.engine_gone(0);
        assert_eq!(b.store().sessions(10).unwrap().len(), 1);
    }

    #[test]
    fn another_screen_is_asked_for_once() {
        let (mut b, mut f) = (brain(), Fake::new(1, 50_000.0));
        let names = vec![r"\\.\DISPLAY1".to_owned(), r"\\.\DISPLAY5".to_owned()];
        b.on_message(Message::Screens { names, now: 0 }, 0);
        assert!(b.choose_screen(r"\\.\DISPLAY5").is_err(), "no stream");
        f.run(&mut b, 1);
        assert!(b.choose_screen(r"\\.\DISPLAY7").is_err());
        b.choose_screen(r"\\.\DISPLAY5").unwrap();
        let asked = |b: &mut Brain| {
            let out = b.on_message(Message::Idle { at_ms: 0 }, 0);
            out.iter().filter(|c| matches!(c, Command::Screen { .. })).count()
        };
        assert_eq!((asked(&mut b), asked(&mut b)), (1, 0));
        b.engine_gone(0);
        assert!(b.screens().0.is_empty());
    }

    #[test]
    fn a_pause_shows_as_reconnecting_and_recovers() {
        let (mut b, mut f) = (brain(), Fake::new(1, 50_000.0));
        f.run(&mut b, 3);
        for _ in 0..25 {
            f.s.at_ms += 100;
            b.on_message(Message::Sample(f.s.clone()), 0);
        }
        assert_eq!(b.streams()[0].state, State::Reconnecting);
        f.step(&mut b);
        assert_eq!(b.streams()[0].state, State::Streaming);
    }

    #[test]
    fn a_pairing_answer_goes_before_a_bitrate() {
        let (mut b, mut f) = (brain(), Fake::new(1, 50_000.0));
        b.on_message(crate::devices::tests::waiting("a1", "Pixel"), 0);
        b.devices_mut().refuse("a1").unwrap();
        assert_eq!(f.step(&mut b), Some(Command::Refuse { id: "a1".into() }));
        assert!(matches!(f.step(&mut b), Some(Command::Bitrate { .. })));
        b.engine_gone(0);
        assert!(b.devices().view(b.network())["waiting"].as_array().unwrap().is_empty());
    }

    #[test]
    fn the_clipboard_is_shared_only_when_both_sides_agree() {
        let (mut b, mut f) = (brain(), Fake::new(1, 50_000.0));
        b.copied("before");
        let round = |b: &mut Brain, f: &Fake| b.on_message(Message::Sample(f.s.clone()), 0);
        let is_clip = |c: &Command| matches!(c, Command::Clip { .. } | Command::Clipboard { .. });
        assert!(!round(&mut b, &f).iter().any(is_clip)); // Plain Moonlight.

        f.s.clipboard = Some(false);
        let on = Command::Clipboard { id: 1, on: true };
        assert!(round(&mut b, &f).contains(&on));
        b.copied("too early");
        f.s.clipboard = Some(true);
        assert!(!round(&mut b, &f).iter().any(is_clip));
        b.copied(&"now ".repeat(5_000));
        let clips = round(&mut b, &f).iter().filter(|c| is_clip(c)).count();
        assert_eq!(clips, CLIPS_A_ROUND);

        let part = |id| Message::Clip {
            id,
            part: "000000010000000300000000e282ac".into(),
        };
        b.on_message(part(2), 0);
        assert_eq!(b.take_received(), None);
        b.on_message(part(1), 0);
        assert_eq!(b.take_received().as_deref(), Some("€"));

        b.set_settings(
            Settings {
                share_clipboard: false,
                ..Settings::default()
            },
            0,
        )
        .unwrap();
        b.on_message(part(1), 0);
        assert_eq!(b.take_received(), None);
        let off = Command::Clipboard { id: 1, on: false };
        assert_eq!(
            round(&mut b, &f).iter().filter(|c| is_clip(c)).collect::<Vec<_>>(),
            [&off]
        );
    }

    #[test]
    fn two_streams_do_not_mix() {
        let mut b = brain();
        let (mut good, mut bad) = (Fake::new(1, 50_000.0), Fake::new(2, 3_000.0));
        for _ in 0..400 {
            good.step(&mut b);
            bad.step(&mut b);
        }
        assert!(
            good.s.kbps > 12_000 && bad.s.kbps < 3_500,
            "{} {}",
            good.s.kbps,
            bad.s.kbps
        );
    }

    fn events(b: &Brain) -> Vec<(Kind, String, String)> {
        let list = b.store.events(100).unwrap();
        list.into_iter().rev().map(|e| (e.kind, e.who, e.what)).collect()
    }

    fn line(kind: Kind, who: &str, what: &str) -> (Kind, String, String) {
        (kind, who.into(), what.into())
    }

    fn device(id: &str, name: &str) -> hesper_engine::Device {
        hesper_engine::Device {
            id: id.into(),
            name: name.into(),
            address: "::ffff:192.168.1.9".parse().ok(),
        }
    }

    #[test]
    fn who_came_in_is_written_down() {
        let mut b = Brain::new(Store::in_memory().unwrap());
        let paired = |list: &[(&str, &str)]| Message::Paired {
            devices: list.iter().map(|(id, name)| device(id, name)).collect(),
        };
        let answer = |ok, why: &str| {
            Message::Answer(hesper_engine::Answer {
                id: "w".into(),
                ok,
                why: why.into(),
            })
        };
        // What was there before Hesper is not news.
        b.on_message(paired(&[("1", "Old")]), 0);
        // Asked twice in the same list: one line. Moonlight's empty name gives the address.
        for _ in 0..2 {
            b.on_message(
                Message::Waiting {
                    devices: vec![device("w", "roth")],
                },
                1,
            );
        }
        b.devices_mut().pair("w", "0412", "Pixel").unwrap();
        b.on_message(answer(false, "wrong-number"), 2);
        b.devices_mut().refuse("w").unwrap();
        b.on_message(answer(true, ""), 3);
        // An answer nobody asked for changes nothing.
        b.on_message(answer(true, ""), 3);
        b.on_message(paired(&[("1", "Old"), ("2", "Pixel")]), 4);
        // The engine restarts. The same list again is not news either.
        b.engine_gone(5);
        b.on_message(paired(&[("1", "Old"), ("2", "Pixel")]), 6);
        b.on_message(paired(&[("2", "Pixel")]), 7);
        assert_eq!(
            events(&b),
            [
                line(Kind::Asked, "192.168.1.9", ""),
                line(Kind::WrongNumber, "192.168.1.9", ""),
                line(Kind::Refused, "192.168.1.9", ""),
                line(Kind::Paired, "Pixel", ""),
                line(Kind::Removed, "Old", ""),
            ]
        );
    }

    #[test]
    fn a_device_let_in_while_hesper_was_closed_is_noticed() {
        let folder = std::env::temp_dir().join(format!("hesper-brain-{}", std::process::id()));
        let file = folder.join("hesper.db");
        let list = |names: &[&str]| Message::Paired {
            devices: names.iter().map(|n| device(n, n)).collect(),
        };
        Brain::new(Store::open(&file).unwrap()).on_message(list(&["Mine"]), 0);
        let mut b = Brain::new(Store::open(&file).unwrap());
        b.on_message(list(&["Mine", "Stranger"]), 9);
        assert_eq!(events(&b), [line(Kind::Paired, "Stranger", "")]);
        drop(b);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn sharing_switches_are_written_down_when_they_change() {
        let mut b = Brain::new(Store::in_memory().unwrap());
        for share_files in [false, true, true, false] {
            let wanted = Settings {
                share_files,
                ..Settings::default()
            };
            b.set_settings(wanted, 0).unwrap();
        }
        assert_eq!(
            events(&b),
            [
                line(Kind::Setting, "", "files-on"),
                line(Kind::Setting, "", "files-off")
            ]
        );
    }
}
