use crate::{claimed, system_file, Version, MOST};
use std::path::Path;
use std::process::Command;

/// Where releases are. Always the newest one, under a name that stays the same.
pub const FEED: &str = "https://github.com/MohamedChaibMyQCM/hesper/releases/latest/download/hesper-windows-x64.zip";

/// Windows brings `curl`, with the certificates of Windows.
fn curl(from: &str, to: &Path, most: u64, seconds: u32) -> Result<(), String> {
    let mut command = Command::new(system_file("curl.exe"));
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    }
    let out = command
        // Not the person's own settings file: it could switch the checks off.
        .args(["--disable", "--silent", "--show-error", "--fail", "--location"])
        .args(["--proto", "=https", "--max-redirs", "5", "--connect-timeout", "15"])
        .args(["--user-agent", "Hesper"])
        .args(["--max-filesize", &most.to_string(), "--max-time", &seconds.to_string()])
        .arg("--output")
        .arg(to)
        .arg(from)
        .output()
        .map_err(|e| format!("The download could not start: {e}"))?;
    match out.status.code() {
        Some(0) => Ok(()),
        Some(22) => Err("There is no published release yet.".into()),
        Some(5..=7 | 28 | 35) => Err("The internet, or the place with the updates, does not answer.".into()),
        Some(63) => Err("The download is too large to be real.".into()),
        _ => Err(format!(
            "The download failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )),
    }
}

/// The newest version and its signature. Not checked yet: that needs the file.
pub fn latest(feed: &str, folder: &Path) -> Result<(Version, String), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{} can't be used: {e}", folder.display()))?;
    let file = folder.join("signature.new");
    let _ = std::fs::remove_file(&file);
    curl(&format!("{feed}.minisig"), &file, 64 * 1024, 30)?;
    let signature = std::fs::read_to_string(&file).unwrap_or_default();
    let _ = std::fs::remove_file(&file);
    let version = claimed(&signature).ok_or("The answer about updates can't be read.")?;
    Ok((version, signature))
}

pub fn download(feed: &str, to: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(to);
    curl(feed, to, MOST, 30 * 60)
}
