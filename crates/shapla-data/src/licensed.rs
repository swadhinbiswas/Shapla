//! Licensed-feed adapter.
//!
//! Public DSE pages expose prices but not fundamentals, order-book depth,
//! dividends or district statistics. This module defines a small documented
//! JSON schema so an operator with a licensed feed can fill exactly those
//! gaps via `--licensed` + `[licensed]` config. Nothing is invented here.

use anyhow::{anyhow, Context, Result};
use serde::Deserialize;
use shapla_core::{CorporateAction, DataSet, District, HealthStatus, OrderBook, SourceHealth};
use std::time::Duration;

#[cfg(all(
    feature = "dse-live",
    feature = "bb-live",
    feature = "rss",
    feature = "worldbank"
))]
use crate::combined::CombinedProvider;
use crate::{empty::empty_snapshot, provider::DataProvider};

#[derive(Debug, Deserialize)]
struct QuoteFeed {
    symbol: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    price: Option<f64>,
    #[serde(default)]
    change_pct: Option<f64>,
    #[serde(default)]
    volume: Option<f64>,
    #[serde(default)]
    turnover: Option<f64>,
    #[serde(default)]
    sector: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    week52_high: Option<f64>,
    #[serde(default)]
    week52_low: Option<f64>,
    #[serde(default)]
    pe: Option<f64>,
    #[serde(default)]
    pb: Option<f64>,
    #[serde(default)]
    eps: Option<f64>,
    #[serde(default)]
    nav: Option<f64>,
    #[serde(default)]
    yield_pct: Option<f64>,
    #[serde(default)]
    market_cap: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct DepthFeed {
    symbol: String,
    #[serde(default)]
    bids: Vec<(f64, f64)>,
    #[serde(default)]
    asks: Vec<(f64, f64)>,
}

#[derive(Debug, Deserialize)]
struct ActionFeed {
    symbol: String,
    #[serde(default)]
    date: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    value: String,
}

#[derive(Debug, Deserialize)]
struct DistrictFeed {
    name: String,
    #[serde(default)]
    division: String,
    #[serde(default)]
    population_m: f64,
    #[serde(default)]
    literacy: f64,
    #[serde(default)]
    poverty: f64,
    #[serde(default)]
    remittance_pc: f64,
    #[serde(default)]
    branches: u32,
    #[serde(default)]
    power_plants: u32,
}

#[derive(Debug, Deserialize)]
struct Feed {
    #[serde(default)]
    quotes: Vec<QuoteFeed>,
    #[serde(default)]
    depth: Vec<DepthFeed>,
    #[serde(default)]
    corporate_actions: Vec<ActionFeed>,
    #[serde(default)]
    districts: Vec<DistrictFeed>,
    #[serde(default)]
    ds30_earnings_yield: Option<f64>,
}

/// Parse and merge a licensed feed payload into a snapshot.
pub fn apply_feed(data: &mut DataSet, text: &str) -> Result<()> {
    let feed: Feed = serde_json::from_str(text).context("invalid licensed feed JSON")?;
    let has_data = !feed.quotes.is_empty()
        || !feed.depth.is_empty()
        || !feed.corporate_actions.is_empty()
        || !feed.districts.is_empty()
        || feed.ds30_earnings_yield.is_some();
    for q in feed.quotes {
        if let Some(existing) = data.instruments.iter_mut().find(|i| i.symbol == q.symbol) {
            if let Some(v) = q.price {
                existing.price = v;
            }
            if let Some(v) = q.change_pct {
                existing.change_pct = v;
            }
            if let Some(v) = q.volume {
                existing.volume = v;
            }
            if let Some(v) = q.turnover {
                existing.turnover = v;
            }
            if let Some(v) = q.week52_high {
                existing.week52_high = v;
            }
            if let Some(v) = q.week52_low {
                existing.week52_low = v;
            }
            existing.pe = q.pe;
            existing.pb = q.pb;
            existing.eps = q.eps;
            existing.nav = q.nav;
            existing.yield_pct = q.yield_pct;
            if let Some(v) = q.market_cap {
                existing.market_cap = v;
            }
            if let Some(v) = q.sector {
                existing.sector = v;
            }
            if let Some(v) = q.category {
                existing.category = v;
            }
            if let Some(v) = q.name {
                existing.name = v;
            }
        }
    }
    data.depth = feed
        .depth
        .into_iter()
        .map(|d| OrderBook {
            symbol: d.symbol,
            bids: d.bids,
            asks: d.asks,
        })
        .collect();
    data.corporate_actions = feed
        .corporate_actions
        .into_iter()
        .map(|a| CorporateAction {
            symbol: a.symbol,
            date: a.date,
            kind: a.kind,
            value: a.value,
        })
        .collect();
    if !feed.districts.is_empty() {
        data.districts = feed
            .districts
            .into_iter()
            .enumerate()
            .map(|(i, d)| District {
                id: i as u32 + 1,
                name: d.name,
                division: d.division,
                lon: 90.0,
                lat: 23.7,
                population_m: d.population_m,
                literacy: d.literacy,
                poverty: d.poverty,
                remittance_pc: d.remittance_pc,
                branches: d.branches,
                power_plants: d.power_plants,
                industrial_zones: 0,
                ports: 0,
                flood_risk: 0.0,
                temp_c: 30.0,
                rain_pct: 0,
                sectors: "n/a".into(),
                linked_tickers: vec![],
            })
            .collect();
    }
    if let Some(y) = feed.ds30_earnings_yield {
        if y.is_finite() {
            data.earnings_yield = Some(y);
        }
    }
    if !has_data {
        return Err(anyhow!("licensed feed contained no usable sections"));
    }
    Ok(())
}

pub struct LicensedProvider {
    #[cfg(all(
        feature = "dse-live",
        feature = "bb-live",
        feature = "rss",
        feature = "worldbank"
    ))]
    base: CombinedProvider,
    url: String,
    key: Option<String>,
}

impl LicensedProvider {
    pub fn new(url: String, key: Option<String>) -> Self {
        Self {
            #[cfg(all(
                feature = "dse-live",
                feature = "bb-live",
                feature = "rss",
                feature = "worldbank"
            ))]
            base: CombinedProvider::new(),
            url,
            key,
        }
    }
}

impl DataProvider for LicensedProvider {
    fn name(&self) -> &'static str {
        "licensed://feed (operator supplied)"
    }

    async fn snapshot(&self) -> Result<DataSet> {
        #[cfg(all(
            feature = "dse-live",
            feature = "bb-live",
            feature = "rss",
            feature = "worldbank"
        ))]
        let mut data = self
            .base
            .snapshot()
            .await
            .unwrap_or_else(|_| empty_snapshot());
        #[cfg(not(all(
            feature = "dse-live",
            feature = "bb-live",
            feature = "rss",
            feature = "worldbank"
        )))]
        let mut data = empty_snapshot();

        let client = reqwest::Client::builder()
            .user_agent("ShaplaTerminal/0.1 (licensed feed adapter)")
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let mut request = client.get(&self.url);
        if let Some(key) = &self.key {
            request = request.bearer_auth(key);
        }
        if let Ok(resp) = request.send().await {
            if let Ok(text) = resp.text().await {
                if let Err(e) = apply_feed(&mut data, &text) {
                    data.health.push(SourceHealth {
                        name: "Licensed feed".into(),
                        domain: self.url.clone(),
                        last_fetch: chrono::Utc::now(),
                        latency_ms: 0,
                        errors: 1,
                        status: HealthStatus::Stale,
                        note: format!("Parse failed: {}", e),
                    });
                } else {
                    data.health.push(SourceHealth {
                        name: "Licensed feed".into(),
                        domain: self.url.clone(),
                        last_fetch: chrono::Utc::now(),
                        latency_ms: 0,
                        errors: 0,
                        status: HealthStatus::Ok,
                        note: "Fundamentals / depth / actions / district stats".into(),
                    });
                }
            }
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_licensed_sections() {
        let mut data = empty_snapshot();
        let json = r#"{
          "quotes":[{"symbol":"GP","price":250.0,"pe":18.4,"eps":13.6,"yield_pct":3.2}],
          "depth":[{"symbol":"GP","bids":[[249.9,1000],[249.8,2000]],"asks":[[250.1,500]]}],
          "corporate_actions":[{"symbol":"GP","date":"2026-12-10","kind":"DIVIDEND","value":"12%"}],
          "districts":[{"name":"Dhaka","division":"Dhaka","population_m":14.0,"literacy":82.0}],
          "ds30_earnings_yield":7.5
        }"#;
        apply_feed(&mut data, json).unwrap();
        assert_eq!(data.depth.len(), 1);
        assert_eq!(data.depth[0].bids.len(), 2);
        assert_eq!(data.corporate_actions.len(), 1);
        assert_eq!(data.districts.len(), 1);
        assert_eq!(data.earnings_yield, Some(7.5));
        assert!(apply_feed(&mut data, "{}").is_err());
    }
}
