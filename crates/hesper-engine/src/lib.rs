//! The local link to the streaming engine. See `docs/PROTOCOL.md`.

use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, Write};
use std::net::IpAddr;

pub const PIPE: &str = if TEST_PLACE {
    r"\\.\pipe\hesper-test"
} else {
    r"\\.\pipe\hesper-engine"
};

/// Set while building, a Host for tests gets its own pipe and ports. Then it
/// runs next to an installed Hesper.
pub const TEST_PLACE: bool = option_env!("HESPER_TEST_PLACE").is_some();
pub const PROTOCOL: u32 = 1;
/// Longer lines are refused, so a broken peer can't fill the memory.
const MAX_LINE: u64 = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Message {
    Hello {
        v: u32,
        engine: String,
    },
    Idle {
        at_ms: u64,
    },
    Sample(Sample),
    /// Devices that ask to be paired and wait for their number.
    Waiting {
        devices: Vec<Device>,
    },
    Paired {
        devices: Vec<Device>,
    },
    /// Apps that devices may start.
    Apps {
        apps: Vec<App>,
    },
    /// What came of a `Pair`, `Refuse` or `Forget`, or of a change to the apps.
    Answer(Answer),
    /// The screens that can be streamed, and the number of the one that is.
    Screens {
        names: Vec<String>,
        now: usize,
    },
    /// Part of a text that was copied on the device.
    Clip {
        id: u32,
        part: String,
    },
    #[serde(other)]
    Unknown,
}

/// A device, as the engine knows it. The name comes from the device itself.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    #[serde(default, deserialize_with = "lenient_address")]
    pub address: Option<IpAddr>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct App {
    pub name: String,
    /// Only shows the desktop.
    pub desktop: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Answer {
    pub id: String,
    pub ok: bool,
    #[serde(default)]
    pub why: String,
}

/// Totals since the stream started, so a missed message loses nothing.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Sample {
    pub id: u32,
    pub at_ms: u64,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Most frames a second sent now. Missing from engines that can't change it.
    #[serde(default)]
    pub now_fps: Option<u32>,
    /// Picture size sent now. Missing when the Client or the encoder can't
    /// change it.
    #[serde(default)]
    pub now_width: Option<u32>,
    #[serde(default)]
    pub now_height: Option<u32>,
    /// Whether the device was told that the clipboard is shared. Missing when
    /// it can't share one.
    #[serde(default)]
    pub clipboard: Option<bool>,
    pub codec: u32,
    pub max_kbps: u32,
    pub kbps: u32,
    pub adjustable: bool,
    pub rtt_ms: u32,
    /// How long the Client has said nothing. Missing in older engines.
    #[serde(default)]
    pub silent_ms: u64,
    pub frames_sent: u64,
    pub frames_lost: u64,
    pub bytes_sent: u64,
    /// The part of `bytes_sent` that is picture. Missing in older engines.
    #[serde(default)]
    pub picture_bytes: u64,
    #[serde(default, deserialize_with = "lenient_address")]
    pub peer: Option<IpAddr>,
}

fn lenient_address<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<IpAddr>, D::Error> {
    Ok(String::deserialize(d)?.parse().ok())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Command {
    Bitrate {
        id: u32,
        kbps: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        fps: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        width: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        height: Option<u32>,
    },
    /// Stream another screen. All streams show the same one.
    Screen {
        name: String,
    },
    /// Start or stop sharing the clipboard with this stream.
    Clipboard {
        id: u32,
        on: bool,
    },
    /// Part of a text that was copied on this PC.
    Clip {
        id: u32,
        part: String,
    },
    Pair {
        id: String,
        pin: String,
        name: String,
    },
    Refuse {
        id: String,
    },
    Forget {
        id: String,
    },
    #[serde(rename = "allow-app")]
    AllowApp {
        name: String,
        path: String,
    },
    #[serde(rename = "remove-app")]
    RemoveApp {
        name: String,
    },
}

pub fn codec_name(codec: u32) -> &'static str {
    match codec {
        0 => "H.264",
        1 => "HEVC",
        2 => "AV1",
        _ => "Unknown",
    }
}

/// Read messages and answer each one, until the engine closes the link.
///
/// Reading and answering take turns on one thread on purpose: Windows runs
/// operations on a simple pipe handle one at a time, so a waiting read would
/// block a write. The engine speaks at least once a second.
pub fn talk<L, F, C>(mut reader: L, mut writer: impl Write, mut on_message: F) -> io::Result<()>
where
    L: BufRead,
    F: FnMut(Message) -> C,
    C: IntoIterator<Item = Command>,
{
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = io::Read::take(&mut reader, MAX_LINE).read_until(b'\n', &mut line)?;
        if read == 0 {
            return Ok(());
        }
        if line.last() != Some(&b'\n') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unfinished or oversized message",
            ));
        }
        let Ok(message) = serde_json::from_slice::<Message>(&line) else {
            continue; // A newer engine may say things we don't know yet.
        };
        if let Message::Hello { v, .. } = message {
            if v != PROTOCOL {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("the engine speaks version {v} of the link, this Host speaks {PROTOCOL}"),
                ));
            }
        }
        let mut out = Vec::new();
        for command in on_message(message) {
            serde_json::to_writer(&mut out, &command)?;
            out.push(b'\n');
        }
        if !out.is_empty() {
            writer.write_all(&out)?;
        }
    }
}

/// For tests: accept an engine that does not run as a Windows service.
#[cfg(windows)]
const ANY_ENGINE: &str = "HESPER_TEST_ENGINE";

/// Open the link to the engine on this PC.
///
/// While the engine is stopped, any program could take its place and receive
/// what is copied here. So the link must belong to Windows or its
/// administrators, as that of the installed engine does.
#[cfg(windows)]
pub fn open() -> io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;
    let link = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        // The other side may see who we are, but not act as us.
        .security_qos_flags(SECURITY_IDENTIFICATION.0)
        .open(PIPE)?;
    if std::env::var_os(ANY_ENGINE).is_none() && !belongs_to_windows(&link)? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "another program pretends to be the engine",
        ));
    }
    Ok(link)
}

#[cfg(not(windows))]
pub fn open() -> io::Result<std::fs::File> {
    std::fs::OpenOptions::new().read(true).write(true).open(PIPE)
}

/// Whether the owner is Windows itself or its administrators. A program without
/// those rights can't give something it makes such an owner.
#[cfg(windows)]
fn belongs_to_windows(file: &std::fs::File) -> io::Result<bool> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{LocalFree, HANDLE, HLOCAL};
    use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
    use windows::Win32::Security::{
        IsWellKnownSid, WinBuiltinAdministratorsSid, WinLocalSystemSid, OWNER_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR, PSID,
    };
    let (mut owner, mut about) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
    // SAFETY: the handle is open. `owner` points into `about`, which is freed after its last use.
    unsafe {
        GetSecurityInfo(
            HANDLE(file.as_raw_handle()),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            None,
            Some(&mut about),
        )
        .ok()?;
        let ours = [WinLocalSystemSid, WinBuiltinAdministratorsSid]
            .iter()
            .any(|kind| IsWellKnownSid(owner, *kind).as_bool());
        LocalFree(Some(HLOCAL(about.0)));
        Ok(ours)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn only_windows_and_its_administrators_can_be_the_engine() {
        let windows = std::env::var("SystemRoot").unwrap();
        // Any file has an owner too: one that belongs to Windows, and one of ours.
        let theirs = std::fs::File::open(format!(r"{windows}\win.ini")).unwrap();
        assert!(belongs_to_windows(&theirs).unwrap());
        let path = std::env::temp_dir().join(format!("hesper-owner-{}", std::process::id()));
        let ours = std::fs::File::create(&path).unwrap();
        let answer = belongs_to_windows(&ours);
        std::fs::remove_file(path).unwrap();
        // An elevated administrator makes files that belong to all administrators.
        if std::fs::File::open(format!(r"{windows}\System32\config\SAM")).is_err_and(|e| e.raw_os_error() == Some(5)) {
            assert!(!answer.unwrap());
        }
    }

    const SAMPLE: &str = r#"{"type":"sample","id":3,"at_ms":100,"width":1920,"height":1080,"fps":60,"codec":1,"max_kbps":15000,"kbps":6000,"adjustable":true,"rtt_ms":70,"frames_sent":6,"frames_lost":1,"bytes_sent":75000,"peer":"100.64.0.2","new_field":1}"#;

    fn run(input: &str) -> (io::Result<()>, Vec<Message>, String) {
        let (mut seen, mut out) = (vec![], vec![]);
        let result = talk(input.as_bytes(), &mut out, |m| {
            let reply = matches!(m, Message::Sample(_)).then_some(Command::Bitrate {
                id: 3,
                kbps: 5000,
                fps: None,
                width: None,
                height: None,
            });
            seen.push(m);
            reply
        });
        (result, seen, String::from_utf8(out).unwrap())
    }

    #[test]
    fn reads_samples_and_answers() {
        let hello = r#"{"v":1,"type":"hello","engine":"0.1.0"}"#;
        let (r, seen, out) = run(&format!("{hello}\n{SAMPLE}\n"));
        r.unwrap();
        assert_eq!(out, "{\"type\":\"bitrate\",\"id\":3,\"kbps\":5000}\n");
        let Message::Sample(s) = &seen[1] else { panic!() };
        assert_eq!((s.frames_lost, s.peer), (1, "100.64.0.2".parse().ok()));
    }

    #[test]
    fn a_missing_or_strange_address_is_no_problem() {
        for peer in [r#","peer":"""#, r#","peer":"???""#, ""] {
            let line = SAMPLE.replace(r#","peer":"100.64.0.2""#, peer);
            let (_, seen, _) = run(&format!("{line}\n"));
            let Message::Sample(s) = &seen[0] else { panic!("{peer}") };
            assert_eq!(s.peer, None);
        }
    }

    #[test]
    fn reads_devices_and_answers() {
        let (r, seen, _) = run(concat!(
            r#"{"type":"waiting","devices":[{"id":"a1","name":"roth","address":"::ffff:100.64.0.2"}]}"#,
            "\n",
            r#"{"type":"paired","devices":[{"id":"b2","name":"Phone"}]}"#,
            "\n",
            r#"{"type":"answer","id":"a1","ok":false,"why":"wrong-number"}"#,
            "\n"
        ));
        r.unwrap();
        let Message::Waiting { devices } = &seen[0] else {
            panic!()
        };
        assert!(devices[0].address.is_some());
        let Message::Paired { devices } = &seen[1] else {
            panic!()
        };
        assert_eq!((devices[0].name.as_str(), devices[0].address), ("Phone", None));
        let Message::Answer(answer) = &seen[2] else { panic!() };
        assert!(!answer.ok);
    }

    #[test]
    fn asks_in_the_words_the_engine_knows() {
        let pair = Command::Pair {
            id: "a1".into(),
            pin: "0412".into(),
            name: "Phone".into(),
        };
        assert_eq!(
            serde_json::to_string(&pair).unwrap(),
            r#"{"type":"pair","id":"a1","pin":"0412","name":"Phone"}"#
        );
        let forget = Command::Forget { id: "b2".into() };
        assert_eq!(
            serde_json::to_string(&forget).unwrap(),
            r#"{"type":"forget","id":"b2"}"#
        );
    }

    #[test]
    fn skips_what_it_does_not_understand() {
        let (r, seen, _) = run(&format!("garbage\n{{\"type\":\"later\"}}\n{SAMPLE}\n"));
        r.unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0], Message::Unknown);
    }

    #[test]
    fn refuses_another_version_and_endless_lines() {
        assert!(run("{\"v\":2,\"type\":\"hello\",\"engine\":\"9\"}\n").0.is_err());
        assert!(run(&"x".repeat(100_000)).0.is_err());
    }
}
