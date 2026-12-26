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
    /// Text copied on one side can be pasted on the other.
    pub share_clipboard: bool,
    /// Chosen devices can send files to one folder and take files from it.
    pub share_files: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            adaptive: true,
            adapt_frames: true,
            limit_kbps: 0,
            keep_awake: true,
            share_clipboard: true,
            share_files: false,
        }
    }
}

impl Settings {
    pub fn check(&self) -> Result<(), &'static str> {
        if self.limit_kbps != 0 && !(1_000..=500_000).contains(&self.limit_kbps) {
            return Err("The limit must be between 1 and 500 Mbps.");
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
        Ok(Self { db })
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
            .and_then(|j| serde_json::from_str::<Settings>(&j).ok())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn session(started: u64) -> Summary {
        serde_json::from_value(serde_json::json!({
            "started": started, "seconds": 60, "width": 1920, "height": 1080, "fps": 60,
            "codec": "HEVC", "average_kbps": 8000, "lowest_kbps": 5000, "highest_kbps": 9000,
            "average_rtt_ms": 70, "loss": 0.01, "path": "relay", "bitrate_changes": 4
        }))
        .unwrap()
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
            share_clipboard: false,
            share_files: true,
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
