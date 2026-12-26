//! Real packages, signatures, `tar` and PowerShell. Only the installer in the
//! packages is a small one, which copies the version to a folder.
#![cfg(windows)]

use hesper_update::{check, claimed, system_file, Shelf, State, System, Version};
use minisign::KeyPair;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

struct Trial {
    folder: PathBuf,
    keys: KeyPair,
    shelf: Shelf,
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

impl Trial {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("hesper update {}-{n}", std::process::id()));
        fs::create_dir_all(folder.join("app")).unwrap();
        Self {
            shelf: Shelf::new(folder.join("shelf")),
            keys: KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap(),
            folder,
        }
    }

    fn key(&self) -> String {
        self.keys.pk.to_base64()
    }

    fn installed(&self) -> String {
        fs::read_to_string(self.folder.join("app").join("VERSION")).unwrap_or_default()
    }

    /// A package folder as `package.ps1` makes it. `script` replaces the installer.
    fn package(&self, at: &Path, version: &str, script: Option<&str>) {
        fs::create_dir_all(at).unwrap();
        fs::write(at.join("VERSION"), version).unwrap();
        let app = self.folder.join("app");
        let copy = format!(
            "Copy-Item (Join-Path $PSScriptRoot 'VERSION') '{}' -Force",
            app.display()
        );
        fs::write(at.join("install.ps1"), script.unwrap_or(&copy)).unwrap();
    }

    /// Zipped with the same command as a real release.
    fn zip(&self, version: &str, script: Option<&str>) -> PathBuf {
        let name = format!("Hesper-{version}-windows-x64");
        let folder = self.folder.join(&name);
        self.package(&folder, version, script);
        let zip = self.folder.join(format!("{name}.zip"));
        let line = format!(
            "Compress-Archive -Path '{}' -DestinationPath '{}' -Force",
            folder.display(),
            zip.display()
        );
        let done = Command::new("powershell")
            .args(["-NoProfile", "-Command", &line])
            .status()
            .unwrap();
        assert!(done.success());
        zip
    }

    fn sign(&self, file: &Path, comment: &str) -> String {
        let data = fs::File::open(file).unwrap();
        minisign::sign(Some(&self.keys.pk), &self.keys.sk, data, Some(comment), None)
            .unwrap()
            .to_string()
    }

    fn release(&self, version: &str, script: Option<&str>) -> (PathBuf, String) {
        let zip = self.zip(version, script);
        let signature = self.sign(&zip, &format!("hesper-windows-x64 {version}"));
        (zip, signature)
    }

    /// As after the first installation by hand.
    fn with_current(self, version: &str) -> Self {
        self.package(&self.shelf.root().join("current"), version, None);
        fs::write(self.folder.join("app").join("VERSION"), version).unwrap();
        self
    }

    fn state(&self) -> State {
        self.shelf.outcome().unwrap().state
    }
}

impl System for Trial {
    fn install(&self, package: &Path) -> Result<(), String> {
        let done = Command::new(system_file(r"WindowsPowerShell\v1.0\powershell.exe"))
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(package.join("install.ps1"))
            .output()
            .unwrap();
        done.status
            .success()
            .then_some(())
            .ok_or("The installer stopped.".into())
    }

    fn works(&self, version: Version) -> Result<(), String> {
        (self.installed() == version.to_string())
            .then_some(())
            .ok_or("The new version does not start.".into())
    }
}

#[test]
fn an_update_is_installed_and_can_be_undone() {
    let t = Trial::new().with_current("0.1.0");
    let (zip, signature) = t.release("0.2.0", None);
    assert_eq!(claimed(&signature), Some(v("0.2.0")));
    assert_eq!(
        t.shelf.update(&zip, &signature, &t.key(), v("0.1.0"), &t),
        Ok(v("0.2.0"))
    );
    assert_eq!((t.installed().as_str(), t.state()), ("0.2.0", State::Done));
    assert_eq!(t.shelf.previous(), Some(v("0.1.0")));

    assert_eq!(t.shelf.go_back(&t), Ok(v("0.1.0")));
    assert_eq!(t.installed(), "0.1.0");
    // And forwards again, without a download.
    assert_eq!(t.shelf.previous(), Some(v("0.2.0")));
    assert_eq!(t.shelf.go_back(&t), Ok(v("0.2.0")));

    let (zip, signature) = t.release("0.3.0", None);
    t.shelf.update(&zip, &signature, &t.key(), v("0.2.0"), &t).unwrap();
    assert_eq!(t.shelf.previous(), Some(v("0.2.0")));
    let left: Vec<_> = fs::read_dir(t.shelf.root())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(left.len(), 4, "nothing else stays: {left:?}");
}

#[test]
fn a_bad_version_is_replaced_by_the_one_before() {
    for script in ["throw 'broken'", "Write-Host 'did nothing'"] {
        let t = Trial::new().with_current("0.1.0");
        // It destroys what is installed first, as a half finished installation would.
        let script = format!(
            "Remove-Item '{}'; {script}",
            t.folder.join("app").join("VERSION").display()
        );
        let (zip, signature) = t.release("0.2.0", Some(&script));
        let why = t.shelf.update(&zip, &signature, &t.key(), v("0.1.0"), &t).unwrap_err();
        assert!(why.contains("Hesper 0.1.0 is back"), "{why}");
        assert_eq!((t.installed().as_str(), t.state()), ("0.1.0", State::Undone));
        // The next one still works.
        let (zip, signature) = t.release("0.2.1", None);
        t.shelf.update(&zip, &signature, &t.key(), v("0.1.0"), &t).unwrap();
        assert_eq!(
            (t.installed().as_str(), t.shelf.previous()),
            ("0.2.1", Some(v("0.1.0")))
        );
    }
}

#[test]
fn nothing_changes_for_a_forged_old_or_damaged_update() {
    let t = Trial::new().with_current("0.2.0");
    let refused = |zip: &Path, signature: &str| {
        let why = t.shelf.update(zip, signature, &t.key(), v("0.2.0"), &t).unwrap_err();
        assert_eq!((t.installed().as_str(), t.state()), ("0.2.0", State::Failed));
        assert!(!t.shelf.root().join("new").exists() && !t.shelf.root().join("new.zip").exists());
        why
    };
    let (good, signature) = t.release("0.3.0", None);

    // Signed by someone else.
    let other = Trial::new();
    let theirs = other.sign(&good, "hesper-windows-x64 0.3.0");
    assert!(refused(&good, &theirs).contains("not made by Hesper"));
    // One byte changed.
    let mut bytes = fs::read(&good).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    let bad = t.folder.join("bad.zip");
    fs::write(&bad, bytes).unwrap();
    assert!(refused(&bad, &signature).contains("damaged"));
    // The version in the signature changed.
    assert!(refused(&good, &signature.replace("0.3.0", "9.0.0")).contains("not made by Hesper"));
    for nonsense in ["", "x", "untrusted comment: a\nb\ntrusted comment: c\nd"] {
        refused(&good, nonsense);
    }
    // Real, but older or the same: it may have a known hole.
    for old in ["0.1.0", "0.2.0"] {
        let (zip, signature) = t.release(old, None);
        assert!(refused(&zip, &signature).contains("not newer"));
    }
    // Signed with our key, but something else.
    assert!(refused(&good, &t.sign(&good, "hesper-android 0.3.0")).contains("not an update for this PC"));
    // The signature and the content don't agree.
    assert!(refused(&good, &t.sign(&good, "hesper-windows-x64 0.4.0")).contains("not complete"));
    // After all that, the real one.
    assert_eq!(check(&good, &signature, &t.key()), Ok(v("0.3.0")));
    t.shelf.update(&good, &signature, &t.key(), v("0.2.0"), &t).unwrap();
}

#[cfg(windows)]
#[test]
fn a_blocked_update_says_so_and_does_not_look_busy() {
    use std::os::windows::fs::OpenOptionsExt;
    let t = Trial::new().with_current("0.1.0");
    let (zip, signature) = t.release("0.2.0", None);
    // Any account can read this file, and so keep others from it.
    let path = t.shelf.root().join("lock");
    fs::write(&path, "").unwrap();
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
    assert!(!t.shelf.busy());
    let update = || t.shelf.update(&zip, &signature, &t.key(), v("0.1.0"), &t);
    let why = update().unwrap_err();
    assert_eq!(t.shelf.outcome().unwrap().why, why);
    assert!(why.contains("Restart this PC") && !t.shelf.busy());
    drop(held);
    update().unwrap();
}

#[test]
fn only_one_updater_works_at_a_time() {
    struct Slow<'a>(&'a Trial);
    impl System for Slow<'_> {
        fn install(&self, package: &Path) -> Result<(), String> {
            assert!(self.0.shelf.busy());
            assert_eq!(self.0.state(), State::Working);
            assert!(self
                .0
                .shelf
                .go_back(self.0)
                .unwrap_err()
                .contains("still being installed"));
            self.0.install(package)
        }
        fn works(&self, version: Version) -> Result<(), String> {
            self.0.works(version)
        }
    }
    let t = Trial::new().with_current("0.1.0");
    assert!(t.shelf.go_back(&t).unwrap_err().contains("no earlier version"));
    let (zip, signature) = t.release("0.2.0", None);
    t.shelf
        .update(&zip, &signature, &t.key(), v("0.1.0"), &Slow(&t))
        .unwrap();
    assert!(!t.shelf.busy());
}

#[test]
fn a_signature_from_the_usual_tool_is_understood() {
    // Made with `rsign`, which people use to sign a release. See docs/RELEASING.md.
    let Some(rsign) = std::env::var_os("RSIGN") else { return };
    let t = Trial::new();
    let zip = t.zip("0.2.0", None);
    let (public, secret) = (t.folder.join("k.pub"), t.folder.join("k.key"));
    let run = |args: &[&std::ffi::OsStr]| assert!(Command::new(&rsign).args(args).status().unwrap().success());
    run(&[
        "generate".as_ref(),
        "-E".as_ref(),
        "-W".as_ref(),
        "-p".as_ref(),
        public.as_ref(),
        "-s".as_ref(),
        secret.as_ref(),
    ]);
    run(&[
        "sign".as_ref(),
        "-W".as_ref(),
        "-s".as_ref(),
        secret.as_ref(),
        "-t".as_ref(),
        "hesper-windows-x64 0.2.0".as_ref(),
        zip.as_ref(),
    ]);
    let key = fs::read_to_string(public).unwrap();
    let signature = fs::read_to_string(zip.with_extension("zip.minisig")).unwrap();
    assert_eq!(check(&zip, &signature, key.lines().last().unwrap()), Ok(v("0.2.0")));
}

/// A package made by `package.ps1`, down to starting the program in it. Only
/// the real installer does not run, because it needs an administrator.
#[test]
fn a_real_package_is_understood() {
    let Some(zip) = std::env::var_os("HESPER_PACKAGE").map(PathBuf::from) else {
        return;
    };
    struct Real(PathBuf);
    impl System for Real {
        fn install(&self, package: &Path) -> Result<(), String> {
            for file in [
                "install.ps1",
                "hesper-engine.msi",
                "source.zip",
                "THIRD-PARTY.txt",
                "LICENSE",
            ] {
                assert!(package.join(file).is_file(), "{file}");
            }
            fs::copy(package.join("hesper-host.exe"), &self.0).unwrap();
            Ok(())
        }
        fn works(&self, version: Version) -> Result<(), String> {
            let out = Command::new(&self.0).arg("version").output().unwrap();
            assert!(String::from_utf8_lossy(&out.stdout)
                .trim()
                .ends_with(&version.to_string()));
            Ok(())
        }
    }
    let t = Trial::new();
    let signature = t.sign(&zip, &format!("hesper-windows-x64 {}", Version::ours()));
    let system = Real(t.folder.join("app").join("hesper-host.exe"));
    t.shelf.update(&zip, &signature, &t.key(), v("0.0.1"), &system).unwrap();
    assert_eq!(t.state(), State::Done);
}

/// Needs the internet.
#[test]
fn downloads_are_only_over_https_and_say_what_is_wrong() {
    if std::env::var_os("HESPER_INTERNET").is_none() {
        return;
    }
    let t = Trial::new();
    let to = t.folder.join("got");
    hesper_update::download(
        "https://raw.githubusercontent.com/jedisct1/rust-minisign-verify/master/README.md",
        &to,
    )
    .unwrap();
    assert!(fs::metadata(&to).unwrap().len() > 100);
    // Not a signature.
    assert!(hesper_update::latest("https://github.com/jedisct1/rust-minisign-verify", &t.folder).is_err());
    assert!(hesper_update::download("http://example.com/", &to).is_err());
    assert!(!to.exists(), "nothing old is left when a download fails");
    let nowhere = hesper_update::download("https://hesper.invalid/", &to).unwrap_err();
    assert!(nowhere.contains("does not answer"), "{nowhere}");
    println!(
        "our own place says: {:?}",
        hesper_update::latest(hesper_update::FEED, &t.folder)
    );
}
