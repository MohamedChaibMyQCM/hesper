//! Looking for updates, and starting the part that needs an administrator.

use crate::Shared;
use hesper_config::{Kind, Store};
use hesper_device::{folders, Pc, Service};
use hesper_update::{Shelf, State, System, Version};
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

const NO_WINDOW: u32 = 0x0800_0000;
const A_DAY: Duration = Duration::from_secs(24 * 3600);
const VERSION: &str = "version";

#[derive(Default)]
pub struct Updates {
    now: Mutex<Now>,
}

#[derive(Default)]
struct Now {
    doing: Option<&'static str>,
    newest: Option<Version>,
    problem: Option<String>,
}

/// Where the installer puts the app.
fn home() -> Option<PathBuf> {
    Some(folders::programs()?.join("EOSIA").join("Hesper"))
}

fn is_installed() -> bool {
    let here = std::env::current_exe().ok();
    here.as_deref().and_then(Path::parent).map(Path::to_owned) == home()
}

fn cannot() -> Option<&'static str> {
    if hesper_update::key().is_none() {
        Some("This build can't update itself. Get new versions from where you got this one.")
    } else if !is_installed() {
        Some("This copy is not installed, so it can't update itself.")
    } else {
        None
    }
}

impl Updates {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn view(&self) -> Value {
        let shelf = Shelf::standard().filter(|_| is_installed());
        let busy = shelf.as_ref().is_some_and(Shelf::busy);
        let outcome = shelf.as_ref().and_then(Shelf::outcome);
        // Still "working" although nobody works: the PC went off in the middle.
        let last = outcome.filter(|_| !busy).and_then(|o| match o.state {
            State::Done => None,
            State::Working => Some(format!(
                "The installation of Hesper {} was interrupted. Install it again, or go back.",
                o.version
            )),
            State::Undone | State::Failed => Some(o.why),
        });
        let now = self.now();
        json!({
            "cannot": cannot(),
            "doing": if busy { Some("installing") } else { now.doing },
            "newest": now.newest.filter(|v| *v > Version::ours()).map(|v| v.to_string()),
            "looked": now.newest.is_some(),
            "problem": now.problem.clone().or(last),
            "previous": shelf.and_then(|s| s.previous()).map(|v| v.to_string()),
        })
    }

    /// Do one thing at a time, without keeping the page waiting.
    fn start(shared: &Arc<Shared>, doing: &'static str, work: fn(&Shared) -> Result<(), String>) -> Result<(), String> {
        if let Some(why) = cannot() {
            return Err(why.into());
        }
        {
            let mut now = shared.updates.now();
            if now.doing.is_some() {
                return Err("One moment, Hesper is still busy with the last request.".into());
            }
            now.doing = Some(doing);
            now.problem = None;
        }
        let shared = shared.clone();
        std::thread::spawn(move || {
            let result = work(&shared);
            let mut now = shared.updates.now();
            now.doing = None;
            now.problem = result.err();
        });
        Ok(())
    }
}

pub fn look(shared: &Arc<Shared>) -> Result<(), String> {
    Updates::start(shared, "looking", |shared| {
        let (version, _) = hesper_update::latest(hesper_update::FEED, &folder()?)?;
        shared.updates.now().newest = Some(version);
        Ok(())
    })
}

pub fn install(shared: &Arc<Shared>) -> Result<(), String> {
    Updates::start(shared, "downloading", |shared| {
        let folder = folder()?;
        // Again: a newer one may be out by now.
        let (version, signature) = hesper_update::latest(hesper_update::FEED, &folder)?;
        shared.updates.now().newest = Some(version);
        if version <= Version::ours() {
            return Err("This is already the newest version.".into());
        }
        let file = folder.join("hesper.zip");
        hesper_update::download(hesper_update::FEED, &file)?;
        // So that a broken download is noticed before Windows asks for
        // permission. The check that counts comes after it.
        let key = hesper_update::key().ok_or("This build has no key.")?;
        hesper_update::check(&file, &signature, key)?;
        std::fs::write(signature_of(&file), signature).map_err(|e| format!("The update can't be saved: {e}"))?;
        shared.updates.now().doing = Some("asking");
        as_administrator(&format!("install-update \"{}\"", file.display()))
    })
}

pub fn go_back(shared: &Arc<Shared>) -> Result<(), String> {
    Updates::start(shared, "asking", |_| as_administrator("go-back"))
}

/// Look once a day, if the person wants that. Also notice a new version of ourselves.
pub fn follow(shared: &Arc<Shared>) {
    let ours = Version::ours().to_string();
    {
        let brain = shared.brain();
        let before = brain.store().kept::<String>(VERSION);
        if before.as_ref() != Some(&ours) {
            if before.is_some() {
                brain.note(crate::now(), Kind::Updated, "", &ours);
            }
            if let Err(e) = brain.store().keep(VERSION, &ours) {
                eprintln!("The version could not be written down: {e}");
            }
        }
    }
    let mut last: Option<Instant> = None;
    loop {
        let wanted = shared.brain().settings().look_for_updates;
        if wanted && last.is_none_or(|l| l.elapsed() > A_DAY) && cannot().is_none() {
            last = Some(Instant::now());
            let _ = look(shared);
        }
        std::thread::sleep(Duration::from_secs(60));
    }
}

fn folder() -> Result<PathBuf, String> {
    let near = Store::default_path().ok_or("Windows did not say where to keep app data.")?;
    Ok(near.with_file_name("update"))
}

fn signature_of(file: &Path) -> PathBuf {
    file.with_extension("zip.minisig")
}

/// Windows asks the person at this PC, or on the stream.
fn as_administrator(words: &str) -> Result<(), String> {
    let program = home()
        .ok_or("Windows did not say where programs are.")?
        .join("hesper-host.exe");
    // SAFETY: all strings live until the call returns.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            &HSTRING::from(program.as_path()),
            &HSTRING::from(words),
            None,
            SW_HIDE,
        )
    };
    // By its own rules, more than 32 means that it started.
    if result.0 as usize > 32 {
        // Until the updater holds its lock.
        std::thread::sleep(Duration::from_secs(3));
        Ok(())
    } else {
        Err("Windows did not get permission, so nothing was changed.".into())
    }
}

/// The part with administrator rights. The installer stops and replaces Hesper,
/// so a copy with another name, in the updater's own folder, does the work.
pub fn as_updater(words: &[String]) -> Result<(), String> {
    let shelf = Shelf::standard().ok_or("Windows did not say where programs are.")?;
    let here = std::env::current_exe().map_err(|e| e.to_string())?;
    let copy = shelf.root().join("hesper-updater.exe");
    if here != copy {
        if shelf.busy() {
            return Err("Another update is still being installed.".into());
        }
        return std::fs::create_dir_all(shelf.root())
            .and_then(|()| std::fs::copy(&here, &copy))
            .and_then(|_| Command::new(&copy).args(words).creation_flags(NO_WINDOW).spawn())
            .map(|_| ())
            .map_err(|e| format!("The updater can't start. It needs an administrator. ({e})"));
    }
    let system = Windows {
        home: home().ok_or("Windows did not say where programs are.")?,
        engine_ran: Pc::look().engine == Service::Running,
    };
    let result = match words {
        [word, file] if word == "install-update" => {
            let file = Path::new(file);
            let key = hesper_update::key().ok_or("This build has no key.")?;
            let signature = std::fs::read_to_string(signature_of(file)).unwrap_or_default();
            // What is installed counts, not this copy.
            shelf.update(file, &signature, key, Version::ours(), &system)
        }
        [word] if word == "go-back" => shelf.go_back(&system),
        _ => Err("The updater did not understand.".into()),
    };
    // Through Explorer, so that Hesper does not get administrator rights.
    if let Some(windows) = folders::windows() {
        let _ = Command::new(windows.join("explorer.exe"))
            .arg(system.home.join("hesper.exe"))
            .spawn();
    }
    result.map(|_| ())
}

struct Windows {
    home: PathBuf,
    engine_ran: bool,
}

impl System for Windows {
    fn install(&self, package: &Path) -> Result<(), String> {
        let shelf = Shelf::standard().ok_or("Windows did not say where programs are.")?;
        run_installer(package, &shelf.root().join("temp"))
    }

    fn works(&self, version: Version) -> Result<(), String> {
        says_version(&self.home.join("hesper-host.exe"), version)?;
        // The engine needs a moment after its installation.
        for _ in 0..60 {
            if !self.engine_ran || Pc::look().engine == Service::Running {
                return Ok(());
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        Err("The streaming engine did not start again.".into())
    }
}

/// With an environment of our own. An ordinary program can change the person's
/// variables, and PowerShell would load its parts from a folder named there.
fn run_installer(package: &Path, temp: &Path) -> Result<(), String> {
    let missing = "Windows did not say where its folders are.";
    let (windows, system) = (folders::windows().ok_or(missing)?, folders::system().ok_or(missing)?);
    let shell = system.join(r"WindowsPowerShell\v1.0");
    std::fs::create_dir_all(temp).map_err(|e| format!("{} can't be used: {e}", temp.display()))?;
    let out = Command::new(shell.join("powershell.exe"))
        .env_clear()
        .env("SystemRoot", &windows)
        .env("windir", &windows)
        .env("ProgramFiles", folders::programs().ok_or(missing)?)
        .env("ProgramData", folders::program_data().ok_or(missing)?)
        .env("ComSpec", system.join("cmd.exe"))
        .env("Path", &system)
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PSModulePath", shell.join("Modules"))
        .env("TEMP", temp)
        .env("TMP", temp)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(package.join("install.ps1"))
        .arg("-Quiet")
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| format!("The installer can't start: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    // PowerShell puts the sentence first, and where it happened after it.
    let text = String::from_utf8_lossy(&out.stderr);
    let first = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("no reason given");
    Err(format!("The installer stopped: {first}"))
}

fn says_version(program: &Path, version: Version) -> Result<(), String> {
    let out = Command::new(program)
        .arg("version")
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| format!("The new Hesper does not start: {e}."))?;
    let says = String::from_utf8_lossy(&out.stdout);
    let right = out.status.success() && says.trim().ends_with(&format!(" {version}"));
    right.then_some(()).ok_or("The new Hesper does not start.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_that_is_not_installed_does_not_update_itself() {
        let shared = Arc::new(Shared::new(Store::in_memory().unwrap()));
        assert!(cannot().is_some());
        for act in [look, install, go_back] {
            assert!(act(&shared).is_err());
        }
        let view = shared.updates.view();
        assert!(view["cannot"].is_string() && view["doing"].is_null() && view["newest"].is_null());
    }

    #[test]
    fn a_program_that_does_not_run_is_noticed() {
        let ours = Version::ours();
        assert!(says_version(Path::new(r"C:\no\such\program.exe"), ours).is_err());
        assert!(says_version(&hesper_update::system_file("whoami.exe"), ours).is_err());
    }

    #[test]
    fn the_reason_of_a_failed_installer_is_told() {
        let folder = std::env::temp_dir().join(format!("hesper-installer-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let script = folder.join("install.ps1");
        std::fs::write(&script, "param([switch]$Quiet)\nthrow 'The disk is full.'").unwrap();
        let why = run_installer(&folder, &folder.join("temp")).unwrap_err();
        assert!(why.contains("The disk is full."), "{why}");
        // The last program it runs may fail without that being a failed installation.
        std::fs::write(
            &script,
            "param([switch]$Quiet)\nif (-not $Quiet) { throw 'x' }\ncmd /c exit 3",
        )
        .unwrap();
        let fine = run_installer(&folder, &folder.join("temp"));
        // What the real installer uses, and nothing from the person's own variables.
        let look = r#"param([switch]$Quiet)
$ErrorActionPreference = 'Stop'
if ($env:USERPROFILE -or $env:LOCALAPPDATA) { throw 'It sees the variables of the person.' }
foreach ($p in $env:PSModulePath -split ';') { if ($p -like '*\Users\*') { throw "It loads parts from $p" } }
$null = Get-NetFirewallRule -Name 'EOSIA-Hesper-None' -ErrorAction SilentlyContinue
$null = Get-Process hesper-none -ErrorAction SilentlyContinue
$null = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $env:TEMP 'a.lnk'))
foreach ($f in $env:ProgramFiles, $env:ProgramData, $env:TEMP) { if (-not (Test-Path $f)) { throw "No $f" } }
if (-not (Get-Command msiexec)) { throw 'No msiexec' }"#;
        std::fs::write(&script, look).unwrap();
        let clean = run_installer(&folder, &folder.join("temp"));
        std::fs::remove_dir_all(folder).unwrap();
        fine.unwrap();
        clean.unwrap();
    }
}
