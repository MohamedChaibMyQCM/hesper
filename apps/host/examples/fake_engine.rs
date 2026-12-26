//! A stand-in for the streaming engine, to try the Host without a stream.
//!
//! It opens the same local link and plays a connection that drops from
//! 40 to 4 Mbps after 20 seconds, then comes back after 50. No video is sent.
//!
//! `cargo run -p hesper-host --example fake_engine`

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    use std::io::{Read, Write};
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::time::Duration;
    use windows::core::w;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PeekNamedPipe, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    };

    let seconds: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(75);
    let peer = std::env::args().nth(2).unwrap_or_default();
    // SAFETY: a new pipe handle, owned by the File from here on.
    let mut pipe = unsafe {
        let handle = CreateNamedPipeW(
            w!(r"\\.\pipe\hesper-engine"),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            65_536,
            65_536,
            0,
            None,
        );
        if handle.is_invalid() {
            return Err(std::io::Error::last_os_error());
        }
        println!("Waiting for the Host");
        let _ = ConnectNamedPipe(handle, None);
        std::fs::File::from_raw_handle(handle.0)
    };
    writeln!(pipe, r#"{{"v":1,"type":"hello","engine":"simulation"}}"#)?;
    let mut screen = 0;
    let screens =
        |now: usize| format!(r#"{{"type":"screens","names":["\\\\.\\DISPLAY1","\\\\.\\DISPLAY5"],"now":{now}}}"#);
    writeln!(pipe, "{}", screens(screen))?;

    let mut fps = 60u64;
    let (mut kbps, mut sent, mut lost, mut bytes) = (20_000u64, 0u64, 0u64, 0u64);
    let mut pending = String::new();
    let (mut lost_before, mut worst) = (0, 0.0f64);
    for tick in 1..=seconds * 10 {
        let at = tick * 100;
        let room = if (20_000..50_000).contains(&at) { 4_000 } else { 40_000 };
        sent += fps / 10;
        bytes += kbps * 1_200 / 1_000 * 100 / 8; // 20% repair data
        let over = (kbps * 1_200 / 1_000).saturating_sub(room) as f64 / room as f64;
        lost += (over * 12.0).ceil().min((fps / 10) as f64) as u64;
        writeln!(
            pipe,
            r#"{{"type":"sample","id":1,"at_ms":{at},"width":1920,"height":1080,"fps":60,"now_fps":{fps},"codec":1,"max_kbps":20000,"kbps":{kbps},"adjustable":true,"rtt_ms":{},"frames_sent":{sent},"frames_lost":{lost},"bytes_sent":{bytes},"peer":"{peer}"}}"#,
            68 + tick % 7
        )?;
        std::thread::sleep(Duration::from_millis(100));
        let mut ready = 0u32;
        // SAFETY: the handle is open and `ready` is valid for writing.
        unsafe { PeekNamedPipe(HANDLE(pipe.as_raw_handle()), None, 0, None, Some(&mut ready), None) }?;
        let mut chunk = vec![0; ready as usize];
        pipe.read_exact(&mut chunk)?;
        pending.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(end) = pending.find('\n') {
            let line: String = pending.drain(..=end).collect();
            let number = |name: &str| -> Option<u64> {
                let rest = line.split(&format!("\"{name}\":")).nth(1)?;
                rest.split([',', '}']).next()?.parse().ok()
            };
            if line.contains(r#""type":"screen""#) {
                screen = usize::from(line.contains("DISPLAY5"));
                writeln!(pipe, "{}", screens(screen))?;
            }
            kbps = number("kbps").unwrap_or(kbps);
            fps = number("fps").unwrap_or(fps);
        }
        if tick % 10 == 0 {
            let share = (lost - lost_before) as f64 / fps as f64;
            lost_before = lost;
            worst = worst.max(share);
            println!(
                "{:>3} s  room {room:>5}  bitrate {kbps:>5}  {fps:>3} fps  lost {:>3.0}%",
                at / 1000,
                share * 100.0
            );
        }
    }
    println!("Lost {lost} of {sent} frames; worst second {:.0}%", worst * 100.0);
    Ok(())
}
