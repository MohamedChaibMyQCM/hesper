//! A small web server with strict limits.
//!
//! Anyone in the private network can reach the page for shared files, so a
//! device must not be able to fill the memory or use up all connections. One
//! request for each connection: nothing left over from one can be read as
//! the next.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// First line and headers together.
const HEAD: usize = 16 * 1024;
/// The head must be complete by then, however slowly it drips in.
const HEAD_TIME: Duration = Duration::from_secs(10);
/// How long to listen to what a device still sends after our answer.
const LINGER: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub connections: usize,
    /// For each address, so that one device can't keep the others out.
    pub each: usize,
    /// A connection that is silent for this long is given up.
    pub silence: Duration,
}

pub struct Reply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

pub struct Request {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    from: IpAddr,
    length: u64,
    body: Body,
}

/// What follows the head: first what was read with it, then the rest.
struct Body {
    stream: TcpStream,
    early: io::Cursor<Vec<u8>>,
    left: u64,
    /// The device waits for our word before it sends (`Expect: 100-continue`).
    waits: bool,
}

impl Read for Body {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let most = usize::try_from(self.left).unwrap_or(usize::MAX).min(buffer.len());
        if most == 0 {
            return Ok(0);
        }
        if std::mem::take(&mut self.waits) {
            self.stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        }
        let mut count = self.early.read(&mut buffer[..most])?;
        if count == 0 {
            count = self.stream.read(&mut buffer[..most])?;
        }
        if count == 0 {
            // Closed before all of it came.
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= count as u64;
        Ok(count)
    }
}

impl Request {
    pub fn method(&self) -> &str {
        &self.method
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// Empty when it is not there.
    pub fn header(&self, name: &str) -> &str {
        let found = self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name));
        found.map_or("", |(_, value)| value)
    }

    pub fn from(&self) -> IpAddr {
        self.from
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn body(&mut self) -> &mut dyn Read {
        &mut self.body
    }

    pub fn answer(self, reply: &Reply) {
        self.answer_from(reply.status, &reply.headers, reply.body.len() as u64, &mut &*reply.body);
    }

    /// The connection may be gone, and then there is nobody to tell.
    pub fn answer_from(self, status: u16, headers: &[(&'static str, String)], length: u64, body: &mut dyn Read) {
        let head_only = self.method == "HEAD";
        let mut stream = self.body.stream;
        let _ = write_reply(&mut stream, status, headers, length, (!head_only).then_some(body));
        // Closing while the device still sends would make its system throw our answer away.
        let _ = stream.shutdown(Shutdown::Write);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
        let until = Instant::now() + LINGER;
        let mut rest = [0; 16 * 1024];
        while Instant::now() < until && matches!(stream.read(&mut rest), Ok(1..)) {}
    }
}

fn write_reply(
    stream: &mut TcpStream,
    status: u16,
    headers: &[(&'static str, String)],
    length: u64,
    body: Option<&mut dyn Read>,
) -> io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Length: {length}\r\nConnection: close\r\n",
        word(status)
    );
    for (name, value) in headers {
        // A line break would start a header of someone else's choice.
        let safe: String = value.chars().filter(|c| !c.is_control()).collect();
        head += &format!("{name}: {safe}\r\n");
    }
    head += "\r\n";
    stream.write_all(head.as_bytes())?;
    if let Some(body) = body {
        let mut buffer = vec![0; 64 * 1024];
        let mut left = length;
        while left > 0 {
            let most = usize::try_from(left).unwrap_or(usize::MAX).min(buffer.len());
            let count = body.read(&mut buffer[..most])?;
            if count == 0 {
                // The file got shorter. Stop here, so the device sees that it is not complete.
                return stream.shutdown(Shutdown::Both);
            }
            stream.write_all(&buffer[..count])?;
            left -= count as u64;
        }
    }
    stream.flush()
}

fn word(status: u16) -> &'static str {
    match status {
        200 => "OK",
        206 => "Partial Content",
        503 => "Busy",
        400.. => "Refused",
        _ => "Answer",
    }
}

type Open = Arc<Mutex<HashMap<IpAddr, usize>>>;

fn lock(open: &Open) -> MutexGuard<'_, HashMap<IpAddr, usize>> {
    open.lock().unwrap_or_else(|e| e.into_inner())
}

/// One place among the connections, given back at the end.
struct Place(Open, IpAddr);

impl Place {
    fn take(open: &Open, from: IpAddr, limits: Limits) -> Option<Self> {
        let mut all = lock(open);
        let mine = all.get(&from).copied().unwrap_or(0);
        if mine >= limits.each || all.values().sum::<usize>() >= limits.connections {
            return None;
        }
        all.insert(from, mine + 1);
        Some(Self(open.clone(), from))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut all = lock(&self.0);
        if let Some(count) = all.get_mut(&self.1) {
            *count -= 1;
            if *count == 0 {
                all.remove(&self.1);
            }
        }
    }
}

/// Answer requests, each on its own thread, until `stop` is true.
pub fn run(
    listener: &TcpListener,
    limits: Limits,
    stop: &AtomicBool,
    handle: impl Fn(Request) + Send + Sync + 'static,
) -> io::Result<()> {
    // Waiting in small steps, because nothing else ends a waiting `accept` when
    // the network address is gone. Quick steps while there is something to do.
    listener.set_nonblocking(true)?;
    let (open, handle) = (Open::default(), Arc::new(handle));
    let mut busy_until = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let Ok((stream, from)) = listener.accept() else {
            let quick = Instant::now() < busy_until;
            std::thread::sleep(Duration::from_millis(if quick { 2 } else { 50 }));
            continue;
        };
        busy_until = Instant::now() + Duration::from_secs(2);
        // Too many: closed without a word, which costs us nothing.
        let Some(place) = Place::take(&open, from.ip().to_canonical(), limits) else {
            continue;
        };
        let handle = handle.clone();
        let started = std::thread::Builder::new().spawn(move || {
            let _place = place;
            match read(stream, from.ip().to_canonical(), limits.silence) {
                Ok(request) => handle(request),
                Err(Some((mut stream, status))) => {
                    let _ = write_reply(&mut stream, status, &[], 0, None);
                }
                Err(None) => {}
            }
        });
        if let Err(e) = started {
            eprintln!("Windows gave no thread for a connection: {e}");
        }
    }
    Ok(())
}

/// The head of a request. An error has a status when it is worth telling.
fn read(mut stream: TcpStream, from: IpAddr, silence: Duration) -> Result<Request, Option<(TcpStream, u16)>> {
    let until = Instant::now() + HEAD_TIME.min(silence);
    let mut head = Vec::new();
    let mut buffer = [0; 4 * 1024];
    stream.set_nonblocking(false).map_err(|_| None)?;
    stream.set_write_timeout(Some(silence)).map_err(|_| None)?;
    let end = loop {
        let left = until.saturating_duration_since(Instant::now());
        // Zero would mean "wait forever".
        if left < Duration::from_millis(1) || stream.set_read_timeout(Some(left)).is_err() {
            return Err(None);
        }
        let Ok(count @ 1..) = stream.read(&mut buffer) else {
            return Err(None);
        };
        // The end can be split over two reads.
        let look_from = head.len().saturating_sub(3);
        head.extend_from_slice(&buffer[..count]);
        if let Some(at) = head[look_from..].windows(4).position(|w| w == b"\r\n\r\n") {
            break look_from + at;
        }
        if head.len() > HEAD {
            return Err(Some((stream, 431)));
        }
    };
    let early = head.split_off(end + 4);
    let Some((method, url, headers)) = parse(&head[..end]) else {
        return Err(Some((stream, 400)));
    };
    let header = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| &**v)
    };
    // Digits only: `parse` alone would also take "+5".
    let length = match header("Content-Length") {
        None => Some(0),
        Some(text) if text.bytes().all(|b| b.is_ascii_digit()) => text.parse().ok(),
        Some(_) => None,
    };
    let (Some(length), None) = (length, header("Transfer-Encoding")) else {
        return Err(Some((stream, 400)));
    };
    let waits = header("Expect").is_some_and(|e| e.eq_ignore_ascii_case("100-continue"));
    if stream.set_read_timeout(Some(silence)).is_err() {
        return Err(None);
    }
    Ok(Request {
        method,
        url,
        headers,
        from,
        length,
        body: Body {
            stream,
            early: io::Cursor::new(early),
            left: length,
            waits,
        },
    })
}

type Head = (String, String, Vec<(String, String)>);

fn parse(head: &[u8]) -> Option<Head> {
    let mut lines = std::str::from_utf8(head).ok()?.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, url, version) = (first.next()?, first.next()?, first.next()?);
    if first.next().is_some() || !url.starts_with('/') || !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
        return None;
    }
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines {
        let (name, value) = line.split_once(':')?;
        let fine = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
        if !fine || value.chars().any(|c| c.is_control() && c != '\t') {
            return None;
        }
        // Twice the same one: which counts? Browsers never do this for these.
        let once = ["Host", "Content-Length", "Authorization", "Cookie"];
        let twice = headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
        if twice && once.iter().any(|o| o.eq_ignore_ascii_case(name)) {
            return None;
        }
        headers.push((name.into(), value.trim().into()));
    }
    Some((method.into(), url.into(), headers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;

    const SMALL: Limits = Limits {
        connections: 8,
        each: 4,
        silence: Duration::from_millis(600),
    };

    /// Answers with what it understood.
    fn start() -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            run(&listener, SMALL, &AtomicBool::new(false), |mut r| {
                let mut body = Vec::new();
                let whole = r.url() == "/early" || r.body().read_to_end(&mut body).is_ok();
                let body =
                    format!("{} {} {} {whole}", r.method(), r.url(), String::from_utf8_lossy(&body)).into_bytes();
                let evil = ("X-Test", "a\r\nX-Evil: b".to_owned());
                r.answer(&Reply {
                    status: 200,
                    headers: vec![evil],
                    body,
                });
            })
        });
        address
    }

    fn send(to: SocketAddr, parts: &[&[u8]]) -> String {
        let mut s = TcpStream::connect(to).unwrap();
        for part in parts {
            if s.write_all(part).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn requests_arrive_whole_however_they_are_cut() {
        let to = start();
        let got = send(
            to,
            &[
                b"PUT /a?b=1 HTTP/1.1\r\nHost: x\r\ncontent-LENGTH: 5\r",
                b"\n\r\nhe",
                b"llo and more",
            ],
        );
        assert!(
            got.starts_with("HTTP/1.1 200") && got.ends_with("PUT /a?b=1 hello true"),
            "{got}"
        );
        assert!(
            got.contains("X-Test: aX-Evil: b\r\n"),
            "no header of someone else's choice: {got}"
        );
        let got = send(to, &[b"HEAD / HTTP/1.1\r\n\r\n"]);
        assert!(got.contains("Content-Length: 12") && got.ends_with("\r\n\r\n"), "{got}");
        let got = send(
            to,
            &[
                b"PUT / HTTP/1.1\r\nExpect: 100-continue\r\nContent-Length: 2\r\n\r\n",
                b"ok",
            ],
        );
        assert!(
            got.starts_with("HTTP/1.1 100") && got.ends_with("PUT / ok true"),
            "{got}"
        );
        // Fewer bytes than promised.
        let got = send(to, &[b"PUT / HTTP/1.1\r\nContent-Length: 9\r\n\r\nabc"]);
        assert!(got.ends_with("abc false"), "{got}");
    }

    #[test]
    fn the_answer_arrives_even_when_the_body_was_not_read() {
        let to = start();
        let big = vec![b'x'; 3_000_000];
        let got = send(to, &[b"PUT /early HTTP/1.1\r\nContent-Length: 3000000\r\n\r\n", &big]);
        assert!(got.starts_with("HTTP/1.1 200"), "{got}");
    }

    #[test]
    fn unclear_requests_are_refused() {
        let to = start();
        for bad in [
            "GET / HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2",
            "GET / HTTP/1.1\r\nHost: a\r\nhost: b",
            "GET / HTTP/1.1\r\nContent-Length: +5",
            "GET / HTTP/1.1\r\nContent-Length: 99999999999999999999999",
            "PUT / HTTP/1.1\r\nTransfer-Encoding: chunked",
            "GET / HTTP/1.1\r\nA : b",
            "GET / HTTP/1.1\r\n folded: b",
            "GET / HTTP/1.1\r\nA: b\nC: d",
            "GET http://x/ HTTP/1.1",
            "GET / extra HTTP/1.1",
            "GET / HTTP/2",
            "GET /",
            "\0\u{1}",
        ] {
            let got = send(to, &[bad.as_bytes(), b"\r\n\r\n"]);
            assert!(got.starts_with("HTTP/1.1 400"), "{bad:?}: {got}");
        }
    }

    #[test]
    fn an_endless_head_is_cut_off() {
        let to = start();
        let mut s = TcpStream::connect(to).unwrap();
        let sent = (0..100).take_while(|_| s.write_all(&[b'A'; 64 * 1024]).is_ok()).count();
        assert!(sent < 100, "all of it was taken");
    }

    #[test]
    fn slow_and_silent_connections_free_their_place() {
        let to = start();
        let ask = || send(to, &[b"GET / HTTP/1.1\r\n\r\n"]);
        let idle: Vec<_> = (0..SMALL.each)
            .map(|_| {
                let mut s = TcpStream::connect(to).unwrap();
                s.write_all(b"GET / HT").unwrap();
                s
            })
            .collect();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(ask(), "", "one address has only so many");
        // One of them keeps dripping. That buys no extra time.
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(150));
            let _ = (&idle[0]).write_all(b"x");
        }
        std::thread::sleep(Duration::from_millis(200));
        for _ in 0..SMALL.each {
            assert!(ask().starts_with("HTTP/1.1 200"));
        }
    }
}
