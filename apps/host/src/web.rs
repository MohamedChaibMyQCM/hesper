//! The Hesper page, served to this PC only.
//!
//! Other programs and websites must not be able to use it, so every data
//! request needs a random key, and the address must be exactly ours (which
//! stops a website that points its own name at 127.0.0.1).

use crate::Shared;
use hesper_config::Settings;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::json;
use std::io::Read;
use tiny_http::{Header, Method, Request, Response, Server};

const MAX_BODY: u64 = 4 * 1024;

const PAGE: &str = include_str!("../web/index.html");
const STYLE: &str = include_str!("../web/style.css");
const SCRIPT: &str = include_str!("../web/app.js");
const ICON: &str = include_str!("../../../logo/svg/hesper-app-icon.svg");
const FONT: &[u8] = include_bytes!("../../../site/fonts/hanken-grotesk-400-800-latin.woff2");

/// What both pages use.
pub struct Page;

impl Page {
    pub const STYLE: (&[u8], &str) = (STYLE.as_bytes(), "text/css; charset=utf-8");
    pub const ICON: (&[u8], &str) = (ICON.as_bytes(), "image/svg+xml");
    pub const FONT: (&[u8], &str) = (FONT, "font/woff2");
}

pub type Reply = Response<std::io::Cursor<Vec<u8>>>;

pub fn run(server: &Server, port: u16, key: &str, shared: &Shared) {
    for mut request in server.incoming_requests() {
        let reply = answer(&mut request, port, key, shared);
        let _ = request.respond(reply); // The page may already be closed.
    }
}

pub fn header<'a>(request: &'a Request, name: &'static str) -> &'a str {
    request
        .headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map_or("", |h| h.value.as_str())
}

/// Compare without revealing how many characters were right.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

fn answer(request: &mut Request, port: u16, key: &str, shared: &Shared) -> Reply {
    if header(request, "Host") != format!("127.0.0.1:{port}") {
        return problem(403, "Wrong address.");
    }
    let path = request.url().split('?').next().unwrap_or("").to_owned();
    if !path.starts_with("/api/") {
        return match (request.method(), path.as_str()) {
            (Method::Get, "/") => answer_with(PAGE.as_bytes(), "text/html; charset=utf-8"),
            (Method::Get, "/style.css") => answer_with(Page::STYLE.0, Page::STYLE.1),
            (Method::Get, "/app.js") => answer_with(SCRIPT.as_bytes(), "text/javascript; charset=utf-8"),
            (Method::Get, "/icon.svg") => answer_with(Page::ICON.0, Page::ICON.1),
            (Method::Get, "/hanken.woff2") => answer_with(Page::FONT.0, Page::FONT.1),
            _ => problem(404, "Not found."),
        };
    }
    if !same(header(request, "Authorization"), &format!("Bearer {key}")) {
        return problem(401, "Open Hesper again from this PC.");
    }
    match (request.method().clone(), path.as_str()) {
        (Method::Get, "/api/state") => json(200, &shared.state()),
        (Method::Get, "/api/report") => {
            answer_with(crate::report::write(shared).as_bytes(), "text/plain; charset=utf-8")
        }
        (Method::Put, "/api/settings") => match read_json::<Settings>(request) {
            Some(settings) => done(shared.brain().set_settings(settings)),
            None => problem(400, "Those settings could not be read."),
        },
        // The engine does the work. What came of it is in the state, a moment later.
        (Method::Post, "/api/devices") => match read_json::<AboutDevice>(request) {
            Some(AboutDevice::Pair { id, pin, name }) => done(shared.brain().devices_mut().pair(&id, &pin, &name)),
            Some(AboutDevice::Refuse { id }) => done(shared.brain().devices_mut().refuse(&id)),
            Some(AboutDevice::Forget { id }) => done(shared.brain().devices_mut().forget(&id)),
            None => problem(400, "That request could not be read."),
        },
        #[cfg(windows)]
        (Method::Post, "/api/files") => match read_json::<AboutFiles>(request) {
            Some(AboutFiles::Invite) => done(shared.files.invite()),
            Some(AboutFiles::Close) => {
                shared.files.stop_inviting();
                done(Ok(()))
            }
            Some(AboutFiles::Show) => done(shared.files.show_folder()),
            Some(AboutFiles::Remove { id }) => done(crate::files::remove(shared, &id)),
            None => problem(400, "That request could not be read."),
        },
        (Method::Delete, "/api/sessions") => match shared.brain().store().clear_sessions() {
            Ok(()) => json(200, &json!({ "ok": true })),
            Err(e) => problem(500, &format!("The history could not be cleared: {e}")),
        },
        _ => problem(404, "Not found."),
    }
}

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
enum AboutDevice {
    Pair { id: String, pin: String, name: String },
    Refuse { id: String },
    Forget { id: String },
}

#[cfg(windows)]
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
enum AboutFiles {
    Invite,
    Close,
    Show,
    Remove { id: String },
}

pub fn read_json<T: DeserializeOwned>(request: &mut Request) -> Option<T> {
    let mut body = Vec::new();
    request.as_reader().take(MAX_BODY).read_to_end(&mut body).ok()?;
    // Only a JSON object: serde would also read `[]` as "all defaults".
    let object: serde_json::Map<_, _> = serde_json::from_slice(&body).ok()?;
    serde_json::from_value(object.into()).ok()
}

fn done(result: Result<(), String>) -> Reply {
    match result {
        Ok(()) => json(200, &json!({ "ok": true })),
        Err(why) => problem(400, &why),
    }
}

pub fn answer_with(body: &[u8], kind: &str) -> Reply {
    with_headers(Response::from_data(body), kind)
}

pub fn json(status: u16, value: &serde_json::Value) -> Reply {
    with_headers(
        Response::from_data(value.to_string()).with_status_code(status),
        "application/json",
    )
}

pub fn problem(status: u16, why: &str) -> Reply {
    json(status, &json!({ "error": why }))
}

fn with_headers(mut reply: Reply, kind: &str) -> Reply {
    for (name, value) in [
        ("Content-Type", kind),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        (
            "Content-Security-Policy",
            "default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        ),
    ] {
        reply.add_header(Header::from_bytes(name, value).expect("fixed header names and values are valid"));
    }
    reply
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpStream;
    use std::sync::Arc;

    fn start() -> (u16, Arc<Shared>) {
        let server = Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let shared = Arc::new(Shared::new(hesper_config::Store::in_memory().unwrap()));
        let theirs = shared.clone();
        std::thread::spawn(move || run(&server, port, "secret", &theirs));
        (port, shared)
    }

    fn ask(port: u16, first: &str, host: &str, key: &str, body: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "{first} HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {key}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn data_needs_the_key_and_the_right_address() {
        let (port, _) = start();
        let us = format!("127.0.0.1:{port}");
        assert!(ask(port, "GET /", &us, "", "").starts_with("HTTP/1.1 200"));
        assert!(ask(port, "GET /api/state", &us, "secret", "").starts_with("HTTP/1.1 200"));
        for key in ["", "secre", "Secret", "secret1"] {
            assert!(ask(port, "GET /api/state", &us, key, "").starts_with("HTTP/1.1 401"));
            assert!(ask(port, "GET /api/report", &us, key, "").starts_with("HTTP/1.1 401"));
        }
        for host in ["evil.example", "localhost", &format!("evil.example:{port}")] {
            assert!(ask(port, "GET /api/state", host, "secret", "").starts_with("HTTP/1.1 403"));
        }
        assert!(ask(port, "GET /../Cargo.toml", &us, "secret", "").starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn devices_are_answered_only_with_the_key() {
        let (port, shared) = start();
        shared
            .brain()
            .on_message(crate::devices::tests::waiting("a1", "Pixel"), 0);
        let us = format!("127.0.0.1:{port}");
        let post = |key: &str, body: &str| ask(port, "POST /api/devices", &us, key, body);
        let pair = r#"{"do":"pair","id":"a1","pin":"0412","name":"Pixel"}"#;
        assert!(post("wrong!", pair).starts_with("HTTP/1.1 401"));
        for bad in [
            "",
            "{}",
            r#"{"do":"open","id":"a1"}"#,
            r#"{"do":"pair","id":"a1"}"#,
            r#"{"do":"pair","id":"a1","pin":"12","name":"Pixel"}"#,
            r#"{"do":"forget","id":"a1"}"#,
        ] {
            assert!(post("secret", bad).starts_with("HTTP/1.1 400"), "{bad}");
        }
        assert_eq!(shared.brain().devices_mut().next_command(), None);
        assert!(post("secret", pair).starts_with("HTTP/1.1 200"));
        assert!(shared.brain().devices_mut().next_command().is_some());
        // The number never comes back out.
        assert!(!ask(port, "GET /api/state", &us, "secret", "").contains("0412"));
    }

    #[test]
    fn settings_are_checked_before_they_are_kept() {
        let (port, shared) = start();
        let us = format!("127.0.0.1:{port}");
        let put = |body: &str| ask(port, "PUT /api/settings", &us, "secret", body);
        assert!(put(r#"{"adaptive":true,"limit_kbps":8000}"#).starts_with("HTTP/1.1 200"));
        assert_eq!(shared.brain().settings().limit_kbps, 8_000);
        for bad in [
            r#"{"limit_kbps":5}"#,
            r#"{"limit_kbps":-1}"#,
            r#"{"other":1}"#,
            "",
            "[]",
        ] {
            assert!(put(bad).starts_with("HTTP/1.1 400"), "{bad}");
        }
        assert!(put(&" ".repeat(100_000)).contains("400"));
        assert_eq!(shared.brain().settings().limit_kbps, 8_000);
    }
}
