use crate::fetch::Fetcher;
use crate::store::Store;
use anyhow::Result;
use async_trait::async_trait;
use std::sync::Arc;

/// Everything a provider can emit. Provenance (source_id, fetched_at, raw_id) is attached by the store.
#[derive(Debug, Clone)]
pub enum Record {
    Obs { series: String, as_of: String, dims: String, value: f64, unit: String, parsed: bool },
    Quake { id: String, time: String, mag: Option<f64>, place: String, lat: f64, lon: f64, depth_km: Option<f64> },
    Weather { location: String, ts: String, temp_c: Option<f64>, precip_mm: Option<f64> },
    DocText { kind: String, title: String, url: String, as_of: Option<String>, text: String },
    News { feed: String, link: String, title: String, published: Option<String>, summary: Option<String> },
}

impl Record {
    pub fn obs(series: impl Into<String>, as_of: impl Into<String>, value: f64, unit: &str) -> Self {
        Record::Obs { series: series.into(), as_of: as_of.into(), dims: String::new(), value, unit: unit.into(), parsed: false }
    }
}

pub struct Output {
    pub raw_id: Option<i64>,
    pub records: Vec<Record>,
}

#[derive(Clone)]
pub struct Ctx {
    pub fetcher: Arc<Fetcher>,
    pub store: Store,
}

impl Ctx {
    /// Fetch, save the raw payload FIRST, and return bytes + raw_id. `None` = 304 not modified.
    pub async fn get_saved(&self, source_id: &str, url: &str, headers: &[(&str, &str)]) -> Result<Option<(Vec<u8>, i64)>> {
        let f = self.fetcher.get(url, headers, true).await?;
        if f.not_modified {
            return Ok(None);
        }
        let raw_id = self.store.save_raw(source_id, url, f.content_type.as_deref(), &f.bytes)?;
        Ok(Some((f.bytes, raw_id)))
    }
}

/// One implementation per source. A licensed feed later = another impl with the same `id()` semantics.
#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> &'static str;
    async fn fetch(&self, ctx: &Ctx) -> Result<Output>;
}
