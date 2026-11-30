//! Default real-data provider: only sources that need no special permission.
//!
//! RSS headlines and World Bank macro indicators are fetched live. Everything
//! else stays empty with an explicit health note; no generated numbers are
//! shown to the user.

use anyhow::Result;
use shapla_core::{HealthStatus, MacroSeries, PeerCountry};
use std::{sync::OnceLock, time::Duration};

use crate::{
    empty::empty_snapshot,
    provider::DataProvider,
    rss::parse_feed,
    worldbank::{latest, parse_indicator, CPI_URL, GDP_URL},
};

type UrlPair = (String, String);
static URL_OVERRIDES: OnceLock<UrlPair> = OnceLock::new();

fn wb_urls() -> UrlPair {
    URL_OVERRIDES
        .get()
        .cloned()
        .unwrap_or_else(|| (GDP_URL.to_string(), CPI_URL.to_string()))
}

pub struct OpenDataProvider {
    client: reqwest::Client,
}

impl Default for OpenDataProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenDataProvider {
    pub fn with_sources(feeds: Vec<(String, String)>, gdp_url: String, cpi_url: String) -> Self {
        let _ = crate::rss::set_feeds(feeds);
        let _ = URL_OVERRIDES.set((gdp_url, cpi_url));
        Self::new()
    }

    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("ShaplaTerminal/0.1 (real public data; no scraping)")
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }

    async fn text(&self, url: &str) -> Result<String> {
        let resp = self.client.get(url).send().await?.error_for_status()?;
        Ok(resp.text().await?)
    }
}

impl DataProvider for OpenDataProvider {
    fn name(&self) -> &'static str {
        "open://rss+worldbank (real data)"
    }

    async fn snapshot(&self) -> Result<shapla_core::DataSet> {
        let mut data = empty_snapshot();

        let mut news = Vec::new();
        let mut rss_failures = 0;
        for (source, url) in crate::rss::configured_feeds() {
            match self.text(&url).await {
                Ok(text) => match parse_feed(&text, &source) {
                    Ok(mut items) => news.append(&mut items),
                    Err(_) => rss_failures += 1,
                },
                Err(_) => rss_failures += 1,
            }
        }
        if !news.is_empty() {
            news.truncate(32);
            data.news = news;
        }
        if let Some(h) = data.health.iter_mut().find(|h| h.name == "News RSS") {
            h.status = if rss_failures == 0 {
                HealthStatus::Ok
            } else {
                HealthStatus::Stale
            };
            h.note = format!(
                "Real headlines only; {} of {} feeds failed",
                rss_failures,
                crate::rss::configured_feeds().len()
            );
            h.last_fetch = chrono::Utc::now();
        }

        let (gdp_url, cpi_url) = wb_urls();
        let gdp = self.text(&gdp_url).await.and_then(|t| parse_indicator(&t));
        let cpi = self.text(&cpi_url).await.and_then(|t| parse_indicator(&t));
        if let (Ok(gdp), Ok(cpi)) = (&gdp, &cpi) {
            let gdp_latest = latest(gdp);
            let cpi_latest = latest(cpi);
            data.peers = [
                ("BGD", "Bangladesh"),
                ("IND", "India"),
                ("PAK", "Pakistan"),
                ("LKA", "Sri Lanka"),
                ("VNM", "Vietnam"),
            ]
            .iter()
            .map(|(code, name)| PeerCountry {
                code: (*code).into(),
                name: (*name).into(),
                gdp_growth: gdp_latest.get(*code).copied(),
                cpi: cpi_latest.get(*code).copied(),
                fx: "n/a".into(),
            })
            .collect();
            let years: Vec<String> = gdp
                .iter()
                .filter(|(c, _, _)| c == "BGD")
                .map(|(_, y, _)| y.clone())
                .collect();
            let values: Vec<f64> = gdp
                .iter()
                .filter(|(c, _, _)| c == "BGD")
                .map(|(_, _, v)| *v)
                .collect();
            if !values.is_empty() {
                data.macro_series.push(MacroSeries {
                    name: "GDP growth".into(),
                    unit: "%".into(),
                    years,
                    values,
                    source: "World Bank API (live)".into(),
                });
            }
            let cpi_years: Vec<String> = cpi
                .iter()
                .filter(|(c, _, _)| c == "BGD")
                .map(|(_, y, _)| y.clone())
                .collect();
            let cpi_values: Vec<f64> = cpi
                .iter()
                .filter(|(c, _, _)| c == "BGD")
                .map(|(_, _, v)| *v)
                .collect();
            if !cpi_values.is_empty() {
                data.macro_series.push(MacroSeries {
                    name: "CPI inflation".into(),
                    unit: "%".into(),
                    years: cpi_years,
                    values: cpi_values,
                    source: "World Bank API (live)".into(),
                });
            }
        }
        if let Some(h) = data.health.iter_mut().find(|h| h.name == "World Bank") {
            h.status = if gdp.is_ok() && cpi.is_ok() {
                HealthStatus::Ok
            } else {
                HealthStatus::Stale
            };
            h.note = "Live World Bank GDP/CPI for 5 countries".into();
            h.last_fetch = chrono::Utc::now();
        } else {
            data.health.push(shapla_core::SourceHealth {
                name: "World Bank".into(),
                domain: "api.worldbank.org".into(),
                last_fetch: chrono::Utc::now(),
                latency_ms: 0,
                errors: 0,
                status: HealthStatus::Stale,
                note: "World Bank API pending".into(),
            });
        }
        Ok(data)
    }
}
