//! Joins the Host on Windows to a Hesper engine in WSL, for tests.
//!
//! `cargo run -p hesper-host --example link_to_wsl <distribution> <socket>`

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    use std::io::{Read, Write};
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::process::{Command, Stdio};
    use windows::core::w;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PeekNamedPipe, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    };

    let mut words = std::env::args().skip(1);
    let (Some(distribution), Some(path)) = (words.next(), words.next()) else {
        panic!("Usage: link_to_wsl <distribution> <socket>");
    };
    // SAFETY: a new pipe handle, owned by the File from here on.
    let mut pipe = unsafe {
        let handle = CreateNamedPipeW(
            if hesper_engine::TEST_PLACE {
                w!(r"\\.\pipe\hesper-test")
            } else {
                w!(r"\\.\pipe\hesper-engine")
            },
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
        let _ = ConnectNamedPipe(handle, None);
        std::fs::File::from_raw_handle(handle.0)
    };
    let mut engine = Command::new("wsl.exe")
        .args([
            "-d",
            &distribution,
            "-u",
            "root",
            "--",
            "socat",
            "-",
            &format!("UNIX-CONNECT:{path}"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut to_engine = engine.stdin.take().expect("piped");
    let mut from_engine = engine.stdout.take().expect("piped");
    let (news, arrived) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(n @ 1..) = from_engine.read(&mut chunk) {
            if news.send(chunk[..n].to_vec()).is_err() {
                return;
            }
        }
    });
    // One thread for the pipe: Windows runs its operations one at a time.
    loop {
        match arrived.recv_timeout(std::time::Duration::from_millis(10)) {
            Ok(chunk) => pipe.write_all(&chunk)?,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => return Ok(()),
        }
        let mut ready = 0u32;
        // SAFETY: the handle is open and `ready` is valid for writing.
        unsafe { PeekNamedPipe(HANDLE(pipe.as_raw_handle()), None, 0, None, Some(&mut ready), None) }?;
        if ready > 0 {
            let mut chunk = vec![0; ready as usize];
            pipe.read_exact(&mut chunk)?;
            to_engine.write_all(&chunk)?;
            to_engine.flush()?;
        }
    }
}
