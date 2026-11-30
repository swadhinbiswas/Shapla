//! PDF bulletin providers: BPDB (power), FFWC (flood), DAM (food prices).
//! Flow: fetch listing page -> find PDF link(s) -> fetch PDF -> raw saved -> text extracted -> stored in doc_text.
//! Numeric extraction is best-effort, flagged `parsed`, and MUST be validated against a saved fixture.

use crate::provider::{Ctx, Output, Provider, Record};
use anyhow::Result;
use async_trait::async_trait;
use regex::Regex;
use scraper::{Html, Selector};
use url::Url;

pub struct PdfListing {
    pub id: &'static str,
    pub kind: &'static str,
    pub listing_url: &'static str,
    /// substring a link href must contain (besides ending in .pdf); empty = any .pdf
    pub href_filter: &'static str,
    pub max_docs: usize,
    pub post: Option<fn(&str, &str) -> Vec<Record>>,
}

pub fn find_pdf_links(html: &str, base: &str, filter: &str) -> Vec<String> {
    let doc = Html::parse_document(html);
    let a = Selector::parse("a[href]").unwrap();
    let base = Url::parse(base).ok();
    let mut out = vec![];
    for el in doc.select(&a) {
        let href = el.value().attr("href").unwrap_or("");
        if !href.to_lowercase().contains(".pdf") || !href.contains(filter) {
            continue;
        }
        let abs = match &base {
            Some(b) => b.join(href).map(|u| u.to_string()).unwrap_or_default(),
            None => href.to_string(),
        };
        if !abs.is_empty() && !out.contains(&abs) {
            out.push(abs);
        }
    }
    out
}

pub async fn pdf_to_text(bytes: Vec<u8>) -> Result<String> {
    tokio::task::spawn_blocking(move || pdf_extract::extract_text_from_mem(&bytes).map_err(|e| anyhow::anyhow!("pdf: {e}")))
        .await?
}

#[async_trait]
impl Provider for PdfListing {
    fn id(&self) -> &'static str { self.id }
    async fn fetch(&self, ctx: &Ctx) -> Result<Output> {
        let Some((page, _)) = ctx.get_saved(self.id, self.listing_url, &[]).await? else {
            return Ok(Output { raw_id: None, records: vec![] });
        };
        let html = String::from_utf8_lossy(&page).to_string();
        let links = find_pdf_links(&html, self.listing_url, self.href_filter);
        let mut recs = vec![];
        let mut raw = None;
        // Assumes newest-first ordering on the page: verify per site.
        for link in links.into_iter().take(self.max_docs) {
            if let Some((bytes, rid)) = ctx.get_saved(self.id, &link, &[]).await? {
                raw = Some(rid);
                let text = pdf_to_text(bytes).await.unwrap_or_default();
                if text.trim().is_empty() {
                    continue; // scanned PDF: needs OCR, skip rather than store garbage
                }
                if let Some(post) = self.post {
                    recs.extend(post(&text, &link));
                }
                recs.push(Record::DocText { kind: self.kind.into(), title: link.rsplit('/').next().unwrap_or("").into(), url: link, as_of: None, text });
            }
        }
        Ok(Output { raw_id: raw, records: recs })
    }
}

/// Best-effort BPDB daily generation parse. Verify labels against a real fixture before trusting.
pub fn parse_bpdb(text: &str, _url: &str) -> Vec<Record> {
    let re = Regex::new(r"(?i)(maximum generation|total generation|demand|load shedding)[^0-9\n]{0,40}([0-9][0-9,]*\.?[0-9]*)").unwrap();
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    re.captures_iter(text)
        .filter_map(|c| {
            let label = c[1].to_lowercase().replace(' ', "_");
            let v: f64 = c[2].replace(',', "").parse().ok()?;
            Some(Record::Obs { series: format!("power.bpdb.{label}"), as_of: today.clone(), dims: String::new(), value: v, unit: "MW".into(), parsed: true })
        })
        .collect()
}

pub fn bpdb() -> PdfListing {
    PdfListing { id: "bpdb_daily", kind: "power_daily", listing_url: "https://misc.bpdb.gov.bd/daily-generation-archive", href_filter: "", max_docs: 1, post: Some(parse_bpdb) }
}

/// FFWC: text only for now (station tables vary by bulletin). Add `post` once a fixture exists.
pub fn ffwc() -> PdfListing {
    PdfListing { id: "ffwc", kind: "flood_bulletin", listing_url: "http://www.ffwc.gov.bd/", href_filter: "", max_docs: 1, post: None }
}

/// DAM daily price report: text only; commodity-row parsing needs a fixture.
pub fn dam() -> PdfListing {
    PdfListing { id: "dam_prices", kind: "food_prices", listing_url: "https://dam.gov.bd/market_daily_price_report", href_filter: "", max_docs: 1, post: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_and_resolves_links() {
        let html = r#"<a href="/files/a.pdf">a</a><a href="b.html">b</a><a href="/files/a.pdf">dup</a>"#;
        let l = find_pdf_links(html, "https://x.gov.bd/list", "");
        assert_eq!(l, vec!["https://x.gov.bd/files/a.pdf".to_string()]);
    }
    #[test]
    fn bpdb_extracts_numbers() {
        let r = parse_bpdb("Maximum Generation: 14,250 MW\nDemand 15000", "u");
        assert_eq!(r.len(), 2);
    }
}
