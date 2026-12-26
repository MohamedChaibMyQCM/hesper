//! Hesper Host: the Hesper app on the computer at home.

mod apps;
mod brain;
mod clips;
mod devices;
#[cfg(windows)]
mod files;
mod http;
mod ports;
#[cfg(windows)]
mod power;
mod report;
#[cfg(windows)]
mod screens;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod updates;
mod web;

use brain::Brain;
use hesper_config::{Kind, Store};
use hesper_device::Pc;
use hesper_network::{Provider, Tailscale};
use hesper_telemetry::Level;
use serde_json::json;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, UNIX_EPOCH};

const PORT: u16 = if hesper_engine::TEST_PLACE { 47_810 } else { 47_800 };

const HELP: &str = "Hesper Host

  hesper-host             Start Hesper and open its page
  hesper-host --no-open   Start without opening the page
  hesper-host doctor      Check this PC and explain what to fix
  hesper-host report      Write a report to send when asking for help
  hesper-host sessions    Show the last sessions
  hesper-host wake        Wake another PC at home
  hesper-host version     Show the version";

/// Everything the threads share.
pub struct Shared {
    brain: Mutex<Brain>,
    ports: Mutex<ports::Ports>,
    pc: Mutex<Option<Pc>>,
    #[cfg(windows)]
    files: files::Files,
    #[cfg(windows)]
    updates: updates::Updates,
    #[cfg(windows)]
    power: Mutex<power::Power>,
}

impl Shared {
    pub fn new(store: Store) -> Self {
        Self {
            #[cfg(windows)]
            files: files::Files::new(files::known(&store)),
            #[cfg(windows)]
            updates: updates::Updates::default(),
            #[cfg(windows)]
            power: Mutex::default(),
            brain: Mutex::new(Brain::new(store)),
            pc: Mutex::new(None),
            ports: Mutex::default(),
        }
    }

    pub fn brain(&self) -> MutexGuard<'_, Brain> {
        // After a panic elsewhere the figures may be old, but still usable.
        self.brain.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ports(&self) -> MutexGuard<'_, ports::Ports> {
        self.ports.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn pc(&self) -> MutexGuard<'_, Option<Pc>> {
        self.pc.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(windows)]
    fn power(&self) -> MutexGuard<'_, power::Power> {
        self.power.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What stands in the way on this PC, most urgent first.
    pub fn advice(&self) -> Vec<hesper_telemetry::Advice> {
        let Some(pc) = self.pc().clone() else { return Vec::new() };
        let ports = self.ports().advice();
        #[cfg(windows)]
        let power = self.power().clone();
        let brain = self.brain();
        #[cfg(windows)]
        let others = power::all_advice(&pc, &power, brain.settings(), brain.network().status);
        #[cfg(not(windows))]
        let others = pc.advice(brain.settings().keep_awake);
        ports.into_iter().chain(others).collect()
    }

    /// Write something down for later. Don't call it while the brain is locked.
    pub fn note(&self, kind: Kind, who: &str, what: &str) {
        self.brain().note(now(), kind, who, what);
    }

    pub fn state(&self) -> serde_json::Value {
        let pc = self.pc().clone();
        #[cfg(windows)]
        let (files, update, power) = (self.files.view(), self.updates.view(), self.power().view());
        #[cfg(not(windows))]
        let (files, update, power) = (
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
        );
        let advice = self.advice();
        let brain = self.brain();
        json!({
            "files": files,
            "update": update,
            "power": power,
            "version": env!("CARGO_PKG_VERSION"),
            "engine": brain.engine(),
            "streams": brain.streams(),
            "screens": { "names": brain.screens().0, "now": brain.screens().1 },
            "network": brain.network(),
            "apps": brain.apps().view(),
            "devices": brain.devices().view(brain.network()),
            "settings": brain.settings(),
            "sessions": brain.store().sessions(20).unwrap_or_default(),
            "events": brain.store().events(50).unwrap_or_default(),
            "advice": advice,
            "pc": pc,
        })
    }
}

/// Seconds since 1970.
fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs())
}

/// How the person sees Hesper: in a terminal, or as an icon next to the clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Terminal,
    Tray,
}

/// Run one command. An error is a sentence for the person using Hesper.
pub fn run(word: &str, look: Look) -> Result<ExitCode, String> {
    match word {
        "" => serve(true, look),
        "--no-open" => serve(false, look),
        "doctor" => doctor(),
        "report" => {
            let shared = Shared::new(open_store()?);
            shared.brain().set_network(Tailscale::find().look());
            *shared.pc() = Some(Pc::look());
            #[cfg(windows)]
            {
                *shared.power() = power::Power::look(&Tailscale::find());
            }
            print!("{}", report::write(&shared));
            Ok(ExitCode::SUCCESS)
        }
        "sessions" => sessions(),
        "version" | "--version" => {
            println!("Hesper Host {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        #[cfg(windows)]
        "wake" => {
            power::wake_another(std::env::args().nth(2).as_deref())?;
            Ok(ExitCode::SUCCESS)
        }
        // Started by the installer script, with administrator rights.
        #[cfg(windows)]
        "install-screen" => {
            screens::install(std::env::args().nth(2).as_deref())?;
            Ok(ExitCode::SUCCESS)
        }
        #[cfg(windows)]
        "remove-screen" => {
            screens::remove()?;
            Ok(ExitCode::SUCCESS)
        }
        // Started by Hesper itself, with administrator rights.
        #[cfg(windows)]
        "install-update" | "go-back" => {
            let words: Vec<_> = std::env::args().skip(1).collect();
            updates::as_updater(&words)?;
            Ok(ExitCode::SUCCESS)
        }
        "help" | "--help" | "-h" => {
            println!("{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        other => Err(format!("Unknown command: {other}\n\n{HELP}")),
    }
}

fn open_store() -> Result<Store, String> {
    let path = Store::default_path().ok_or("Windows did not say where to keep app data.")?;
    Store::open(&path).map_err(|e| format!("Hesper can't open {}: {e}", path.display()))
}

fn doctor() -> Result<ExitCode, String> {
    let pc = Pc::look();
    println!("{}, {} GB memory", pc.processor, pc.memory_gb);
    for g in &pc.graphics {
        let encodes = if g.encodes.is_empty() {
            "no video encoder found".into()
        } else {
            format!("encodes {}", g.encodes.join(", "))
        };
        println!(
            "{}{}, {encodes}",
            g.name,
            if g.drives_screen { " (draws the screen)" } else { "" }
        );
    }
    for s in &pc.screens {
        let what = if s.is_virtual { "Virtual screen" } else { "Screen" };
        println!("{what} {} x {} at {} Hz", s.width, s.height, s.hz);
    }
    let network = Tailscale::find().look();
    println!(
        "Private network: {:?}, {} other devices",
        network.status,
        network.devices.len()
    );
    match hesper_engine::open() {
        Ok(_) => println!("Engine link: ready"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            println!("Engine link: not there. The installed engine is not the Hesper engine.")
        }
        Err(_) => println!("Engine link: in use, so Hesper is already running"),
    }
    #[cfg(windows)]
    let mut advice = power::all_advice(
        &pc,
        &power::Power::look(&Tailscale::find()),
        &hesper_config::Settings {
            keep_awake: false,
            ..Default::default()
        },
        network.status,
    );
    #[cfg(not(windows))]
    let mut advice = pc.advice(false);
    let mut ports = ports::Ports::default();
    ports.look(true);
    std::thread::sleep(Duration::from_secs(1));
    ports.look(true);
    advice.splice(0..0, ports.advice());
    println!();
    for a in &advice {
        let mark = match a.level {
            Level::Problem => "Problem",
            Level::Improve => "Better",
            Level::Note => "Note",
        };
        println!("{mark}: {}\n  {}", a.what, a.action);
    }
    if advice.iter().any(|a| a.level == Level::Problem) {
        return Ok(ExitCode::FAILURE);
    }
    println!("Nothing stops this PC from streaming.");
    Ok(ExitCode::SUCCESS)
}

fn sessions() -> Result<ExitCode, String> {
    let list = open_store()?.sessions(20).map_err(|e| e.to_string())?;
    if list.is_empty() {
        println!("No sessions yet.");
    }
    for s in list {
        println!(
            "{} min  {}x{} {} fps {}  {:.1} Mbps  {:.1}% lost  {} ms  {:?}",
            s.seconds.div_ceil(60),
            s.width,
            s.height,
            s.fps,
            s.codec,
            f64::from(s.average_kbps) / 1000.0,
            s.loss * 100.0,
            s.average_rtt_ms,
            s.path
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn serve(open_page: bool, look: Look) -> Result<ExitCode, String> {
    let server = match std::net::TcpListener::bind(("127.0.0.1", PORT)) {
        Ok(server) => server,
        Err(e) => {
            // Usually Hesper itself, started earlier.
            let running = page_file().and_then(|f| std::fs::read_to_string(f).ok());
            return match running {
                Some(address) if open_page && is_ours(&address) => {
                    show(&address);
                    Ok(ExitCode::SUCCESS)
                }
                Some(_) if ports::answers(PORT) => Err("Hesper is already running.".into()),
                _ => Err(format!(
                    "Hesper can't start, because another program uses port {PORT}. ({e})"
                )),
            };
        }
    };
    let mut random = [0u8; 32];
    getrandom::fill(&mut random).map_err(|e| format!("Windows gave no random numbers: {e}"))?;
    let key: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let shared = Arc::new(Shared::new(open_store()?));

    #[cfg(windows)]
    power::note_restart(&shared);
    shared.note(Kind::Started, "", "");
    let for_engine = shared.clone();
    std::thread::spawn(move || follow_engine(&for_engine));
    let for_pc = shared.clone();
    std::thread::spawn(move || follow_pc(&for_pc));

    #[cfg(windows)]
    {
        let for_clipboard = shared.clone();
        std::thread::spawn(move || follow_clipboard(&for_clipboard));
    }

    #[cfg(windows)]
    {
        let for_files = shared.clone();
        std::thread::spawn(move || files::follow(&for_files));
        let for_power = shared.clone();
        std::thread::spawn(move || power::follow(&for_power));
        let for_screens = shared.clone();
        std::thread::spawn(move || screens::follow(&for_screens));
        let for_updates = shared.clone();
        std::thread::spawn(move || updates::follow(&for_updates));
    }

    // The part after # stays in the browser; it is never sent anywhere.
    let address = format!("http://127.0.0.1:{PORT}/#{key}");
    println!("Hesper is running. Its page, for this PC only:\n{address}");
    // For the next start of Hesper. Windows keeps this folder private to the
    // person signed in.
    if let Some(file) = page_file() {
        let _ = std::fs::write(file, &address);
    }
    if open_page {
        show(&address);
    }
    #[cfg(windows)]
    if look == Look::Tray {
        let for_tray = shared.clone();
        std::thread::spawn(move || tray::run(for_tray, move || show(&address)));
    }
    #[cfg(not(windows))]
    let _ = look;
    web::run(&server, PORT, &key, &shared).map_err(|e| format!("Hesper's page stopped: {e}"))?;
    Ok(ExitCode::SUCCESS)
}

fn page_file() -> Option<std::path::PathBuf> {
    Some(Store::default_path()?.with_file_name("page.txt"))
}

/// Never open anything but our own page, whatever the file says.
fn is_ours(address: &str) -> bool {
    address
        .strip_prefix(&format!("http://127.0.0.1:{PORT}/#"))
        .is_some_and(|key| key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn show(address: &str) {
    let _ = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", address])
        .spawn();
}

fn follow_engine(shared: &Shared) {
    let mut last_problem = String::new();
    loop {
        let result = hesper_engine::open().and_then(|link| {
            let reader = std::io::BufReader::new(link.try_clone()?);
            hesper_engine::talk(reader, link, |message| shared.brain().on_message(message, now()))
        });
        shared.brain().engine_gone(now());
        if let Err(e) = result {
            // Say it once, not every second.
            if e.kind() != std::io::ErrorKind::NotFound && e.to_string() != last_problem {
                last_problem = e.to_string();
                eprintln!("Engine link: {last_problem}");
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Pass on what is copied while a device shares the clipboard. What was copied
/// before that stays on this PC.
#[cfg(windows)]
fn follow_clipboard(shared: &Shared) {
    use hesper_device::clipboard;
    let mut seen: Option<u32> = None;
    let mut to_write: Option<String> = None;
    let mut tries = 0;
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let sharing = !shared.brain().sharing().is_empty();
        if !sharing {
            seen = None;
            to_write = None;
            continue;
        }
        if let Some(text) = shared.brain().take_received() {
            to_write = Some(text);
            tries = 0;
        }
        // Another program may be using the clipboard: try again, but not forever.
        let give_up = tries >= 10;
        if let Some(text) = &to_write {
            if clipboard::write(text).is_ok() || give_up {
                to_write = None;
                tries = 0;
                seen = Some(clipboard::version());
            } else {
                tries += 1;
            }
            continue;
        }
        let version = clipboard::version();
        if seen.is_none_or(|s| s == version) {
            seen = Some(version);
            continue;
        }
        match clipboard::read(clips::MAX) {
            Ok(text) => {
                if let Some(text) = text {
                    shared.brain().copied(&text);
                }
                (seen, tries) = (Some(version), 0);
            }
            Err(_) if !give_up => tries += 1,
            Err(_) => (seen, tries) = (Some(version), 0),
        }
    }
}

fn follow_pc(shared: &Shared) {
    let tailscale = Tailscale::find();
    let mut round = 0u64;
    loop {
        // Asked often enough to notice a new route during a stream.
        let busy = !shared.brain().streams().is_empty();
        if busy || round.is_multiple_of(5) {
            let network = tailscale.look();
            shared.brain().set_network(network);
        }
        if round.is_multiple_of(10) {
            let pc = Pc::look();
            *shared.pc() = Some(pc);
            // Another streaming program uses the same ports while it streams.
            let engine = shared.brain().engine().is_some();
            shared.ports().look(busy || !engine);
        }
        round += 1;
        std::thread::sleep(Duration::from_secs(3));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_page_is_opened() {
        let key = "0a".repeat(32);
        assert!(is_ours(&format!("http://127.0.0.1:{PORT}/#{key}")));
        for bad in [
            String::new(),
            "calc.exe".into(),
            format!("http://127.0.0.1:{PORT}/#{key}x"),
            format!("http://127.0.0.1:{PORT}.evil.example/#{key}"),
            format!("https://evil.example/#{key}"),
        ] {
            assert!(!is_ours(&bad), "{bad}");
        }
    }
}
