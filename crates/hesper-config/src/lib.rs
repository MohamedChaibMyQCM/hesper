//! Settings and session history, in one SQLite file on this PC. Nothing is
//! sent anywhere.

use hesper_telemetry::Summary;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub type Error = rusqlite::Error;

/// Sessions kept in the history.
const KEEP: u32 = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Change the bitrate in real time.
    pub adaptive: bool,
    /// Send fewer, clearer frames when the bitrate is low.
    pub adapt_frames: bool,
    /// Never go above this, for a data plan. 0 = no limit.
    pub limit_kbps: u32,
    /// No sleep while plugged in, so this PC can always be reached.
    pub keep_awake: bool,
    /// Only at certain times of the day. This PC wakes itself for them.
    pub awake_hours: bool,
    /// In minutes since midnight. The end can be on the next day.
    pub awake_from: u16,
    pub awake_to: u16,
    /// Text copied on one side can be pasted on the other.
    pub share_clipboard: bool,
    /// Chosen devices can send files to one folder and take files from it.
    pub share_files: bool,
    /// Ask once a day whether there is a new version.
    pub look_for_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            adaptive: true,
            adapt_frames: true,
            limit_kbps: 0,
            keep_awake: true,
            awake_hours: false,
            awake_from: 8 * 60,
            awake_to: 22 * 60,
            share_clipboard: true,
            share_files: false,
            look_for_updates: false,
        }
    }
}

impl Settings {
    /// Also from a newer Hesper, after going back to this one: what we don't
    /// know is left out. Losing everything would switch sharing on again.
    fn from_any_version(json: &str) -> Option<Self> {
        let mut saved: serde_json::Map<String, serde_json::Value> = serde_json::from_str(json).ok()?;
        let known = serde_json::to_value(Self::default()).ok()?;
        saved.retain(|name, _| known.get(name).is_some());
        serde_json::from_value(saved.into()).ok()
    }

    /// Whether this PC should stay awake at this minute of the day.
    pub fn awake_at(&self, minute: u16) -> bool {
        let (from, to) = (self.awake_from, self.awake_to);
        let inside = if from < to {
            (from..to).contains(&minute)
        } else {
            minute >= from || minute < to
        };
        self.keep_awake && (!self.awake_hours || inside)
    }

    pub fn check(&self) -> Result<(), &'static str> {
        if self.limit_kbps != 0 && !(1_000..=500_000).contains(&self.limit_kbps) {
            return Err("The limit must be between 1 and 500 Mbps.");
        }
        if self.awake_from >= 24 * 60 || self.awake_to >= 24 * 60 {
            return Err("Those times could not be read.");
        }
        if self.awake_from == self.awake_to {
            return Err("The two times must be different.");
        }
        Ok(())
    }
}

pub struct Store {
    db: Connection,
}

impl Store {
    pub fn default_path() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("EOSIA")
                .join("Hesper")
                .join("hesper.db"),
        )
    }

    pub fn open(path: &Path) -> Result<Self, Error> {
        if let Some(folder) = path.parent() {
            // A failure here shows up as a clear error on the next line.
            let _ = std::fs::create_dir_all(folder);
        }
        Self::prepare(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self, Error> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(db: Connection) -> Result<Self, Error> {
        db.busy_timeout(std::time::Duration::from_secs(2))?;
        let version: u32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 1 {
            db.execute_batch(
                "BEGIN;
                 CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL);
                 CREATE TABLE sessions (id INTEGER PRIMARY KEY, started INTEGER NOT NULL, json TEXT NOT NULL);
                 PRAGMA user_version = 1;
                 COMMIT;",
            )?;
        }
        if version < 2 {
            db.execute_batch(
                "BEGIN;
                 CREATE TABLE kept (name TEXT PRIMARY KEY, json TEXT NOT NULL);
                 PRAGMA user_version = 2;
                 COMMIT;",
            )?;
        }
        if version < 3 {
            db.execute_batch(
                "BEGIN;
                 CREATE TABLE events (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, kind TEXT NOT NULL, who TEXT NOT NULL, what TEXT NOT NULL);
                 PRAGMA user_version = 3;
                 COMMIT;",
            )?;
        }
        Ok(Self { db })
    }

    /// Write down that something happened. The same thing again within ten
    /// minutes is not a new line.
    pub fn add_event(&self, e: &Event) -> Result<(), Error> {
        let kind = e.kind.word();
        let again: bool = self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM events WHERE kind = ?1 AND who = ?2 AND what = ?3 AND at BETWEEN ?4 - 600 AND ?4)",
            params![kind, e.who, e.what, e.at as i64],
            |r| r.get(0),
        )?;
        if again && e.kind.may_repeat() {
            return Ok(());
        }
        self.db.execute(
            "INSERT INTO events (at, kind, who, what) VALUES (?1, ?2, ?3, ?4)",
            params![e.at as i64, kind, e.who, e.what],
        )?;
        // For each kind, so a device that sends a thousand files can't push out
        // the line that says it was let in.
        self.db.execute(
            "DELETE FROM events WHERE kind = ?1 AND id NOT IN (SELECT id FROM events WHERE kind = ?1 ORDER BY id DESC LIMIT ?2)",
            params![kind, KEEP],
        )?;
        Ok(())
    }

    /// Newest first.
    pub fn events(&self, count: u32) -> Result<Vec<Event>, Error> {
        let mut q = self
            .db
            .prepare("SELECT at, kind, who, what FROM events ORDER BY id DESC LIMIT ?1")?;
        let rows = q.query_map([count], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?))
        })?;
        Ok(rows
            .flatten()
            .filter_map(|(at, kind, who, what)| {
                Some(Event {
                    at: at as u64,
                    kind: Kind::from_word(&kind)?,
                    who,
                    what,
                })
            })
            .collect())
    }

    /// Leaves one line that says so.
    pub fn clear_events(&self, at: u64) -> Result<(), Error> {
        self.db.execute("DELETE FROM events", [])?;
        self.add_event(&Event::new(at, Kind::Cleared, "", ""))
    }

    /// Anything else that must survive a restart.
    pub fn keep<T: Serialize>(&self, name: &str, value: &T) -> Result<(), Error> {
        self.db.execute(
            "INSERT INTO kept (name, json) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET json = ?2",
            params![name, to_json(value)?],
        )?;
        Ok(())
    }

    pub fn kept<T: serde::de::DeserializeOwned>(&self, name: &str) -> Option<T> {
        let json: String = self
            .db
            .query_row("SELECT json FROM kept WHERE name = ?1", [name], |r| r.get(0))
            .ok()?;
        serde_json::from_str(&json).ok()
    }

    /// Saved settings, or the defaults when there are none or they can't be
    /// read. A damaged setting must never stop someone reaching their PC.
    pub fn settings(&self) -> Settings {
        self.db
            .query_row("SELECT json FROM settings WHERE id = 1", [], |r| r.get::<_, String>(0))
            .optional()
            .ok()
            .flatten()
            .and_then(|j| Settings::from_any_version(&j))
            .filter(|s| s.check().is_ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, s: &Settings) -> Result<(), Error> {
        self.db.execute(
            "INSERT INTO settings (id, json) VALUES (1, ?1) ON CONFLICT (id) DO UPDATE SET json = ?1",
            [to_json(s)?],
        )?;
        Ok(())
    }

    pub fn add_session(&self, s: &Summary) -> Result<(), Error> {
        self.db.execute(
            "INSERT INTO sessions (started, json) VALUES (?1, ?2)",
            params![s.started as i64, to_json(s)?],
        )?;
        self.db.execute(
            "DELETE FROM sessions WHERE id NOT IN (SELECT id FROM sessions ORDER BY id DESC LIMIT ?1)",
            [KEEP],
        )?;
        Ok(())
    }

    /// Newest first.
    pub fn sessions(&self, count: u32) -> Result<Vec<Summary>, Error> {
        let mut q = self.db.prepare("SELECT json FROM sessions ORDER BY id DESC LIMIT ?1")?;
        let rows = q.query_map([count], |r| r.get::<_, String>(0))?;
        Ok(rows.flatten().filter_map(|j| serde_json::from_str(&j).ok()).collect())
    }

    pub fn clear_sessions(&self) -> Result<(), Error> {
        self.db.execute("DELETE FROM sessions", [])?;
        Ok(())
    }
}

fn to_json<T: Serialize>(value: &T) -> Result<String, Error> {
    serde_json::to_string(value).map_err(|e| Error::ToSqlConversionFailure(Box::new(e)))
}

/// Something worth knowing later: who came in, and what they did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    /// Seconds since 1970.
    pub at: u64,
    pub kind: Kind,
    /// Name of a device, or its address when it has no known name.
    pub who: String,
    pub what: String,
}

impl Event {
    pub fn new(at: u64, kind: Kind, who: &str, what: &str) -> Self {
        Self {
            at,
            kind,
            who: who.into(),
            what: what.into(),
        }
    }
}

macro_rules! kinds {
    ($($name:ident = $word:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
        pub enum Kind { $(#[serde(rename = $word)] $name),* }

        impl Kind {
            fn word(self) -> &'static str {
                match self { $(Self::$name => $word),* }
            }

            fn from_word(word: &str) -> Option<Self> {
                match word { $($word => Some(Self::$name),)* _ => None }
            }

            #[cfg(test)]
            const ALL: &[Self] = &[$(Self::$name),*];
        }
    };
}

kinds! {
    Started = "started",
    Restarted = "restarted",
    Slept = "slept",
    Asked = "asked",
    Paired = "paired",
    WrongNumber = "wrong-number",
    Refused = "refused",
    Removed = "removed",
    StreamBegan = "stream-began",
    StreamEnded = "stream-ended",
    WrongCode = "wrong-code",
    FilesJoined = "files-joined",
    FilesRemoved = "files-removed",
    FileReceived = "file-received",
    FileTaken = "file-taken",
    AppAllowed = "app-allowed",
    AppRemoved = "app-removed",
    Setting = "setting",
    Updated = "updated",
    Cleared = "cleared",
}

impl Kind {
    /// Things a device can cause again and again without being let in, or that
    /// a browser asks for in several parts.
    fn may_repeat(self) -> bool {
        matches!(self, Self::Asked | Self::FileTaken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_kept_and_one_kind_cannot_push_out_another() {
        let s = Store::in_memory().unwrap();
        for (i, kind) in Kind::ALL.iter().enumerate() {
            s.add_event(&Event::new(i as u64, *kind, "Pixel", "x")).unwrap();
        }
        let all = s.events(100).unwrap();
        assert_eq!(all.len(), Kind::ALL.len());
        assert!(all.iter().rev().map(|e| e.kind).eq(Kind::ALL.iter().copied()));

        for i in 0..KEEP + 20 {
            s.add_event(&Event::new(100, Kind::FileReceived, "Pixel", &format!("{i}.jpg")))
                .unwrap();
        }
        let all = s.events(5_000).unwrap();
        assert_eq!(all.len(), KEEP as usize + Kind::ALL.len() - 1);
        assert!(all.iter().any(|e| e.kind == Kind::Paired));

        s.clear_events(200).unwrap();
        assert_eq!(s.events(10).unwrap(), [Event::new(200, Kind::Cleared, "", "")]);
    }

    #[test]
    fn asking_again_is_one_line_but_wrong_numbers_are_counted() {
        let s = Store::in_memory().unwrap();
        for at in [1_000, 1_005, 1_599, 1_601, 9_000] {
            s.add_event(&Event::new(at, Kind::Asked, "Pixel", "")).unwrap();
            s.add_event(&Event::new(at, Kind::WrongNumber, "Pixel", "")).unwrap();
        }
        let all = s.events(100).unwrap();
        let count = |kind| all.iter().filter(|e| e.kind == kind).count();
        assert_eq!((count(Kind::Asked), count(Kind::WrongNumber)), (3, 5));
    }

    fn session(started: u64) -> Summary {
        serde_json::from_value(serde_json::json!({
            "started": started, "seconds": 60, "width": 1920, "height": 1080, "fps": 60,
            "codec": "HEVC", "average_kbps": 8000, "lowest_kbps": 5000, "highest_kbps": 9000,
            "average_rtt_ms": 70, "loss": 0.01, "path": "relay", "bitrate_changes": 4
        }))
        .unwrap()
    }

    #[test]
    fn hours_can_go_past_midnight() {
        let hours = |awake_from, awake_to| Settings {
            awake_hours: true,
            awake_from,
            awake_to,
            ..Settings::default()
        };
        let day = hours(480, 1320);
        assert_eq!(
            [479, 480, 1319, 1320].map(|m| day.awake_at(m)),
            [false, true, true, false]
        );
        let night = hours(1320, 360);
        assert_eq!(
            [359, 360, 1319, 1320, 0].map(|m| night.awake_at(m)),
            [true, false, false, true, true]
        );
        assert!(Settings::default().awake_at(0));
        assert!(!Settings {
            keep_awake: false,
            ..day
        }
        .awake_at(600));
        for bad in [hours(480, 480), hours(1440, 0), hours(0, 1440)] {
            assert!(bad.check().is_err());
        }
        night.check().unwrap();
    }

    #[test]
    fn settings_survive_going_back_to_an_older_version() {
        let s = Store::in_memory().unwrap();
        let newer = r#"{"share_clipboard":false,"limit_kbps":8000,"something_new":{"a":1}}"#;
        s.db.execute("INSERT INTO settings (id, json) VALUES (1, ?1)", [newer])
            .unwrap();
        let kept = s.settings();
        assert!(!kept.share_clipboard && kept.adaptive);
        assert_eq!(kept.limit_kbps, 8_000);
    }

    #[test]
    fn settings_and_sessions_survive_a_restart() {
        let folder = std::env::temp_dir().join(format!("hesper-test-{}", std::process::id()));
        let file = folder.join("deep").join("hesper.db");
        let wanted = Settings {
            adaptive: false,
            adapt_frames: false,
            limit_kbps: 8_000,
            keep_awake: false,
            awake_hours: true,
            awake_from: 22 * 60,
            awake_to: 6 * 60,
            share_clipboard: false,
            share_files: true,
            look_for_updates: true,
        };
        {
            let s = Store::open(&file).unwrap();
            assert_eq!(s.settings(), Settings::default());
            s.save_settings(&Settings::default()).unwrap();
            s.save_settings(&wanted).unwrap();
            s.add_session(&session(1)).unwrap();
            s.add_session(&session(2)).unwrap();
            s.keep("list", &[1, 2]).unwrap();
            s.keep("list", &[3]).unwrap();
        }
        let s = Store::open(&file).unwrap();
        assert_eq!(s.settings(), wanted);
        assert_eq!(s.sessions(10).unwrap(), vec![session(2), session(1)]);
        assert_eq!(s.kept::<Vec<u32>>("list"), Some(vec![3]));
        assert_eq!(s.kept::<Vec<u32>>("other"), None);
        s.clear_sessions().unwrap();
        assert!(s.sessions(10).unwrap().is_empty());
        drop(s);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn settings_from_an_older_version_still_count() {
        let s = Store::in_memory().unwrap();
        s.db.execute(
            r#"INSERT INTO settings VALUES (1, '{"adaptive":false,"limit_kbps":8000}')"#,
            [],
        )
        .unwrap();
        let read = s.settings();
        assert_eq!((read.adaptive, read.limit_kbps, read.keep_awake), (false, 8_000, true));
    }

    #[test]
    fn damaged_settings_fall_back_to_the_defaults() {
        let s = Store::in_memory().unwrap();
        for bad in ["", "{", r#"{"limit_kbps":5}"#, r#"{"adaptive":"yes"}"#] {
            s.db.execute("INSERT OR REPLACE INTO settings VALUES (1, ?1)", [bad])
                .unwrap();
            assert_eq!(s.settings(), Settings::default(), "{bad}");
        }
    }

    #[test]
    fn history_stays_a_reasonable_size() {
        let s = Store::in_memory().unwrap();
        for i in 0..u64::from(KEEP) + 20 {
            s.add_session(&session(i)).unwrap();
        }
        let all = s.sessions(10_000).unwrap();
        assert_eq!((all.len() as u32, all[0].started), (KEEP, u64::from(KEEP) + 19));
    }
}
