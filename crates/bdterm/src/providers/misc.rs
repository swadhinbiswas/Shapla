//! RSS news (headline + link + snippet only), DSE/CSE guard, and user CSV import.

use crate::provider::{Ctx, Output, Provider, Record};
use anyhow::{bail, Result};
use async_trait::async_trait;

// ───────────── RSS ─────────────
pub struct NewsRss;

pub fn parse_feed(feed_url: &str, bytes: &[u8]) -> Vec<Record> {
    let Ok(feed) = feed_rs::parser::parse(bytes) else { return vec![] };
    feed.entries
        .into_iter()
        .filter_map(|e| {
            let link = e.links.first()?.href.clone();
            let title = e.title?.content;
            let summary = e.summary.map(|s| s.content.chars().take(280).collect::<String>());
            Some(Record::News {
                feed: feed_url.into(),
                link,
                title,
                published: e.published.or(e.updated).map(|d| d.to_rfc3339()),
                summary,
            })
        })
        .collect()
}

#[async_trait]
impl Provider for NewsRss {
    fn id(&self) -> &'static str { "news_rss" }
    async fn fetch(&self, ctx: &Ctx) -> Result<Output> {
        // feeds.txt: one RSS URL per line. Add outlet feeds you have checked the terms for.
        let list = std::fs::read_to_string("feeds.txt").unwrap_or_default();
        let mut recs = vec![];
        for url in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Some((b, _)) = ctx.get_saved(self.id(), url, &[]).await? {
                recs.extend(parse_feed(url, &b));
            }
        }
        Ok(Output { raw_id: None, records: recs })
    }
}

// ───────────── DSE / CSE: deliberately NOT scraped ─────────────
pub struct ExchangeGuard(pub &'static str);

#[async_trait]
impl Provider for ExchangeGuard {
    fn id(&self) -> &'static str { self.0 }
    async fn fetch(&self, _ctx: &Ctx) -> Result<Output> {
        bail!("automated access to this exchange site is not permitted: get a data licence, or use `import-prices <file.csv>`")
    }
}

// ───────────── user-supplied CSV: ticker,date,close,volume ─────────────
pub fn parse_price_csv(text: &str, prefix: &str) -> Vec<Record> {
    let mut out = vec![];
    for (i, line) in text.lines().enumerate() {
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        if f.len() < 3 || (i == 0 && f[2].parse::<f64>().is_err()) {
            continue; // header or malformed
        }
        let (ticker, date) = (f[0], f[1]);
        if let Ok(close) = f[2].parse::<f64>() {
            out.push(Record::Obs { series: format!("{prefix}.close"), as_of: date.into(), dims: ticker.into(), value: close, unit: "BDT".into(), parsed: false });
        }
        if let Some(vol) = f.get(3).and_then(|v| v.parse::<f64>().ok()) {
            out.push(Record::Obs { series: format!("{prefix}.volume"), as_of: date.into(), dims: ticker.into(), value: vol, unit: "shares".into(), parsed: false });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_skips_header() {
        let r = parse_price_csv("ticker,date,close,volume\nGP,2026-11-27,310.5,1200\n", "dse");
        assert_eq!(r.len(), 2);
    }
}
