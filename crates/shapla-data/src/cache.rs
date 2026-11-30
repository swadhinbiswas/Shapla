//! SQLite cache. The last good snapshot always renders, even offline.

use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use shapla_core::DataSet;
use std::path::Path;

pub struct Cache {
    conn: Connection,
}

impl Cache {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path).context("opening SQLite cache")?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS snapshots (
                 key TEXT PRIMARY KEY,
                 payload TEXT NOT NULL,
                 fetched_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS notes (
                 key TEXT PRIMARY KEY,
                 body TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS alerts (
                 label TEXT PRIMARY KEY,
                 condition TEXT NOT NULL,
                 enabled INTEGER NOT NULL,
                 triggered INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS holdings (
                 symbol TEXT PRIMARY KEY,
                 quantity REAL NOT NULL,
                 avg_cost REAL NOT NULL
             );",
        )
        .context("initialising cache schema")?;
        Ok(Self { conn })
    }

    pub fn save(&self, data: &DataSet) -> Result<()> {
        let payload = serde_json::to_string(data).context("serialising snapshot")?;
        self.conn
            .execute(
                "INSERT INTO snapshots (key, payload, fetched_at) VALUES ('latest', ?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET payload=excluded.payload, fetched_at=excluded.fetched_at",
                params![payload, chrono::Utc::now().timestamp()],
            )
            .context("writing snapshot")?;
        Ok(())
    }

    pub fn load(&self) -> Result<Option<DataSet>> {
        let payload: Option<String> = self
            .conn
            .query_row(
                "SELECT payload FROM snapshots WHERE key = 'latest'",
                [],
                |row| row.get(0),
            )
            .optional()
            .context("reading snapshot")?;
        match payload {
            Some(text) => {
                let data: Option<DataSet> = serde_json::from_str(&text).ok();
                // Discard snapshots from older builds (including demo-era data).
                Ok(data.filter(|d| d.schema >= 1))
            }
            None => Ok(None),
        }
    }

    pub fn save_note(&self, key: &str, body: &str) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO notes (key, body) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET body=excluded.body",
                params![key, body],
            )
            .context("writing note")?;
        Ok(())
    }

    pub fn save_alerts(&self, alerts: &[shapla_core::Alert]) -> Result<()> {
        for alert in alerts {
            self.conn
                .execute(
                    "INSERT INTO alerts (label, condition, enabled, triggered) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(label) DO UPDATE SET condition=excluded.condition,
                         enabled=excluded.enabled, triggered=excluded.triggered",
                    params![alert.label, alert.condition, alert.enabled as i32, alert.triggered as i32],
                )
                .context("writing alert")?;
        }
        Ok(())
    }

    pub fn load_alerts(&self) -> Result<Vec<shapla_core::Alert>> {
        let mut stmt = self
            .conn
            .prepare("SELECT label, condition, enabled, triggered FROM alerts")
            .context("preparing alerts")?;
        let rows = stmt
            .query_map([], |row| {
                Ok(shapla_core::Alert {
                    label: row.get(0)?,
                    condition: row.get(1)?,
                    enabled: row.get::<_, i32>(2)? != 0,
                    triggered: row.get::<_, i32>(3)? != 0,
                })
            })
            .context("reading alerts")?;
        Ok(rows.flatten().collect())
    }

    /// Store any serde-serialisable setting (e.g. screener filters).
    pub fn save_setting<T: serde::Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let json = serde_json::to_string(value).context("serialising setting")?;
        self.conn
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![key, json],
            )
            .context("writing setting")?;
        Ok(())
    }

    pub fn load_setting<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .context("reading setting")?;
        match json {
            Some(text) => Ok(serde_json::from_str(&text).ok()),
            None => Ok(None),
        }
    }

    pub fn save_holdings(&self, holdings: &[shapla_core::Holding]) -> Result<()> {
        // Replace the whole table so sold-out positions do not resurrect.
        self.conn
            .execute("DELETE FROM holdings", [])
            .context("clearing holdings")?;
        for h in holdings {
            self.conn
                .execute(
                    "INSERT INTO holdings (symbol, quantity, avg_cost) VALUES (?1, ?2, ?3)",
                    params![h.symbol, h.quantity, h.avg_cost],
                )
                .context("writing holding")?;
        }
        Ok(())
    }

    pub fn load_holdings(&self) -> Result<Vec<shapla_core::Holding>> {
        let mut stmt = self
            .conn
            .prepare("SELECT symbol, quantity, avg_cost FROM holdings")
            .context("preparing holdings")?;
        let rows = stmt
            .query_map([], |row| {
                Ok(shapla_core::Holding {
                    symbol: row.get(0)?,
                    quantity: row.get(1)?,
                    avg_cost: row.get(2)?,
                    market_price: 0.0,
                })
            })
            .context("reading holdings")?;
        Ok(rows.flatten().collect())
    }

    pub fn load_notes(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT key, body FROM notes")
            .context("preparing notes")?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .context("reading notes")?;
        Ok(rows.flatten().collect())
    }
}

/// rusqlite's `OptionalExtension` is used implicitly through this helper.
trait OptionalExt<T> {
    fn optional(self) -> Result<Option<T>>;
}

impl<T> OptionalExt<T> for std::result::Result<T, rusqlite::Error> {
    fn optional(self) -> Result<Option<T>> {
        match self {
            Ok(v) => Ok(Some(v)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::build_snapshot;

    #[test]
    fn sold_positions_do_not_resurrect() {
        let dir = std::env::temp_dir().join(format!("shapla-holdings-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let cache = Cache::open(dir.join("cache.sqlite")).unwrap();
        let h = shapla_core::Holding {
            symbol: "GP".into(),
            quantity: 10.0,
            avg_cost: 100.0,
            market_price: 100.0,
        };
        cache.save_holdings(&[h]).unwrap();
        cache.save_holdings(&[]).unwrap();
        assert!(cache.load_holdings().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("shapla-cache-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("cache.sqlite");
        let cache = Cache::open(&path).unwrap();
        let data = build_snapshot(0);
        cache.save(&data).unwrap();
        let loaded = cache.load().unwrap().unwrap();
        assert_eq!(loaded.instruments.len(), data.instruments.len());
        assert_eq!(loaded.districts.len(), 64);
        let _ = std::fs::remove_dir_all(dir);
    }
}
