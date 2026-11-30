//! Live provider for sources with stable, documented public APIs.
//!
//! Everything else stays behind the same trait using the offline mock until a
//! source's structure and terms of use have been verified.

use anyhow::Result;
use shapla_core::{DataSet, NewsItem};
use std::time::Duration;

use crate::{mock::MockProvider, provider::DataProvider};

pub struct LiveProvider {
    mock: MockProvider,
    client: reqwest::Client,
}

impl Default for LiveProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveProvider {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("ShaplaTerminal/0.1 (research; public data only)")
            .timeout(Duration::from_secs(8))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            mock: MockProvider::default(),
            client,
        }
    }

    /// World Bank GDP growth (NY.GDP.MKTP.KD.ZG) for Bangladesh.
    async fn world_bank_gdp(&self) -> Result<Vec<f64>> {
        let url = "https://api.worldbank.org/v2/country/BGD/indicator/NY.GDP.MKTP.KD.ZG?format=json&per_page=12&date=2015:2025";
        let text = self
            .client
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        let parsed: serde_json::Value = serde_json::from_str(&text)?;
        let rows = parsed
            .get(1)
            .and_then(|v| v.as_array())
            .ok_or_else(|| anyhow::anyhow!("unexpected World Bank payload"))?;
        let mut values: Vec<f64> = rows
            .iter()
            .filter_map(|r| r.get("value").and_then(|v| v.as_f64()))
            .collect();
        values.reverse();
        if values.is_empty() {
            Err(anyhow::anyhow!("no World Bank values"))
        } else {
            Ok(values)
        }
    }

    /// Store headline + link + short snippet only; no article body is copied.
    async fn news(&self) -> Result<Vec<NewsItem>> {
        let feeds = [
            "https://www.tbsnews.net/economy/rss.xml",
            "https://www.thedailystar.net/frontpage/rss.xml",
        ];
        let mut out = Vec::new();
        for url in feeds {
            if let Ok(resp) = self.client.get(url).send().await {
                if let Ok(text) = resp.text().await {
                    for chunk in text.split("<item>").skip(1).take(8) {
                        let item = chunk.split("</item>").next().unwrap_or(chunk);
                        let title = tag(item, "title");
                        if title.is_empty() {
                            continue;
                        }
                        out.push(NewsItem {
                            date: String::new(),
                            time: "live".into(),
                            source: url.split('/').nth(2).unwrap_or("RSS").to_string(),
                            tags: vec!["LIVE".into()],
                            sentiment: 0.0,
                            important: false,
                            headline: decode_entities(&title),
                            summary: None,
                        });
                    }
                }
            }
            if out.len() >= 10 {
                break;
            }
        }
        if out.is_empty() {
            Err(anyhow::anyhow!("no RSS items"))
        } else {
            Ok(out)
        }
    }
}

fn tag(xml: &str, name: &str) -> String {
    let open = format!("<{}>", name);
    if let Some(rest) = xml.split(&open).nth(1) {
        if let Some(end) = rest.find(&format!("</{}>", name)) {
            return rest[..end].trim().to_string();
        }
    }
    String::new()
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

impl DataProvider for LiveProvider {
    fn name(&self) -> &'static str {
        "LiveProvider (World Bank + RSS; rest mocked)"
    }

    async fn snapshot(&self) -> Result<DataSet> {
        let mut data = self.mock.snapshot().await?;
        if let Ok(values) = self.world_bank_gdp().await {
            if let Some(series) = data
                .macro_series
                .iter_mut()
                .find(|s| s.name == "GDP growth")
            {
                let start = series.values.len().saturating_sub(values.len());
                for (slot, value) in series.values[start..].iter_mut().zip(values) {
                    *slot = value;
                }
                series.source = "World Bank API (live)".into();
            }
            mark_healthy(&mut data, "World Bank", "World Bank API reachable");
        }
        if let Ok(news) = self.news().await {
            let mut merged = news;
            merged.extend(data.news.into_iter().take(20));
            merged.truncate(24);
            data.news = merged;
            mark_healthy(&mut data, "News RSS", "RSS feeds reachable");
        }
        Ok(data)
    }
}

fn mark_healthy(data: &mut DataSet, name: &str, note: &str) {
    if let Some(h) = data.health.iter_mut().find(|h| h.name == name) {
        h.status = shapla_core::HealthStatus::Ok;
        h.note = note.into();
        h.errors = 0;
        h.last_fetch = chrono::Utc::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tag_parsing() {
        assert_eq!(tag("<title>Hello</title><link>x</link>", "title"), "Hello");
    }
}
