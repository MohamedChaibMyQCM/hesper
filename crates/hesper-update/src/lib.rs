//! Updates: only what was signed with Hesper's key, only forwards, and with a
//! way back.
//!
//! The person's own Hesper looks for an update and downloads it. A second
//! process with administrator rights copies it to a folder that ordinary
//! programs can't change, and checks it *there*. So nothing can swap the file
//! between the check and the installation.

use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

mod feed;

pub use feed::{download, latest, FEED};

/// The public half of the key that signs releases. Empty until there is one,
/// and then this Hesper can't update itself.
const KEY: &str = include_str!("../hesper.pub");

/// What every signature must say, before the version.
const WHAT: &str = "hesper-windows-x64";
const MOST: u64 = 500 << 20;
/// No installation takes longer. After it, the updater must have been stopped.
const LONGEST: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    /// Three plain numbers, nothing else.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|p| {
            let plain = !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
            plain.then(|| p.parse().ok()).flatten()
        });
        let version = Self(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(version)
    }

    /// Of this program.
    pub fn ours() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("Cargo.toml has three numbers")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// The key of this build, if it has one.
pub fn key() -> Option<&'static str> {
    // A key file has a comment, then the key.
    KEY.lines().map(str::trim).rfind(|l| !l.is_empty())
}

/// The version that a signature speaks of. Only a claim, until `check`.
pub fn claimed(signature: &str) -> Option<Version> {
    let signature = Signature::decode(signature).ok()?;
    let (what, version) = signature.trusted_comment().split_once(' ')?;
    (what == WHAT).then(|| Version::parse(version)).flatten()
}

/// Whether this file is exactly what the owner of the key signed.
pub fn check(file: &Path, signature: &str, key: &str) -> Result<Version, String> {
    let forged = |_| "This update was not made by Hesper, or it is damaged. It was not installed.".to_owned();
    let key = PublicKey::from_base64(key).map_err(|_| "The key in this Hesper can't be read.")?;
    let decoded = Signature::decode(signature).map_err(forged)?;
    let mut verifier = key.verify_stream(&decoded).map_err(forged)?;
    let mut file = File::open(file).map_err(|e| format!("The update can't be read: {e}"))?;
    let mut buffer = vec![0; 1 << 20];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => verifier.update(&buffer[..count]),
            Err(e) => return Err(format!("The update can't be read: {e}")),
        }
    }
    verifier.finalize().map_err(forged)?;
    claimed(signature).ok_or_else(|| "This is signed, but it is not an update for this PC.".into())
}

/// How the last update went. Kept next to the packages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub state: State,
    pub version: String,
    /// For the person, when it is not `Done`.
    #[serde(default)]
    pub why: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Also what is left when the PC lost power in the middle.
    Working,
    Done,
    /// The version from before is back.
    Undone,
    Failed,
}

/// What the updater does to the PC. Separate, so that tests can fail on purpose.
pub trait System {
    /// Run the installer of an unpacked package.
    fn install(&self, package: &Path) -> Result<(), String>;
    /// Whether this version now really runs.
    fn works(&self, version: Version) -> Result<(), String>;
}

/// The folder with the packages: `current` is installed now, `previous` was
/// before. Only administrators can write there.
pub struct Shelf {
    root: PathBuf,
}

impl Shelf {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// In "Program Files", next to the app.
    #[cfg(windows)]
    pub fn standard() -> Option<Self> {
        let programs = hesper_device::folders::programs()?;
        Some(Self::new(programs.join("EOSIA").join("Hesper Updates")))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn outcome(&self) -> Option<Outcome> {
        serde_json::from_slice(&fs::read(self.root.join("outcome.json")).ok()?).ok()
    }

    /// The version that can be put back.
    pub fn previous(&self) -> Option<Version> {
        version_of(&self.root.join("previous"))
    }

    /// Whether an updater is at work now. Not from the lock: any account could
    /// hold that, and looking at it could stop the updater.
    pub fn busy(&self) -> bool {
        let age = fs::metadata(self.root.join("outcome.json"))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok());
        age.is_some_and(|age| age < LONGEST && age < since_start())
            && self.outcome().is_some_and(|o| o.state == State::Working)
    }

    /// Install an update that someone downloaded. `installed` is the version now.
    pub fn update(
        &self,
        file: &Path,
        signature: &str,
        key: &str,
        installed: Version,
        system: &dyn System,
    ) -> Result<Version, String> {
        let _lock = self.lock()?;
        let claim = claimed(signature).map(|v| v.to_string()).unwrap_or_default();
        self.note(State::Working, &claim, "");
        let (new, zip) = (self.root.join("new"), self.root.join("new.zip"));
        let result = (|| {
            remove(&new)?;
            // First into our folder, then check it.
            let size = fs::metadata(file)
                .map_err(|e| format!("The update can't be read: {e}"))?
                .len();
            if size > MOST {
                return Err("The update is too large to be real.".into());
            }
            fs::copy(file, &zip).map_err(|e| format!("The update can't be copied: {e}"))?;
            let version = check(&zip, signature, key)?;
            // An old version is signed too, and may have a known hole.
            if version <= installed {
                return Err(format!("Hesper {version} is not newer than Hesper {installed}."));
            }
            unpack(&zip, &new)?;
            if version_of(&new) != Some(version) {
                return Err("The update is not complete.".into());
            }
            Ok(version)
        })();
        let _ = fs::remove_file(&zip);
        // Until here nothing was changed.
        let version = result.inspect_err(|why| {
            self.note(State::Failed, &claim, why);
            let _ = remove(&new);
        })?;
        self.switch_to("new", version, system)?;
        Ok(version)
    }

    /// Put the version from before back.
    pub fn go_back(&self, system: &dyn System) -> Result<Version, String> {
        let _lock = self.lock()?;
        let version = self.previous().ok_or("There is no earlier version to go back to.")?;
        self.switch_to("previous", version, system)?;
        Ok(version)
    }

    /// Install the package `from`, and make it `current`. If that goes wrong,
    /// install `current` again.
    fn switch_to(&self, from: &str, version: Version, system: &dyn System) -> Result<(), String> {
        let (from, current) = (self.root.join(from), self.root.join("current"));
        self.note(State::Working, &version.to_string(), "");
        let result = system.install(&from).and_then(|()| system.works(version));
        let Err(why) = result else {
            // Only the names change now. If this fails, Hesper itself is fine.
            let spare = self.root.join("spare");
            let renamed = remove(&spare).and_then(|()| {
                if current.exists() {
                    rename(&current, &spare)?;
                }
                rename(&from, &current)?;
                if spare.exists() {
                    remove(&self.root.join("previous"))?;
                    rename(&spare, &self.root.join("previous"))?;
                }
                Ok(())
            });
            self.note(State::Done, &version.to_string(), "");
            if let Err(why) = renamed {
                eprintln!("The packages could not be put in order: {why}");
            }
            return Ok(());
        };
        let Some(before) = version_of(&current) else {
            let why = format!("{why} There was no earlier package to put back.");
            self.note(State::Failed, &version.to_string(), &why);
            return Err(why);
        };
        match system.install(&current).and_then(|()| system.works(before)) {
            Ok(()) => {
                let why = format!("{why} Hesper {before} is back.");
                self.note(State::Undone, &version.to_string(), &why);
                Err(why)
            }
            Err(again) => {
                let why = format!("{why} Hesper {before} could not be put back either: {again}");
                self.note(State::Failed, &version.to_string(), &why);
                Err(why)
            }
        }
    }

    fn note(&self, state: State, version: &str, why: &str) {
        let outcome = Outcome {
            state,
            version: version.into(),
            why: why.into(),
        };
        let (new, name) = (self.root.join("outcome.new"), self.root.join("outcome.json"));
        let written = serde_json::to_vec(&outcome)
            .map_err(io::Error::other)
            .and_then(|json| fs::write(&new, json))
            .and_then(|()| fs::rename(&new, &name));
        if let Err(e) = written {
            eprintln!("The outcome could not be written down: {e}");
        }
    }

    /// One updater at a time. Windows opens the lock when it ends in any way.
    fn lock(&self) -> Result<File, String> {
        fs::create_dir_all(&self.root).map_err(|e| format!("{} can't be used: {e}", self.root.display()))?;
        let mut how = OpenOptions::new();
        how.write(true).create(true).truncate(false);
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut how, 0);
        let mut tries = 0;
        loop {
            match how.open(self.root.join("lock")) {
                Ok(lock) => return Ok(lock),
                Err(_) if self.busy() => return Err("Another update is still being installed.".into()),
                Err(_) if tries < 20 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(250));
                }
                Err(_) => {
                    // Nobody would see it otherwise: the updater has no window.
                    let why =
                        "Another program keeps the updates of Hesper from starting. Restart this PC, then try again.";
                    self.note(State::Failed, "", why);
                    return Err(why.into());
                }
            }
        }
    }
}

fn since_start() -> Duration {
    #[cfg(windows)]
    return Duration::from_secs(hesper_device::power::since_start());
    #[cfg(not(windows))]
    Duration::MAX
}

/// A package says its version in a file.
fn version_of(package: &Path) -> Option<Version> {
    Version::parse(fs::read_to_string(package.join("VERSION")).ok()?.trim())
}

/// Windows brings `tar`, which also reads zip files. The archive holds one
/// folder; its content goes straight into `to`.
fn unpack(zip: &Path, to: &Path) -> Result<(), String> {
    let failed = |why: String| format!("The update can't be unpacked: {why}");
    fs::create_dir_all(to).map_err(|e| failed(e.to_string()))?;
    let out = Command::new(system_file("tar.exe"))
        .arg("-xf")
        .arg(zip)
        .arg("--strip-components=1")
        .arg("-C")
        .arg(to)
        .output()
        .map_err(|e| failed(e.to_string()))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(failed(String::from_utf8_lossy(&out.stderr).trim().to_owned()))
    }
}

/// By its full path, so that no other program with this name is started.
pub fn system_file(name: &str) -> PathBuf {
    #[cfg(windows)]
    let system = hesper_device::folders::system();
    #[cfg(not(windows))]
    let system: Option<PathBuf> = None;
    system.unwrap_or_else(|| r"C:\Windows\System32".into()).join(name)
}

fn remove(folder: &Path) -> Result<(), String> {
    match fs::remove_dir_all(folder) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(format!("{} can't be removed: {e}", folder.display())),
        _ => Ok(()),
    }
}

fn rename(from: &Path, to: &Path) -> Result<(), String> {
    // A virus scanner may still be reading the new files.
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(_) if tries < 20 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => return Err(format!("{} can't be renamed: {e}", from.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_three_plain_numbers() {
        assert!(Version::parse("0.10.0") > Version::parse("0.9.9"));
        assert!(Version::parse("1.0.0") > Version::parse("0.99.99"));
        assert_eq!(Version::parse("1.2.3").unwrap().to_string(), "1.2.3");
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1.2.+3",
            "1..3",
            "1.2.3 ",
            "1.2.99999999999",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
        assert_eq!(Version::ours().to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn a_key_in_this_build_can_be_used() {
        // Empty is allowed. A broken one would stop all updates for everybody.
        if let Some(key) = key() {
            PublicKey::from_base64(key).unwrap();
        }
    }
}
