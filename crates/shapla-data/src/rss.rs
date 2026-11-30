//! Opt-in RSS news provider. Headlines only — no article bodies are stored.
//!
//! Feeds below were verified reachable on 28 Nov 2026. Their `robots.txt`
//! files do not disallow RSS; TBS requests a 10-second crawl delay, so the
//! worker's default 30-second interval is respectful. Reduce it only with care.

use anyhow::{anyhow, Result};
use shapla_core::{HealthStatus, NewsItem, SourceHealth};
use std::{sync::OnceLock, time::Duration};

use crate::{empty::empty_snapshot, provider::DataProvider};

pub const FEEDS: [(&str, &str); 2] = [
    ("TBS Economy", "https://www.tbsnews.net/economy/rss.xml"),
    (
        "Daily Star",
        "https://www.thedailystar.net/frontpage/rss.xml",
    ),
];

static FEED_OVERRIDES: OnceLock<Vec<(String, String)>> = OnceLock::new();

pub fn set_feeds(feeds: Vec<(String, String)>) -> Result<(), Vec<(String, String)>> {
    FEED_OVERRIDES.set(feeds)
}

pub fn configured_feeds() -> Vec<(String, String)> {
    FEED_OVERRIDES.get().cloned().unwrap_or_else(|| {
        FEEDS
            .iter()
            .map(|(n, u)| (n.to_string(), u.to_string()))
            .collect()
    })
}

fn tag(xml: &str, name: &str) -> String {
    let open = format!("<{}>", name);
    let close = format!("</{}>", name);
    if let Some(pos) = xml.find(&open) {
        let rest = &xml[pos + open.len()..];
        if let Some(end) = rest.find(&close) {
            return strip(&rest[..end]);
        }
    }
    // Some feeds add attributes, e.g. <title type="html">.
    let prefix = format!("<{} ", name);
    if let Some(pos) = xml.find(&prefix) {
        let rest = &xml[pos..];
        if let Some(after) = rest.find('>') {
            let rest = &rest[after + 1..];
            if let Some(end) = rest.find(&close) {
                return strip(&rest[..end]);
            }
        }
    }
    String::new()
}

fn strip(input: &str) -> String {
    let text = input
        .trim()
        .trim_start_matches("<![CDATA[")
        .trim_end_matches("]]>")
        .replace("<![CDATA[", "")
        .replace("]]>", "");
    let mut out = String::new();
    let mut inside = false;
    for ch in text.chars() {
        match ch {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#039;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

const TOPICS: [(&str, &str); 22] = [
    ("bank", "BANK"),
    ("banking", "BANK"),
    ("loan", "BANK"),
    ("liquidity", "BANK"),
    ("bond", "BOND"),
    ("bonds", "BOND"),
    ("treasury", "BOND"),
    ("t-bill", "RATES"),
    ("inflation", "CPI"),
    ("cpi", "CPI"),
    ("price", "CPI"),
    ("prices", "CPI"),
    ("gdp", "GDP"),
    ("growth", "GDP"),
    ("economy", "GDP"),
    ("export", "TRADE"),
    ("import", "TRADE"),
    ("trade", "TRADE"),
    ("remittance", "REMIT"),
    ("electricity", "POWER"),
    ("energy", "POWER"),
    ("power", "POWER"),
];

fn extract_tags(headline: &str) -> Vec<String> {
    let lower = headline.to_ascii_lowercase();
    let mut out = vec!["LIVE".to_string()];
    for (needle, tag) in TOPICS {
        if lower.contains(needle) && !out.iter().any(|t| t == tag) {
            out.push(tag.to_string());
        }
        if out.len() >= 4 {
            break;
        }
    }
    out
}

/// Parse an RSS 2.0 document into headlines only.
pub fn parse_feed(xml: &str, source: &str) -> Result<Vec<NewsItem>> {
    if !xml.contains("<rss") && !xml.contains("<feed") {
        return Err(anyhow!("not an RSS/XML feed"));
    }
    let mut out = Vec::new();
    for chunk in xml.split("<item>").skip(1) {
        let item = chunk.split("</item>").next().unwrap_or(chunk);
        let headline = tag(item, "title");
        if headline.is_empty() {
            continue;
        }
        let published = tag(item, "pubDate");
        let parts: Vec<&str> = published.split_whitespace().collect();
        let month_num = |m: &str| -> u32 {
            match m.to_ascii_lowercase().as_str() {
                "jan" => 1,
                "feb" => 2,
                "mar" => 3,
                "apr" => 4,
                "may" => 5,
                "jun" => 6,
                "jul" => 7,
                "aug" => 8,
                "sep" => 9,
                "oct" => 10,
                "nov" => 11,
                "dec" => 12,
                _ => 0,
            }
        };
        let date = if parts.len() >= 4 {
            format!(
                "{:0>4}-{:0>2}-{:0>2}",
                parts[3],
                month_num(parts[2]),
                parts[1]
            )
        } else {
            String::new()
        };
        let time = parts
            .iter()
            .find(|p| p.contains(':'))
            .map(|s| s.chars().take(5).collect())
            .unwrap_or_default();
        out.push(NewsItem {
            date,
            time,
            source: source.to_string(),
            tags: extract_tags(&headline),
            sentiment: shapla_core::sentiment::score(&headline),
            important: false,
            headline: shapla_core::format::truncate_chars(&headline, 160),
            summary: None,
        });
    }
    if out.is_empty() {
        return Err(anyhow!("feed contained no <item> entries"));
    }
    Ok(out)
}

pub struct RssProvider {
    client: reqwest::Client,
}

impl Default for RssProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl RssProvider {
    pub fn with_feeds(feeds: Vec<(String, String)>) -> Self {
        // Store overrides in a process-wide slot read by `snapshot`.
        let _ = FEED_OVERRIDES.set(feeds);
        Self::new()
    }

    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("ShaplaTerminal/0.1 (RSS headlines only; opt-in)")
            .timeout(Duration::from_secs(12))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }
}

impl DataProvider for RssProvider {
    fn name(&self) -> &'static str {
        "RSS headlines (opt-in, English feeds)"
    }

    async fn snapshot(&self) -> Result<shapla_core::DataSet> {
        let mut data = empty_snapshot();
        let mut news = Vec::new();
        let mut failures = 0;
        for (source, url) in configured_feeds() {
            match self.client.get(url).send().await {
                Ok(resp) => match resp.text().await {
                    Ok(text) => match parse_feed(&text, &source) {
                        Ok(mut items) => news.append(&mut items),
                        Err(_) => failures += 1,
                    },
                    Err(_) => failures += 1,
                },
                Err(_) => failures += 1,
            }
        }
        if !news.is_empty() {
            news.extend(data.news.into_iter().take(12));
            news.truncate(32);
            data.news = news;
        }
        if let Some(h) = data.health.iter_mut().find(|h| h.name == "News RSS") {
            h.status = if failures == 0 {
                HealthStatus::Ok
            } else {
                HealthStatus::Stale
            };
            h.note = format!(
                "Live headlines only; {} of {} feeds failed",
                failures,
                FEEDS.len()
            );
            h.last_fetch = chrono::Utc::now();
        } else {
            data.health.push(SourceHealth {
                name: "News RSS".into(),
                domain: "tbsnews.net / thedailystar.net".into(),
                last_fetch: chrono::Utc::now(),
                latency_ms: 0,
                errors: failures,
                status: HealthStatus::Ok,
                note: "Headlines only; copyright respected".into(),
            });
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TBS: &str = include_str!("../../../tests/fixtures/tbs_economy.xml");
    const DS: &str = include_str!("../../../tests/fixtures/dailystar_frontpage.xml");

    #[test]
    fn parses_both_feeds() {
        let tbs = parse_feed(TBS, "TBS Economy").unwrap();
        assert!(tbs.len() >= 10);
        assert!(tbs.iter().all(|n| !n.headline.is_empty()));
        assert!(tbs
            .iter()
            .all(|n| !n.headline.contains("<") && !n.headline.contains("CDATA")));
        let ds = parse_feed(DS, "Daily Star").unwrap();
        assert!(ds.len() >= 5);
    }

    #[test]
    fn headlines_get_topical_tags() {
        let items = parse_feed(TBS, "TBS Economy").unwrap();
        assert!(items.iter().any(|n| n.tags.iter().any(|t| t != "LIVE")));
        assert!(items.iter().all(|n| n.tags.iter().any(|t| t == "LIVE")));
    }

    #[test]
    fn rejects_non_feeds() {
        assert!(parse_feed("<html></html>", "bad").is_err());
        assert!(parse_feed("<rss version=\"2.0\"></rss>", "empty").is_err());
    }
}
