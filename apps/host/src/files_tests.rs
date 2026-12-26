use super::*;
use std::io::Write;
use std::net::TcpStream;

struct Pc {
    port: u16,
    shared: Arc<Shared>,
    folder: PathBuf,
    stop: Arc<AtomicBool>,
}

impl Pc {
    fn new(silence: Duration) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("hesper-page-{}-{n}", std::process::id()));
        let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = server.local_addr().unwrap();
        let shared = Arc::new(Shared::new(hesper_config::Store::in_memory().unwrap()));
        let stop = Arc::new(AtomicBool::new(false));
        let open = Open {
            shelf: Arc::new(Shelf::open(&folder).unwrap()),
            address,
            stop: stop.clone(),
        };
        *lock(&shared.files.open) = Some(open.clone());
        let theirs = shared.clone();
        std::thread::spawn(move || run(&server, silence, &theirs, open));
        Self {
            port: address.port(),
            shared,
            folder,
            stop,
        }
    }

    /// Head and body of the answer.
    fn ask(&self, first: &str, headers: &str, body: &[u8]) -> (String, Vec<u8>) {
        let host = format!("127.0.0.1:{}", self.port);
        self.ask_at(&host, first, headers, body)
    }

    fn ask_at(&self, host: &str, first: &str, headers: &str, body: &[u8]) -> (String, Vec<u8>) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        let length = body.len();
        write!(
            s,
            "{first} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {length}\r\nConnection: close\r\n{headers}\r\n"
        )
        .unwrap();
        s.write_all(body).unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        let split = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(out.len());
        let body = out.get(split + 4..).unwrap_or_default().to_vec();
        (String::from_utf8_lossy(&out[..split]).into_owned(), body)
    }

    /// Join with the code from the PC. Gives the headers a device then sends.
    fn join(&self) -> String {
        self.shared.files.invite().unwrap();
        let code = self.shared.files.view()["invitation"]["code"]
            .as_str()
            .unwrap()
            .to_owned();
        let (head, _) = self.ask(
            "POST /api/join",
            "X-Hesper: 1\r\n",
            format!(r#"{{"code":"{code}"}}"#).as_bytes(),
        );
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        let cookie = head.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap();
        assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
        format!(
            "X-Hesper: 1\r\nCookie: other=1; {}\r\n",
            cookie.split(';').next().unwrap()
        )
    }

    fn begin(&self, me: &str, name: &str, size: usize) -> Value {
        let body = json!({ "name": name, "size": size, "modified": 1 }).to_string();
        let (head, body) = self.ask("POST /api/uploads", me, body.as_bytes());
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        serde_json::from_slice(&body).unwrap()
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn status(answer: &(String, Vec<u8>)) -> &str {
    answer.0.get(9..12).unwrap_or("none")
}

#[test]
fn nothing_works_without_joining() {
    let pc = Pc::new(SILENCE);
    std::fs::write(pc.folder.join("a.txt"), "secret").unwrap();
    let all = [
        "GET /api/files",
        "GET /files/a.txt",
        "HEAD /files/a.txt",
        "POST /api/uploads",
        "PUT /api/uploads/1?at=0",
        "DELETE /api/uploads/1",
        "POST /api/leave",
        "GET /api/state",
        "GET /app.js",
    ];
    for first in all {
        for cookie in [
            "",
            "Cookie: hesper-files=\r\n",
            "Cookie: hesper-files=0011223344556677.00\r\n",
        ] {
            let answer = pc.ask(first, &format!("X-Hesper: 1\r\n{cookie}"), b"{}");
            assert_eq!(status(&answer), "401", "{first}");
            assert!(!String::from_utf8_lossy(&answer.1).contains("secret"));
        }
    }
    assert_eq!(status(&pc.ask("GET /", "", b"")), "200");
    for host in ["evil.example", "localhost", "127.0.0.1"] {
        assert_eq!(status(&pc.ask_at(host, "GET /", "", b"")), "403");
    }
    // A code that was never made, and no code at all.
    assert_eq!(
        status(&pc.ask("POST /api/join", "X-Hesper: 1\r\n", br#"{"code":"00000000"}"#)),
        "403"
    );
    assert_eq!(status(&pc.ask("POST /api/join", "X-Hesper: 1\r\n", b"[]")), "400");
}

#[test]
fn another_website_cannot_use_the_device() {
    let pc = Pc::new(SILENCE);
    let me = pc.join();
    let without = me.replace("X-Hesper: 1\r\n", "");
    for first in [
        "POST /api/uploads",
        "POST /api/leave",
        "DELETE /api/uploads/1",
        "PUT /api/uploads/1?at=0",
    ] {
        assert_eq!(status(&pc.ask(first, &without, b"{}")), "403", "{first}");
    }
    // And we never agree to let another page send that header.
    let (head, _) = pc.ask("OPTIONS /api/uploads", "Origin: http://evil.example\r\n", b"");
    assert!(!head.to_lowercase().contains("access-control"), "{head}");
}

#[test]
fn files_arrive_whole_and_come_back_whole() {
    let pc = Pc::new(SILENCE);
    let me = pc.join();
    let bytes: Vec<u8> = (0..3_000_000u32).map(|i| (i * 31 % 253) as u8).collect();
    let name = "Été à la mer صورة 100%.jpg";
    let begun = pc.begin(&me, name, bytes.len());
    let id = &begun["id"];
    let first = pc.ask(&format!("PUT /api/uploads/{id}?at=0"), &me, &bytes[..2_000_000]);
    assert_eq!(status(&first), "200");
    let wrong = pc.ask(&format!("PUT /api/uploads/{id}?at=5"), &me, &bytes[5..10]);
    assert_eq!(status(&wrong), "409");
    assert!(String::from_utf8_lossy(&wrong.1).contains("2000000"));
    pc.ask(&format!("PUT /api/uploads/{id}?at=2000000"), &me, &bytes[2_000_000..]);
    assert_eq!(std::fs::read(pc.folder.join(name)).unwrap(), bytes);

    let get = format!("GET /files/{}", encode(name));
    let (head, body) = pc.ask(&get, &me, b"");
    assert!(head.starts_with("HTTP/1.1 200") && body == bytes);
    assert!(
        head.contains("Content-Length: 3000000") && head.contains("attachment"),
        "{head}"
    );
    let (head, body) = pc.ask(&get, &format!("{me}Range: bytes=2999990-\r\n"), b"");
    assert!(
        head.starts_with("HTTP/1.1 206") && head.contains("bytes 2999990-2999999/3000000"),
        "{head}"
    );
    assert_eq!(body, bytes[2_999_990..]);
    // The file changed since the first part: all of it again.
    let (head, _) = pc.ask(&get, &format!("{me}Range: bytes=10-\r\nIf-Range: \"old\"\r\n"), b"");
    assert!(head.starts_with("HTTP/1.1 200"));
    assert_eq!(
        status(&pc.ask(&get, &format!("{me}Range: bytes=3000000-\r\n"), b"")),
        "416"
    );
}

#[test]
fn a_device_cannot_leave_the_folder() {
    let pc = Pc::new(SILENCE);
    let me = pc.join();
    let outside = pc.folder.with_extension("txt");
    std::fs::write(&outside, "secret").unwrap();
    let file = outside.file_name().unwrap().to_str().unwrap();
    for path in [
        format!("/files/../{file}"),
        format!("/files/..%2F{file}"),
        format!("/files/..%5C{file}"),
        format!("/files/%2e%2e/{file}"),
        "/files/C:%5CWindows%5Cwin.ini".into(),
        "/files/".into(),
        "/files/.".into(),
        "/files/%00".into(),
        "/files/%FF%FE".into(),
    ] {
        let answer = pc.ask(&format!("GET {path}"), &me, b"");
        assert_eq!(status(&answer), "404", "{path}");
    }
    let begun = pc.begin(&me, &format!("../{file}"), 4);
    pc.ask(&format!("PUT /api/uploads/{}?at=0", begun["id"]), &me, b"evil");
    assert_eq!(std::fs::read(&outside).unwrap(), b"secret");
    assert_eq!(std::fs::read(pc.folder.join(file)).unwrap(), b"evil");
    std::fs::remove_file(outside).unwrap();
    for bad in [
        "PUT /api/uploads/1",
        "PUT /api/uploads/x?at=0",
        "PUT /api/uploads/1?at=-1",
        "PUT /api/uploads/99?at=0",
    ] {
        assert!(["400", "404"].contains(&status(&pc.ask(bad, &me, b"x"))), "{bad}");
    }
}

#[test]
fn a_silent_connection_is_given_up_and_can_go_on() {
    let pc = Pc::new(Duration::from_millis(400));
    let me = pc.join();
    let id = pc.begin(&me, "a.bin", 100)["id"].clone();
    let mut s = TcpStream::connect(("127.0.0.1", pc.port)).unwrap();
    write!(
        s,
        "PUT /api/uploads/{id}?at=0 HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: 5000\r\n{me}\r\n",
        pc.port
    )
    .unwrap();
    s.write_all(&[7; 40]).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    // The connection is still open here, as when a phone loses its signal.
    let mut answer = Vec::new();
    let _ = s.read_to_end(&mut answer);
    assert_eq!(pc.begin(&me, "a.bin", 100)["received"], 40);
    pc.ask(&format!("PUT /api/uploads/{id}?at=40"), &me, &[8; 60]);
    assert_eq!(std::fs::read(pc.folder.join("a.bin")).unwrap().len(), 100);
}

#[test]
fn a_removed_device_stops_in_the_middle() {
    let pc = Pc::new(SILENCE);
    let me = pc.join();
    std::fs::write(pc.folder.join("big.bin"), vec![1; 4_000_000]).unwrap();
    // Slow enough to be in the middle: 4 MB at 8 Mbps is 4 seconds.
    pc.shared.files.pace.kbps.store(8_000, Ordering::Relaxed);
    let id = pc.shared.files.view()["devices"][0]["id"].as_str().unwrap().to_owned();
    let shared = pc.shared.clone();
    let remover = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        remove(&shared, &id).unwrap();
    });
    let began = Instant::now();
    let (_, body) = pc.ask("GET /files/big.bin", &me, b"");
    remover.join().unwrap();
    assert!(body.len() < 3_000_000, "{} bytes after removal", body.len());
    assert!(began.elapsed() < Duration::from_secs(3));
    assert_eq!(status(&pc.ask("GET /api/files", &me, b"")), "401");
    assert_eq!(known(pc.shared.brain().store()), []);
}

#[test]
fn a_stream_keeps_its_room() {
    let pace = Pace::default();
    let began = Instant::now();
    pace.wait(100_000_000);
    assert!(began.elapsed() < Duration::from_millis(50), "no limit without a stream");
    pace.kbps.store(8_000, Ordering::Relaxed);
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| (0..5).for_each(|_| pace.wait(50_000)));
        }
    });
    let took = began.elapsed().as_millis();
    // Two at once share it: 500 KB at 1 MB a second.
    assert!((450..900).contains(&took), "{took} ms");
}

#[test]
fn parts_of_a_file_are_read_as_the_standard_says() {
    for (text, wanted) in [
        ("", Wanted::All),
        ("bytes=0-9", Wanted::Part(0, 9)),
        ("bytes=90-", Wanted::Part(90, 99)),
        ("bytes=-10", Wanted::Part(90, 99)),
        ("bytes=-1000", Wanted::Part(0, 99)),
        ("bytes=50-5000", Wanted::Part(50, 99)),
        ("bytes=100-", Wanted::Impossible),
        ("bytes=-0", Wanted::Impossible),
        ("bytes=9-3", Wanted::All),
        ("bytes=0-1,5-6", Wanted::All),
        ("bytes=-", Wanted::All),
        ("lines=1-2", Wanted::All),
    ] {
        assert_eq!(range(text, 100), wanted, "{text}");
    }
    assert_eq!(range("bytes=0-", 0), Wanted::Impossible);
}

#[test]
fn names_survive_the_address() {
    for name in ["a b+c%.txt", "صورة.png", "100%25", "🎉#?&"] {
        assert_eq!(decode(&encode(name)), name);
    }
    assert_eq!(decode("%"), "%");
    assert_eq!(decode("%é"), "%é");
    assert_eq!(decode("%+1"), "%+1");
}

#[test]
fn what_a_device_does_is_written_down() {
    let pc = Pc::new(SILENCE);
    pc.shared.files.invite().unwrap();
    let wrong = pc.ask("POST /api/join", "X-Hesper: 1\r\n", br#"{"code":"x"}"#);
    assert_eq!(status(&wrong), "403");
    let me = pc.join();
    let id = pc.begin(&me, "a.txt", 3)["id"].clone();
    pc.ask(&format!("PUT /api/uploads/{id}?at=0"), &me, b"abc");
    // The device missed the answer and asks again.
    assert_eq!(pc.begin(&me, "a.txt", 3)["done"], "a.txt");
    pc.ask("HEAD /files/a.txt", &me, b"");
    pc.ask("GET /files/a.txt", &me, b"");
    pc.ask("GET /files/a.txt", &format!("{me}Range: bytes=1-\r\n"), b"");
    pc.ask("POST /api/leave", &me, b"");
    let events = pc.shared.brain().store().events(50).unwrap();
    let list: Vec<_> = events.iter().rev().map(|e| (e.kind, &*e.who, &*e.what)).collect();
    assert_eq!(
        list,
        [
            (Kind::WrongCode, "Device", ""),
            (Kind::FilesJoined, "Device", ""),
            (Kind::FileReceived, "Device", "a.txt"),
            (Kind::FileTaken, "Device", "a.txt"),
            (Kind::FilesRemoved, "Device", ""),
        ]
    );
    // A report to send to others must not have any of it.
    let report = crate::report::write(&pc.shared);
    assert!(!report.contains("a.txt"), "{report}");
}

#[test]
fn a_promise_of_a_huge_body_costs_nothing() {
    let pc = Pc::new(SILENCE);
    for path in ["GET /", "POST /api/join", "PUT /api/uploads/1?at=0"] {
        let mut s = TcpStream::connect(("127.0.0.1", pc.port)).unwrap();
        write!(
            s,
            "{path} HTTP/1.1\r\nHost: evil\r\nContent-Length: 1000000000000\r\n\r\n"
        )
        .unwrap();
        let mut answer = String::new();
        let _ = s.read_to_string(&mut answer);
        assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    }
    assert_eq!(status(&pc.ask("GET /", "", b"")), "200");
}

#[test]
fn a_device_removed_while_it_asks_cannot_start_a_file() {
    let pc = Pc::new(SILENCE);
    let me = pc.join();
    let id = pc.shared.files.view()["devices"][0]["id"].as_str().unwrap().to_owned();
    let mut s = TcpStream::connect(("127.0.0.1", pc.port)).unwrap();
    let body = r#"{"name":"late.txt","size":0,"modified":1}"#;
    let (first, rest) = body.split_at(10);
    write!(
        s,
        "POST /api/uploads HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: {}\r\n{me}\r\n{first}",
        pc.port,
        body.len()
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    remove(&pc.shared, &id).unwrap();
    s.write_all(rest.as_bytes()).unwrap();
    let mut answer = String::new();
    let _ = s.read_to_string(&mut answer);
    assert!(answer.starts_with("HTTP/1.1 410"), "{answer}");
    assert_eq!(std::fs::read_dir(&pc.folder).unwrap().count(), 0);
}
