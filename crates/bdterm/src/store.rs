use crate::catalog::CATALOG;
use crate::provider::Record;
use anyhow::Result;
use chrono::Utc;
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
    raw_dir: PathBuf,
}

pub fn now() -> String {
    Utc::now().to_rfc3339()
}

impl Store {
    pub fn open(db: &str, raw_dir: &str) -> Result<Self> {
        std::fs::create_dir_all(raw_dir)?;
        let conn = Connection::open(db)?;
        conn.execute_batch(include_str!("../schema.sql"))?;
        let s = Store { conn: Arc::new(Mutex::new(conn)), raw_dir: raw_dir.into() };
        s.seed_sources()?;
        Ok(s)
    }

    fn seed_sources(&self) -> Result<()> {
        let c = self.conn.lock().unwrap();
        for m in CATALOG {
            c.execute(
                "INSERT OR REPLACE INTO sources(id,name,domain,url,method,license,verified,stale_after_sec)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![m.id, m.name, m.domain, m.url, m.method, m.license, m.verified as i32, m.stale_after_sec],
            )?;
        }
        Ok(())
    }

    /// Stores the raw payload on disk (content-addressed) and records it. Returns the raw_id.
    pub fn save_raw(&self, source_id: &str, url: &str, content_type: Option<&str>, bytes: &[u8]) -> Result<i64> {
        let hash = hex::encode(Sha256::digest(bytes));
        let path = self.raw_dir.join(&hash);
        if !path.exists() {
            std::fs::write(&path, bytes)?;
        }
        let c = self.conn.lock().unwrap();
        c.execute(
            "INSERT INTO raw_payloads(source_id,url,content_type,sha256,bytes,path,fetched_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![source_id, url, content_type, hash, bytes.len() as i64, path.to_string_lossy(), now()],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn cache_get(&self, url: &str) -> Option<(Option<String>, Option<String>)> {
        let c = self.conn.lock().unwrap();
        c.query_row("SELECT etag,last_modified FROM http_cache WHERE url=?1", params![url], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok()
    }

    pub fn cache_put(&self, url: &str, etag: Option<&str>, lm: Option<&str>) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "INSERT OR REPLACE INTO http_cache(url,etag,last_modified,updated_at) VALUES (?1,?2,?3,?4)",
            params![url, etag, lm, now()],
        );
    }

    pub fn insert_records(&self, source_id: &str, raw_id: Option<i64>, recs: &[Record]) -> Result<usize> {
        let mut c = self.conn.lock().unwrap();
        let tx = c.transaction()?;
        let ts = now();
        let mut n = 0;
        for r in recs {
            n += match r {
                Record::Obs { series, as_of, dims, value, unit, parsed } => tx.execute(
                    "INSERT OR REPLACE INTO observations(source_id,series,as_of,dims,value,unit,parsed,fetched_at,raw_id)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                    params![source_id, series, as_of, dims, value, unit, *parsed as i32, ts, raw_id],
                )?,
                Record::Quake { id, time, mag, place, lat, lon, depth_km } => tx.execute(
                    "INSERT OR REPLACE INTO quakes(id,source_id,time,magnitude,place,lat,lon,depth_km,fetched_at)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                    params![id, source_id, time, mag, place, lat, lon, depth_km, ts],
                )?,
                Record::Weather { location, ts: t, temp_c, precip_mm } => tx.execute(
                    "INSERT OR REPLACE INTO weather_hourly(source_id,location,ts,temp_c,precip_mm,fetched_at)
                     VALUES (?1,?2,?3,?4,?5,?6)",
                    params![source_id, location, t, temp_c, precip_mm, ts],
                )?,
                Record::DocText { kind, title, url, as_of, text } => tx.execute(
                    "INSERT OR REPLACE INTO doc_text(source_id,url,kind,title,as_of,text,fetched_at,raw_id)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                    params![source_id, url, kind, title, as_of, text, ts, raw_id],
                )?,
                Record::News { feed, link, title, published, summary } => tx.execute(
                    "INSERT OR REPLACE INTO news_items(feed,link,title,published,summary,fetched_at)
                     VALUES (?1,?2,?3,?4,?5,?6)",
                    params![feed, link, title, published, summary, ts],
                )?,
            };
        }
        tx.commit()?;
        Ok(n)
    }

    pub fn record_health(&self, source_id: &str, ok: bool, rows: usize, millis: u128, err: Option<&str>) {
        let c = self.conn.lock().unwrap();
        let t = now();
        let _ = c.execute(
            "INSERT INTO source_health(source_id,last_run_at,last_ok_at,ok,rows,millis,error)
             VALUES (?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(source_id) DO UPDATE SET
               last_run_at=excluded.last_run_at,
               last_ok_at=CASE WHEN excluded.ok=1 THEN excluded.last_ok_at ELSE source_health.last_ok_at END,
               ok=excluded.ok, rows=excluded.rows, millis=excluded.millis, error=excluded.error",
            params![source_id, t, if ok { Some(t.clone()) } else { None }, ok as i32, rows as i64, millis as i64, err],
        );
    }

    pub fn health_report(&self) -> Result<Vec<String>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(
            "SELECT s.id, s.verified, h.ok, h.rows, h.last_ok_at, h.error
             FROM sources s LEFT JOIN source_health h ON h.source_id=s.id ORDER BY s.domain, s.id",
        )?;
        let rows = st.query_map([], |r| {
            let id: String = r.get(0)?;
            let verified: i32 = r.get(1)?;
            let ok: Option<i32> = r.get(2)?;
            let rows: Option<i64> = r.get(3)?;
            let last: Option<String> = r.get(4)?;
            let err: Option<String> = r.get(5)?;
            let dot = match ok { Some(1) => "●", Some(_) => "✗", None => "○" };
            Ok(format!(
                "{dot} {id:<16} verified={} rows={:<5} last_ok={} {}",
                verified,
                rows.unwrap_or(0),
                last.unwrap_or_else(|| "never".into()),
                err.unwrap_or_default()
            ))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }
}
