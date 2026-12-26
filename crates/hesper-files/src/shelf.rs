use crate::name::clean;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Always left free on the disk.
const SPARE: u64 = 2 << 30;
/// Files that can be on their way at the same time.
const MOST: usize = 64;
/// An unfinished file is thrown away after this long without news.
const FORGET: Duration = Duration::from_secs(24 * 3600);
/// How long a finished file is remembered, for a device that missed the answer.
const REMEMBER: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    /// Seconds since 1970.
    pub modified: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Begun {
    pub id: u64,
    pub received: u64,
    /// Name it got, once it is complete.
    pub done: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub device: String,
    pub name: String,
    pub size: u64,
    pub received: u64,
}

#[derive(Debug)]
pub enum Trouble {
    BadName,
    NoRoom,
    TooMany,
    /// No such file, or not one of this device.
    Gone,
    /// Go on from here instead.
    Elsewhere(u64),
    /// The end of this file is being written. Ask again.
    Busy,
    /// The device was removed, or a newer request took over.
    Stopped,
    Disk(io::Error),
    /// The connection broke. What arrived is kept.
    Broke,
}

impl From<io::Error> for Trouble {
    fn from(e: io::Error) -> Self {
        // Windows: ERROR_HANDLE_DISK_FULL, ERROR_DISK_FULL
        if matches!(e.raw_os_error(), Some(39 | 112)) {
            Self::NoRoom
        } else {
            Self::Disk(e)
        }
    }
}

struct Part {
    device: String,
    name: String,
    size: u64,
    modified: u64,
    received: u64,
    file: Option<File>,
    path: PathBuf,
    /// Grows with each request, so an old one that hangs can't write any more.
    turn: u64,
    news: Instant,
}

struct Finished {
    device: String,
    name: String,
    size: u64,
    modified: u64,
    kept_as: String,
    when: Instant,
}

#[derive(Default)]
struct Desk {
    last_id: u64,
    parts: HashMap<u64, Arc<Mutex<Part>>>,
    finished: Vec<Finished>,
}

pub struct Shelf {
    folder: PathBuf,
    desk: Mutex<Desk>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shelf {
    /// Makes the folder, and removes what an earlier run left unfinished.
    pub fn open(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        for entry in fs::read_dir(folder)?.flatten() {
            if is_part(&entry.file_name().to_string_lossy()) {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(Self {
            folder: folder.to_owned(),
            // Starts at the time in milliseconds, so a late request from before a
            // restart can't reach another file. JavaScript still counts exactly here.
            desk: Mutex::new(Desk {
                last_id: UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64),
                ..Desk::default()
            }),
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Newest first. No folders, no links to other places, nothing hidden.
    pub fn list(&self) -> io::Result<Vec<Entry>> {
        let mut all: Vec<Entry> = fs::read_dir(&self.folder)?
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                let about = e.metadata().ok()?; // About the link itself, if it is one.
                (about.is_file() && !is_hidden(&about) && !name.starts_with('.') && name != "desktop.ini").then(|| {
                    Entry {
                        size: about.len(),
                        modified: about
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map_or(0, |d| d.as_secs()),
                        name,
                    }
                })
            })
            .collect();
        all.sort_by(|a, b| (b.modified, &a.name).cmp(&(a.modified, &b.name)));
        Ok(all)
    }

    /// Only a name that is in the list. A path never reaches the disk.
    pub fn take(&self, name: &str) -> Result<(Entry, File), Trouble> {
        let entry = self.list()?.into_iter().find(|e| e.name == name).ok_or(Trouble::Gone)?;
        let file = File::open(self.folder.join(&entry.name))?;
        Ok((entry, file))
    }

    /// Start receiving a file, or find the place where it stopped. `allowed`
    /// is asked again at the end of the queue: the device may be gone by then.
    pub fn begin(
        &self,
        device: &str,
        (name, size, modified): (&str, u64, u64),
        free: u64,
        allowed: impl Fn() -> bool,
    ) -> Result<Begun, Trouble> {
        let name = clean(name).ok_or(Trouble::BadName)?;
        let mut desk = lock(&self.desk);
        // `cancel_all` waits for this lock, so it also finds what starts here.
        if !allowed() {
            return Err(Trouble::Stopped);
        }
        desk.parts.retain(|_, part| {
            let mut part = lock(part);
            let keep = part.news.elapsed() < FORGET;
            if !keep {
                part.drop_file();
            }
            keep
        });
        desk.finished.retain(|f| f.when.elapsed() < REMEMBER);
        // The device may have missed that this file is already here.
        if let Some(f) = desk.finished.iter().find(|f| {
            f.device == device
                && f.name == name
                && f.size == size
                && f.modified == modified
                && self.folder.join(&f.kept_as).is_file()
        }) {
            return Ok(Begun {
                id: 0,
                received: size,
                done: Some(f.kept_as.clone()),
            });
        }
        let mut expected = 0u64;
        for (id, part) in &desk.parts {
            let mut part = lock(part);
            if part.device == device && part.name == name && part.size == size && part.modified == modified {
                if part.received == size {
                    return Err(Trouble::Busy);
                }
                part.turn += 1;
                part.news = Instant::now();
                return Ok(Begun {
                    id: *id,
                    received: part.received,
                    done: None,
                });
            }
            expected = expected.saturating_add(part.size - part.received);
        }
        if desk.parts.len() >= MOST {
            return Err(Trouble::TooMany);
        }
        if size.saturating_add(expected).saturating_add(SPARE) > free {
            return Err(Trouble::NoRoom);
        }
        desk.last_id += 1;
        let id = desk.last_id;
        let path = self.folder.join(format!(".hesper-{id}.part"));
        let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
        let mut part = Part {
            device: device.to_owned(),
            name,
            size,
            modified,
            received: 0,
            file: Some(file),
            path,
            turn: 0,
            news: Instant::now(),
        };
        if size == 0 {
            drop(desk);
            let done = part.closing().finish(&self.folder)?;
            return Ok(Begun {
                id,
                received: 0,
                done: Some(done),
            });
        }
        desk.parts.insert(id, Arc::new(Mutex::new(part)));
        Ok(Begun {
            id,
            received: 0,
            done: None,
        })
    }

    /// Receive the next piece. What arrives before the connection breaks is kept.
    pub fn add(
        &self,
        device: &str,
        id: u64,
        at: u64,
        from: &mut dyn Read,
        mut go_on: impl FnMut(usize) -> bool,
    ) -> Result<Begun, Trouble> {
        let part = self.part(device, id)?;
        let turn = {
            let mut p = lock(&part);
            if p.received != at {
                return Err(Trouble::Elsewhere(p.received));
            }
            p.turn += 1;
            p.turn
        };
        let mut buffer = vec![0; 64 * 1024];
        loop {
            // No lock while waiting for the network.
            let got = from.read(&mut buffer);
            let count = *got.as_ref().unwrap_or(&0);
            if !go_on(count) {
                return Err(Trouble::Stopped);
            }
            let mut p = lock(&part);
            if p.turn != turn {
                return Err(Trouble::Stopped);
            }
            if got.is_err() {
                return Err(Trouble::Broke);
            }
            if count == 0 {
                return Ok(Begun {
                    id,
                    received: p.received,
                    done: None,
                });
            }
            // Never more than was announced.
            let count = (count as u64).min(p.size - p.received) as usize;
            if let Err(e) = p.write(&buffer[..count]) {
                // The file may now hold more than we counted, so it can't go on.
                p.drop_file();
                drop(p);
                lock(&self.desk).parts.remove(&id);
                return Err(e.into());
            }
            if p.received == p.size {
                let last = p.closing();
                let about = (p.name.clone(), p.size, p.modified);
                drop(p);
                // Can take long on a slow disk, so without any lock.
                let done = last.finish(&self.folder);
                let mut desk = lock(&self.desk);
                desk.parts.remove(&id);
                let kept_as = done?;
                desk.finished.push(Finished {
                    device: device.to_owned(),
                    name: about.0,
                    size: about.1,
                    modified: about.2,
                    kept_as: kept_as.clone(),
                    when: Instant::now(),
                });
                return Ok(Begun {
                    id,
                    received: about.1,
                    done: Some(kept_as),
                });
            }
        }
    }

    pub fn cancel(&self, device: &str, id: u64) -> Result<(), Trouble> {
        let part = self.part(device, id)?;
        let mut p = lock(&part);
        p.turn += 1;
        p.drop_file();
        drop(p);
        lock(&self.desk).parts.remove(&id);
        Ok(())
    }

    /// Throw away what a removed device had not finished.
    pub fn cancel_all(&self, device: &str) {
        lock(&self.desk).parts.retain(|_, part| {
            let mut p = lock(part);
            if p.device != device {
                return true;
            }
            p.turn += 1;
            p.drop_file();
            false
        });
    }

    pub fn arriving(&self) -> Vec<Progress> {
        let desk = lock(&self.desk);
        let mut all: Vec<_> = desk.parts.iter().collect();
        all.sort_by_key(|(id, _)| **id);
        all.into_iter()
            .map(|(_, part)| {
                let p = lock(part);
                Progress {
                    device: p.device.clone(),
                    name: p.name.clone(),
                    size: p.size,
                    received: p.received,
                }
            })
            .collect()
    }

    fn part(&self, device: &str, id: u64) -> Result<Arc<Mutex<Part>>, Trouble> {
        let part = lock(&self.desk).parts.get(&id).cloned().ok_or(Trouble::Gone)?;
        let mine = lock(&part).device == device;
        if mine {
            Ok(part)
        } else {
            Err(Trouble::Gone)
        }
    }
}

impl Drop for Shelf {
    fn drop(&mut self) {
        for part in lock(&self.desk).parts.values() {
            lock(part).drop_file();
        }
    }
}

impl Part {
    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let file = self.file.as_mut().ok_or(io::ErrorKind::NotFound)?;
        file.write_all(bytes)?;
        self.received += bytes.len() as u64;
        self.news = Instant::now();
        Ok(())
    }

    fn drop_file(&mut self) {
        if self.file.take().is_some() {
            let _ = fs::remove_file(&self.path);
        }
    }

    /// From here on only the caller has the file.
    fn closing(&mut self) -> Closing {
        Closing {
            file: self.file.take(),
            path: self.path.clone(),
            name: self.name.clone(),
        }
    }
}

struct Closing {
    file: Option<File>,
    path: PathBuf,
    name: String,
}

impl Closing {
    /// Give the file its name, without ever replacing another one.
    fn finish(self, folder: &Path) -> io::Result<String> {
        let result = self.name_it(folder);
        if result.is_err() {
            let _ = fs::remove_file(&self.path);
        }
        result
    }

    fn name_it(&self, folder: &Path) -> io::Result<String> {
        self.file.as_ref().ok_or(io::ErrorKind::NotFound)?.sync_all()?;
        // Windows then warns before it runs a program from another device, as
        // for any download. Not every kind of disk can keep this mark.
        #[cfg(windows)]
        let _ = fs::write(
            format!("{}:Zone.Identifier", self.path.display()),
            "[ZoneTransfer]\r\nZoneId=3\r\n",
        );
        for number in 1..1_000 {
            let name = numbered(&self.name, number);
            let target = folder.join(&name);
            // Take the name first: renaming alone would replace an existing file.
            match OpenOptions::new().write(true).create_new(true).open(&target) {
                Ok(_) => {}
                Err(_) if target.symlink_metadata().is_ok() => continue,
                Err(e) => return Err(e),
            }
            if let Err(e) = fs::rename(&self.path, &target) {
                let _ = fs::remove_file(&target);
                return Err(e);
            }
            return Ok(name);
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
}

fn numbered(name: &str, number: u32) -> String {
    if number == 1 {
        return name.to_owned();
    }
    match name.rfind('.') {
        Some(at) if at > 0 => format!("{} ({number}){}", &name[..at], &name[at..]),
        _ => format!("{name} ({number})"),
    }
}

fn is_part(name: &str) -> bool {
    name.strip_prefix(".hesper-")
        .and_then(|n| n.strip_suffix(".part"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(windows)]
fn is_hidden(about: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // Hidden, system, or a link of any kind. A file that OneDrive keeps online is also skipped.
    about.file_attributes() & (0x2 | 0x4 | 0x400) != 0
}

#[cfg(not(windows))]
fn is_hidden(_: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    const PLENTY: u64 = 1 << 40;

    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Self {
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let n = COUNT.fetch_add(1, Ordering::Relaxed);
            Self(std::env::temp_dir().join(format!("hesper-files-{}-{n}", std::process::id())))
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Gives some bytes, then the connection breaks.
    struct Breaks<'a>(&'a [u8]);
    impl Read for Breaks<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            self.0.read(buffer)
        }
    }

    fn send(s: &Shelf, name: &str, bytes: &[u8]) -> String {
        static WHEN: AtomicU32 = AtomicU32::new(1);
        let when = u64::from(WHEN.fetch_add(1, Ordering::Relaxed));
        let b = s.begin("d", (name, bytes.len() as u64, when), PLENTY, || true).unwrap();
        b.done
            .unwrap_or_else(|| s.add("d", b.id, 0, &mut &*bytes, |_| true).unwrap().done.unwrap())
    }

    #[test]
    fn a_broken_connection_continues_where_it_stopped() {
        let f = Folder::new();
        let s = Shelf::open(&f.0).unwrap();
        let bytes: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let first = s.begin("d", ("a.bin", 300_000, 9), PLENTY, || true).unwrap();
        let broke = s.add("d", first.id, 0, &mut Breaks(&bytes[..100_001]), |_| true);
        assert!(matches!(broke, Err(Trouble::Broke)));
        assert!(s.list().unwrap().is_empty(), "nothing unfinished is shown");
        assert_eq!(s.arriving()[0].received, 100_001);
        assert!(matches!(
            s.add("d", first.id, 50, &mut &bytes[50..], |_| true),
            Err(Trouble::Elsewhere(100_001))
        ));
        let again = s.begin("d", ("a.bin", 300_000, 9), PLENTY, || true).unwrap();
        assert_eq!((again.id, again.received), (first.id, 100_001));
        let end = s.add("d", again.id, 100_001, &mut &bytes[100_001..], |_| true).unwrap();
        assert_eq!(end.done.as_deref(), Some("a.bin"));
        assert_eq!(fs::read(f.0.join("a.bin")).unwrap(), bytes);
        assert!(s.arriving().is_empty());
        // The answer got lost, so the device asks again: no second copy.
        let missed = s.begin("d", ("a.bin", 300_000, 9), PLENTY, || true).unwrap();
        assert_eq!(missed.done.as_deref(), Some("a.bin"));
        assert_eq!(s.list().unwrap().len(), 1);
        // Deleted on the PC since then: it is sent again.
        fs::remove_file(f.0.join("a.bin")).unwrap();
        assert_eq!(
            s.begin("d", ("a.bin", 300_000, 9), PLENTY, || true).unwrap().received,
            0
        );
    }

    #[test]
    fn nothing_is_ever_replaced() {
        let f = Folder::new();
        let s = Shelf::open(&f.0).unwrap();
        assert_eq!(send(&s, "a.txt", b"one"), "a.txt");
        assert_eq!(send(&s, "a.txt", b"two"), "a (2).txt");
        assert_eq!(send(&s, "a.txt", b""), "a (3).txt");
        fs::create_dir(f.0.join("folder")).unwrap();
        assert_eq!(send(&s, "folder", b"x"), "folder (2)");
        assert_eq!(fs::read(f.0.join("a.txt")).unwrap(), b"one");
        assert_eq!(fs::read(f.0.join("a (2).txt")).unwrap(), b"two");
    }

    #[test]
    fn more_bytes_than_announced_are_ignored() {
        let f = Folder::new();
        let s = Shelf::open(&f.0).unwrap();
        let b = s.begin("d", ("a", 3, 1), PLENTY, || true).unwrap();
        s.add("d", b.id, 0, &mut &b"abcdef"[..], |_| true).unwrap();
        assert_eq!(fs::read(f.0.join("a")).unwrap(), b"abc");
    }

    #[test]
    fn only_files_in_the_folder_can_be_taken() {
        let f = Folder::new();
        let s = Shelf::open(&f.0.join("inside")).unwrap();
        fs::write(f.0.join("secret.txt"), "x").unwrap();
        fs::write(f.0.join("inside").join(".hidden"), "x").unwrap();
        fs::create_dir(f.0.join("inside").join("sub")).unwrap();
        fs::write(f.0.join("inside").join("sub").join("deep.txt"), "x").unwrap();
        send(&s, "ok.txt", b"fine");
        assert_eq!(s.take("ok.txt").unwrap().0.size, 4);
        for bad in [
            "../secret.txt",
            r"..\secret.txt",
            "sub/deep.txt",
            "sub",
            ".hidden",
            "",
            ".",
            "ok.txt:Zone.Identifier",
            "OK.TXT ",
            r"C:\Windows\win.ini",
        ] {
            assert!(matches!(s.take(bad), Err(Trouble::Gone)), "{bad}");
        }
        assert_eq!(s.list().unwrap().len(), 1);
    }

    #[test]
    fn a_device_reaches_only_its_own_transfers() {
        let f = Folder::new();
        let s = Shelf::open(&f.0).unwrap();
        let b = s.begin("d", ("a", 3, 1), PLENTY, || true).unwrap();
        assert!(matches!(
            s.add("other", b.id, 0, &mut &b"abc"[..], |_| true),
            Err(Trouble::Gone)
        ));
        assert!(matches!(s.cancel("other", b.id), Err(Trouble::Gone)));
        assert_ne!(s.begin("other", ("a", 3, 1), PLENTY, || true).unwrap().id, b.id);
        s.cancel_all("d");
        assert!(matches!(
            s.add("d", b.id, 0, &mut &b"abc"[..], |_| true),
            Err(Trouble::Gone)
        ));
        assert_eq!(s.arriving().len(), 1);
    }

    #[test]
    fn an_old_request_cannot_write_after_a_new_one() {
        let f = Folder::new();
        let s = Shelf::open(&f.0).unwrap();
        let b = s.begin("d", ("a", 6, 1), PLENTY, || true).unwrap();
        // While the first request is waiting, the device starts again.
        let old = s.add("d", b.id, 0, &mut &b"XXXXXX"[..], |_| {
            s.begin("d", ("a", 6, 1), PLENTY, || true).unwrap();
            true
        });
        assert!(matches!(old, Err(Trouble::Stopped)));
        s.add("d", b.id, 0, &mut &b"abcdef"[..], |_| true).unwrap();
        assert_eq!(fs::read(f.0.join("a")).unwrap(), b"abcdef");
    }

    #[test]
    fn a_number_from_before_a_restart_is_not_used_again() {
        let f = Folder::new();
        let before = Shelf::open(&f.0)
            .unwrap()
            .begin("d", ("a", 3, 1), PLENTY, || true)
            .unwrap()
            .id;
        std::thread::sleep(Duration::from_millis(5));
        let s = Shelf::open(&f.0).unwrap();
        assert!(s.begin("d", ("b", 3, 1), PLENTY, || true).unwrap().id > before);
        assert!(matches!(
            s.add("d", before, 0, &mut &b"abc"[..], |_| true),
            Err(Trouble::Gone)
        ));
    }

    #[test]
    fn a_full_disk_and_a_flood_are_refused() {
        let f = Folder::new();
        let s = Shelf::open(&f.0).unwrap();
        assert!(matches!(
            s.begin("d", ("a", 11, 1), SPARE + 10, || true),
            Err(Trouble::NoRoom)
        ));
        assert!(matches!(
            s.begin("d", ("a", u64::MAX, 1), SPARE, || true),
            Err(Trouble::NoRoom)
        ));
        s.begin("d", ("a", 6, 1), SPARE + 10, || true).unwrap();
        assert!(matches!(
            s.begin("d", ("b", 6, 1), SPARE + 10, || true),
            Err(Trouble::NoRoom)
        ));
        for i in 1..MOST {
            s.begin("d", (&format!("{i}"), 1, 1), PLENTY, || true).unwrap();
        }
        assert!(matches!(
            s.begin("d", ("one more", 1, 1), PLENTY, || true),
            Err(Trouble::TooMany)
        ));
        drop(s);
        assert_eq!(fs::read_dir(&f.0).unwrap().count(), 0, "nothing unfinished stays");
    }

    #[test]
    fn leftovers_of_a_crash_are_removed_but_nothing_else() {
        let f = Folder::new();
        fs::create_dir_all(&f.0).unwrap();
        for name in [".hesper-12.part", ".hesper-x.part", "mine.part"] {
            fs::write(f.0.join(name), "x").unwrap();
        }
        Shelf::open(&f.0).unwrap();
        assert!(!f.0.join(".hesper-12.part").exists());
        assert!(f.0.join(".hesper-x.part").exists() && f.0.join("mine.part").exists());
    }

    #[cfg(windows)]
    #[test]
    fn windows_knows_the_file_came_from_elsewhere() {
        let f = Folder::new();
        let s = Shelf::open(&f.0).unwrap();
        send(&s, "run.exe", b"MZ");
        let mark = fs::read_to_string(format!("{}:Zone.Identifier", f.0.join("run.exe").display())).unwrap();
        assert!(mark.contains("ZoneId=3"));
    }
}
