//! The page that a device opens to send and fetch files.
//!
//! It only listens on this PC's address inside the private network, where
//! Tailscale encrypts everything. A device joins once, with a code from
//! Hesper's page on this PC.

use crate::web::{answer_with, header, json, problem, read_json, same, Page};
use crate::Shared;
use hesper_device::folders;
use hesper_files::{Access, Device, Joined, Known, Shelf, Trouble};
use hesper_network::Status;
use qrcode::{Color, QrCode};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, Read, Seek, SeekFrom};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

pub const PORT: u16 = 47_801;
/// A device that says nothing for this long has lost its connection.
const SILENCE: Duration = Duration::from_secs(30);
const MOST_REQUESTS: usize = 32;
/// Largest piece of a file in one request.
const PIECE: usize = 16 << 20;
const KNOWN: &str = "file-devices";
const COOKIE: &str = "hesper-files";

const PAGE: &str = include_str!("../web/files.html");
const SCRIPT: &str = include_str!("../web/files.js");
const STYLE: &str = include_str!("../web/files.css");

/// For tests: use this folder, and listen on this PC only.
const TEST: &str = "HESPER_FILES_TEST";

/// Everything about shared files. Locked on its own, never while the brain is.
pub struct Files {
    access: Mutex<Access>,
    open: Mutex<Option<Open>>,
    problem: Mutex<Option<String>>,
    pace: Pace,
}

/// The folder and the page, while they are shared.
#[derive(Clone)]
struct Open {
    shelf: Arc<Shelf>,
    address: SocketAddr,
    stop: Arc<AtomicBool>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Files {
    pub fn new(known: Vec<Known>) -> Self {
        Self {
            access: Mutex::new(Access::new(known)),
            open: Mutex::new(None),
            problem: Mutex::new(None),
            pace: Pace::default(),
        }
    }

    pub fn view(&self) -> Value {
        let open = lock(&self.open).clone();
        let access = lock(&self.access);
        let names = access.known();
        let name = |id: &str| names.iter().find(|k| k.id == id).map_or("", |k| &k.name).to_owned();
        json!({
            "problem": *lock(&self.problem),
            "address": open.as_ref().map(|o| o.address.to_string()),
            "folder": open.as_ref().map(|o| o.shelf.folder().display().to_string()),
            "devices": names.iter().map(|k| json!({ "id": k.id, "name": k.name, "added": k.added })).collect::<Vec<_>>(),
            "invitation": open.as_ref().zip(access.code(Instant::now())).map(|(o, (code, seconds))| json!({
                "code": code,
                "seconds": seconds,
                "qr": picture(&format!("http://{}/#{code}", o.address)),
            })),
            "arriving": open.as_ref().map(|o| o.shelf.arriving()).unwrap_or_default().into_iter().map(|p| json!({
                "from": name(&p.device), "name": p.name, "size": p.size, "received": p.received,
            })).collect::<Vec<_>>(),
        })
    }

    pub fn invite(&self) -> Result<(), String> {
        if lock(&self.open).is_none() {
            return Err("Switch on file sharing first.".into());
        }
        lock(&self.access).invite(Instant::now())
    }

    pub fn stop_inviting(&self) {
        lock(&self.access).stop_inviting();
    }

    pub fn show_folder(&self) -> Result<(), String> {
        let open = lock(&self.open).clone().ok_or("Switch on file sharing first.")?;
        std::process::Command::new("explorer")
            .arg(open.shelf.folder())
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Windows could not open the folder: {e}"))
    }
}

pub fn remove(shared: &Shared, id: &str) -> Result<(), String> {
    let files = &shared.files;
    if !lock(&files.access).remove(id) {
        return Err("That device is already removed.".into());
    }
    if let Some(open) = lock(&files.open).clone() {
        open.shelf.cancel_all(id);
    }
    keep(shared)
}

fn keep(shared: &Shared) -> Result<(), String> {
    let known = lock(&shared.files.access).known();
    let kept = shared.brain().store().keep(KNOWN, &known);
    kept.map_err(|e| format!("The list of devices could not be saved: {e}"))
}

pub fn known(store: &hesper_config::Store) -> Vec<Known> {
    store.kept(KNOWN).unwrap_or_default()
}

/// Open and close the page as the settings and the network ask.
pub fn follow(shared: &Arc<Shared>) {
    let mut open: Option<(SocketAddr, Arc<Server>, Arc<AtomicBool>)> = None;
    loop {
        let (wanted, kbps) = {
            let brain = shared.brain();
            let wanted = brain
                .settings()
                .share_files
                .then(|| place(brain.network().status, brain.network().address));
            // The stream comes first: files get a quarter of what the picture has.
            let kbps = brain.streams().iter().map(|s| s.live.target_kbps).min();
            (wanted, kbps.map_or(0, |k| (k / 4).max(250)))
        };
        shared.files.pace.kbps.store(kbps, Ordering::Relaxed);
        let (address, problem) = match wanted {
            Some(Ok(address)) => (Some(address), None),
            Some(Err(why)) => (None, Some(why)),
            None => (None, None),
        };
        if open.as_ref().map(|o| o.0) != address {
            if let Some((_, server, stop)) = open.take() {
                stop.store(true, Ordering::Relaxed);
                server.unblock();
                *lock(&shared.files.open) = None;
                shared.files.stop_inviting();
            }
        }
        let mut problem = problem;
        if let (None, Some(address)) = (&open, address) {
            match start(shared, address) {
                Ok(started) => open = Some(started),
                Err(why) => problem = Some(why),
            }
        }
        *lock(&shared.files.problem) = problem;
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn place(status: Status, address: Option<IpAddr>) -> Result<SocketAddr, String> {
    if std::env::var_os(TEST).is_some() {
        return Ok((Ipv4Addr::LOCALHOST, PORT).into());
    }
    match (status, address) {
        (Status::Ready, Some(ip)) if hesper_network::is_tailscale(ip) => Ok((ip, PORT).into()),
        (Status::NotInstalled, _) => Err("Sharing files needs Tailscale, which is not installed on this PC.".into()),
        (Status::SignedOut, _) => Err("Sharing files needs Tailscale. Sign in to it on this PC.".into()),
        (Status::Off, _) => Err("Sharing files needs Tailscale. Switch it on.".into()),
        _ => Err("Waiting for Tailscale.".into()),
    }
}

fn folder() -> Option<PathBuf> {
    match std::env::var_os(TEST) {
        Some(folder) => Some(folder.into()),
        None => Some(folders::downloads()?.join("Hesper")),
    }
}

type Started = (SocketAddr, Arc<Server>, Arc<AtomicBool>);

fn start(shared: &Arc<Shared>, address: SocketAddr) -> Result<Started, String> {
    let folder = folder().ok_or("Windows did not say where the Downloads folder is.")?;
    let shelf = Shelf::open(&folder).map_err(|e| format!("Hesper can't use {}: {e}", folder.display()))?;
    let server = listen(address, SILENCE).map_err(|e| format!("Port {PORT} can't be used: {e}"))?;
    let (server, stop) = (Arc::new(server), Arc::new(AtomicBool::new(false)));
    let open = Open {
        shelf: Arc::new(shelf),
        address,
        stop: stop.clone(),
    };
    *lock(&shared.files.open) = Some(open.clone());
    let (theirs, shared) = (server.clone(), shared.clone());
    std::thread::spawn(move || run(&theirs, &shared, &open));
    Ok((address, server, stop))
}

fn listen(address: SocketAddr, silence: Duration) -> io::Result<Server> {
    let listener = TcpListener::bind(address)?;
    // Each connection inherits these, so one that died is noticed.
    let socket = socket2::SockRef::from(&listener);
    socket.set_read_timeout(Some(silence))?;
    socket.set_write_timeout(Some(silence))?;
    Server::from_listener(listener, None).map_err(io::Error::other)
}

fn run(server: &Server, shared: &Arc<Shared>, open: &Open) {
    let busy = Arc::new(AtomicUsize::new(0));
    // `unblock` wakes this up once. The timeout is there in case it came too early.
    while !open.stop.load(Ordering::Relaxed) {
        let Ok(Some(request)) = server.recv_timeout(Duration::from_secs(1)) else {
            continue;
        };
        // Count first, so that two at once can't both be the last.
        if busy.fetch_add(1, Ordering::Relaxed) >= MOST_REQUESTS {
            busy.fetch_sub(1, Ordering::Relaxed);
            let _ = request.respond(problem(503, "Too much at once. Try again in a moment."));
            continue;
        }
        let (shared, open, busy) = (shared.clone(), open.clone(), busy.clone());
        std::thread::spawn(move || {
            struct Done(Arc<AtomicUsize>);
            impl Drop for Done {
                fn drop(&mut self) {
                    self.0.fetch_sub(1, Ordering::Relaxed);
                }
            }
            let _done = Done(busy);
            serve(request, &shared, &open);
        });
    }
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
struct Begin {
    name: String,
    size: u64,
    modified: u64,
}

fn serve(mut request: Request, shared: &Shared, open: &Open) {
    // Exactly our address: a website can't point its own name at this PC.
    if header(&request, "Host") != open.address.to_string() {
        let _ = request.respond(problem(403, "Wrong address."));
        return;
    }
    let from = request.remote_addr().map(|a| a.ip().to_canonical());
    if !from.is_some_and(|ip| ip.is_loopback() || hesper_network::is_tailscale(ip)) {
        let _ = request.respond(problem(403, "Only for devices in your private network."));
        return;
    }
    let url = request.url().to_owned();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let method = request.method().clone();
    let public = match (&method, path) {
        (Method::Get, "/") => Some((PAGE.as_bytes(), "text/html; charset=utf-8")),
        (Method::Get, "/files.js") => Some((SCRIPT.as_bytes(), "text/javascript; charset=utf-8")),
        (Method::Get, "/files.css") => Some((STYLE.as_bytes(), "text/css; charset=utf-8")),
        (Method::Get, "/style.css") => Some(Page::STYLE),
        (Method::Get, "/icon.svg") => Some(Page::ICON),
        (Method::Get, "/hanken.woff2") => Some(Page::FONT),
        _ => None,
    };
    if let Some((body, kind)) = public {
        let _ = request.respond(answer_with(body, kind));
        return;
    }
    // A page on another port of this PC counts as the same site for cookies,
    // but it can't send this without asking first, and we never agree.
    if method != Method::Get && method != Method::Head && header(&request, "X-Hesper").is_empty() {
        let _ = request.respond(problem(403, "Use Hesper's page."));
        return;
    }
    if (&method, path) == (&Method::Post, "/api/join") {
        let reply = join(&mut request, shared, from);
        let _ = request.respond(reply);
        return;
    }
    let shown = cookie(header(&request, "Cookie")).to_owned();
    let device = lock(&shared.files.access).device(&shown);
    let Some(device) = device else {
        let _ = request.respond(problem(401, "This device is not connected."));
        return;
    };
    if let (Method::Get | Method::Head, Some(name)) = (&method, path.strip_prefix("/files/")) {
        return send(request, shared, open, &device, &decode(name));
    }
    let reply = act(&mut request, shared, open, &device, &method, path, query);
    let _ = request.respond(reply);
}

fn act(
    request: &mut Request,
    shared: &Shared,
    open: &Open,
    device: &Device,
    method: &Method,
    path: &str,
    query: &str,
) -> crate::web::Reply {
    let shelf = &open.shelf;
    let result = match (method, path) {
        (Method::Get, "/api/files") => shelf
            .list()
            .map(|files| json!({ "device": device.name, "files": files }))
            .map_err(Trouble::from),
        (Method::Post, "/api/leave") => {
            return match remove(shared, &device.id) {
                Ok(()) => json(200, &json!({ "ok": true })),
                Err(why) => problem(500, &why),
            };
        }
        (Method::Post, "/api/uploads") => match read_json::<Begin>(request) {
            Some(b) => {
                let free = folders::free_space(shelf.folder()).unwrap_or(0);
                shelf
                    .begin(&device.id, &b.name, b.size, b.modified, free)
                    .map(|b| json!(b))
            }
            None => return problem(400, "That request could not be read."),
        },
        (Method::Put | Method::Delete, path) => {
            let Some(id) = path.strip_prefix("/api/uploads/").and_then(|id| id.parse().ok()) else {
                return problem(404, "Not found.");
            };
            if *method == Method::Delete {
                shelf.cancel(&device.id, id).map(|()| json!({ "ok": true }))
            } else {
                let at = query.strip_prefix("at=").and_then(|at| at.parse().ok());
                let (Some(at), Some(1..=PIECE)) = (at, request.body_length()) else {
                    return problem(400, "That piece could not be read.");
                };
                let go_on = |bytes| {
                    shared.files.pace.wait(bytes);
                    device.allowed() && !open.stop.load(Ordering::Relaxed)
                };
                shelf
                    .add(&device.id, id, at, request.as_reader(), go_on)
                    .map(|b| json!(b))
            }
        }
        _ => return problem(404, "Not found."),
    };
    match result {
        Ok(value) => json(200, &value),
        Err(Trouble::Elsewhere(received)) => json(409, &json!({ "error": "Go on from here.", "received": received })),
        Err(trouble) => {
            let (status, why) = explain(&trouble);
            problem(status, &why)
        }
    }
}

fn explain(trouble: &Trouble) -> (u16, String) {
    let (status, why) = match trouble {
        Trouble::BadName => (400, "That name can't be used on Windows."),
        Trouble::NoRoom => (507, "There is not enough free space on the PC."),
        Trouble::TooMany => (429, "Too many files at once. Wait until some are done."),
        Trouble::Gone => (404, "That file is not there any more."),
        Trouble::Stopped => (410, "This was stopped."),
        Trouble::Broke | Trouble::Elsewhere(_) => (408, "The connection broke."),
        Trouble::Disk(e) => return (500, format!("The PC could not use the file: {e}")),
    };
    (status, why.into())
}

fn join(request: &mut Request, shared: &Shared, from: Option<IpAddr>) -> crate::web::Reply {
    let Some(Code { code }) = read_json(request) else {
        return problem(400, "Type the 8 digits.");
    };
    // The name that the private network gives it, not one it chose here.
    let name = {
        let brain = shared.brain();
        let known = from
            .and_then(|ip| brain.network().device_at(ip))
            .map(|d| d.name.clone());
        known.unwrap_or_else(|| "Device".into())
    };
    let today = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let joined = lock(&shared.files.access).join(&code, &name, today, Instant::now());
    let shown = match joined {
        Ok(Joined::Yes(shown)) => shown,
        Ok(Joined::WrongCode) => return problem(403, "That code is not right."),
        Ok(Joined::NoCode) => return problem(403, "That code no longer works. Make a new one on the PC."),
        Ok(Joined::TooMany) => return problem(403, "Too many devices. Remove one on the PC first."),
        Err(why) => return problem(500, &why),
    };
    if let Err(why) = keep(shared) {
        return problem(500, &why);
    }
    // No "Secure": Tailscale encrypts, not the browser, so the address is http.
    let cookie = format!("{COOKIE}={shown}; Path=/; Max-Age=34560000; HttpOnly; SameSite=Strict");
    json(200, &json!({ "ok": true }))
        .with_header(Header::from_bytes("Set-Cookie", cookie).expect("only letters, digits and signs"))
}

fn cookie(all: &str) -> &str {
    all.split(';')
        .filter_map(|c| c.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map_or("", |(_, value)| value)
}

/// Send a file, or the part of it that a browser still needs.
fn send(request: Request, shared: &Shared, open: &Open, device: &Device, name: &str) {
    let (entry, mut file) = match open.shelf.take(name) {
        Ok(found) => found,
        Err(trouble) => {
            let (status, why) = explain(&trouble);
            let _ = request.respond(problem(status, &why));
            return;
        }
    };
    let tag = format!("\"{:x}-{:x}\"", entry.size, entry.modified);
    let same_file = matches!(header(&request, "If-Range"), "") || same(header(&request, "If-Range"), &tag);
    let range = match range(header(&request, "Range"), entry.size) {
        Wanted::Part(from, to) if same_file => Some((from, to)),
        Wanted::Impossible if same_file => {
            let mut reply = problem(416, "That part does not exist.");
            reply.add_header(plain("Content-Range", &format!("bytes */{}", entry.size)));
            let _ = request.respond(reply);
            return;
        }
        _ => None,
    };
    let (from, length) = range.map_or((0, entry.size), |(from, to)| (from, to - from + 1));
    if let Err(e) = file.seek(SeekFrom::Start(from)) {
        let _ = request.respond(problem(500, &format!("The PC could not read the file: {e}")));
        return;
    }
    let mut headers = vec![
        plain("Content-Type", "application/octet-stream"),
        plain(
            "Content-Disposition",
            &format!("attachment; filename*=UTF-8''{}", encode(&entry.name)),
        ),
        plain("Accept-Ranges", "bytes"),
        plain("ETag", &tag),
        plain("Cache-Control", "no-store"),
        plain("X-Content-Type-Options", "nosniff"),
        plain("Content-Security-Policy", "default-src 'none'; sandbox"),
    ];
    if let Some((from, to)) = range {
        headers.push(plain("Content-Range", &format!("bytes {from}-{to}/{}", entry.size)));
    }
    let body = Paced {
        file: file.take(length),
        go_on: || device.allowed() && !open.stop.load(Ordering::Relaxed),
        pace: &shared.files.pace,
    };
    let status = StatusCode(if range.is_some() { 206 } else { 200 });
    // Never in chunks: the browser must know the size to show progress.
    let reply =
        Response::new(status, headers, body, usize::try_from(length).ok(), None).with_chunked_threshold(usize::MAX);
    let _ = request.respond(reply);
}

fn plain(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("only plain characters")
}

#[derive(Debug, PartialEq, Eq)]
enum Wanted {
    All,
    Part(u64, u64),
    Impossible,
}

/// One range, first and last byte. Anything else gets the whole file, as the standard allows.
fn range(text: &str, size: u64) -> Wanted {
    let Some((from, to)) = text.strip_prefix("bytes=").and_then(|r| r.split_once('-')) else {
        return Wanted::All;
    };
    let (from, to) = match (from.parse::<u64>(), to.parse::<u64>()) {
        (Ok(from), Ok(to)) if from <= to => (from, to),
        (Ok(from), Err(_)) if to.is_empty() => (from, u64::MAX),
        (Err(_), Ok(last)) if from.is_empty() => (if last == 0 { size } else { size.saturating_sub(last) }, u64::MAX),
        _ => return Wanted::All,
    };
    if from >= size {
        Wanted::Impossible
    } else {
        Wanted::Part(from, to.min(size - 1))
    }
}

/// Slows all transfers together, so a stream keeps its room.
#[derive(Default)]
struct Pace {
    /// 0 = as fast as it goes.
    kbps: AtomicU32,
    next: Mutex<Option<Instant>>,
}

impl Pace {
    fn wait(&self, bytes: usize) {
        let kbps = self.kbps.load(Ordering::Relaxed);
        if kbps == 0 || bytes == 0 {
            return;
        }
        let takes = Duration::from_micros(bytes as u64 * 8_000 / u64::from(kbps));
        let now = Instant::now();
        let until = {
            let mut next = lock(&self.next);
            let start = next.unwrap_or(now).max(now);
            *next = Some(start + takes);
            start + takes
        };
        std::thread::sleep(until - now);
    }
}

struct Paced<'a, F> {
    file: io::Take<std::fs::File>,
    go_on: F,
    pace: &'a Pace,
}

impl<F: Fn() -> bool> Read for Paced<'_, F> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if !(self.go_on)() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        let count = self.file.read(buffer)?;
        self.pace.wait(count);
        Ok(count)
    }
}

fn encode(name: &str) -> String {
    use std::fmt::Write;
    name.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b.into());
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

fn decode(text: &str) -> String {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&b, after)) = rest.split_first() {
        let pair = after
            .get(..2)
            .filter(|p| b == b'%' && p.iter().all(u8::is_ascii_hexdigit));
        match pair.and_then(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                rest = &after[2..];
            }
            None => {
                out.push(b);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A QR code as one SVG path, with its width in squares.
fn picture(text: &str) -> Value {
    let Ok(code) = QrCode::new(text) else {
        return Value::Null;
    };
    let width = code.width();
    let path: String = code
        .to_colors()
        .iter()
        .enumerate()
        .filter(|(_, c)| **c == Color::Dark)
        .map(|(i, _)| format!("M{} {}h1v1h-1z", i % width, i / width))
        .collect();
    json!({ "width": width, "path": path })
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
