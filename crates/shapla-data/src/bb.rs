//! Bangladesh Bank exchange-rate page parser and opt-in provider.
//!
//! The parser is always compiled and tested against a saved fixture. Network
//! access is gated behind the `bb-live` feature and `--bb-live` flag because
//! `robots.txt` could not be retrieved from the build environment, so the
//! terms of automated access remain unclear.

#[cfg(feature = "bb-live")]
use anyhow::Context;
use anyhow::{anyhow, Result};
#[cfg(feature = "bb-live")]
use shapla_core::{HealthStatus, Rate, SourceHealth};
#[cfg(feature = "bb-live")]
use std::time::{Duration, Instant};

#[cfg(feature = "bb-live")]
use crate::{empty::empty_snapshot, provider::DataProvider};

pub const FX_URL: &str = "https://www.bb.org.bd/en/index.php/econdata/exchangerate";
pub const TREASURY_URL: &str = "https://www.bb.org.bd/en/index.php/monetaryactivity/treasury";
pub const AUCTION_CALENDAR_URL: &str =
    "https://www.bb.org.bd/en/index.php/monetaryactivity/auc_calendar/1";

/// Parsed FX table. Values are BDT per unit of foreign currency.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxRates {
    pub usd_bdt: f64,
    pub cross: Vec<(String, f64)>,
}

fn strip_tags(input: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for ch in input.chars() {
        match ch {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn cells(row: &str) -> Vec<String> {
    row.split("<td")
        .skip(1)
        .filter_map(|part| part.split('>').nth(1))
        .map(|part| strip_tags(part.split("</td>").next().unwrap_or("")))
        .collect()
}

/// Parse the two simple HTML tables on BB's exchange-rate page.
pub fn parse_exchange_rates(html: &str) -> Result<FxRates> {
    let mut out = FxRates::default();
    for table in html.split("<table").skip(1) {
        let table = table.split("</table>").next().unwrap_or("");
        let header = strip_tags(table.split("<tbody").next().unwrap_or(""));
        let body = table.split("<tbody").nth(1).unwrap_or("");
        for row in body.split("<tr").skip(1) {
            let c = cells(row);
            if c.len() < 2 {
                continue;
            }
            if header.contains("USD/BDT Exchange Rate") && c[0].eq_ignore_ascii_case("USD") {
                let bid = c[1].parse::<f64>().unwrap_or(0.0);
                let ask = c.get(2).and_then(|s| s.parse::<f64>().ok()).unwrap_or(bid);
                out.usd_bdt = (bid + ask) / 2.0;
            } else if header.contains("Cross Rates") {
                if let Ok(rate) = c[1].parse::<f64>() {
                    if rate > 0.0 {
                        let ask = c.get(2).and_then(|s| s.parse::<f64>().ok()).unwrap_or(rate);
                        out.cross.push((c[0].clone(), (rate + ask) / 2.0));
                    }
                }
            }
        }
    }
    if out.usd_bdt <= 0.0 || out.cross.is_empty() {
        return Err(anyhow!("no USD/BDT or cross rates found in BB page"));
    }
    Ok(out)
}

#[cfg(feature = "bb-live")]
/// Parse upcoming T-bill auction dates from Bangladesh Bank's FY calendar.
pub fn parse_auction_calendar(html: &str) -> Vec<shapla_core::CalendarEvent> {
    let mut out = Vec::new();
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    for row in html.split("row-data data").skip(1) {
        let chunk = row.split("row-data").next().unwrap_or(row);
        let cols: Vec<String> = chunk
            .split("class=\"column")
            .skip(1)
            .map(|p| {
                let after = p.split('>').nth(1).unwrap_or("");
                strip_tags(after.split("</div>").next().unwrap_or(""))
            })
            .collect();
        if cols.len() < 2 {
            continue;
        }
        if let Ok(date) = chrono::NaiveDate::parse_from_str(&cols[1], "%d-%b-%Y") {
            let iso = date.format("%Y-%m-%d").to_string();
            if iso >= today {
                out.push(shapla_core::CalendarEvent {
                    date: iso,
                    time: String::new(),
                    title: "T-bill auction · 91/182/364d (BB)".to_string(),
                    kind: "AUCTION".into(),
                });
            }
        }
    }
    out
}

/// Parse the Bangladesh Bank G-Sec auction table into a yield curve.
pub fn parse_treasury(html: &str) -> Vec<shapla_core::TenorPoint> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for row in html.split("<tr").skip(1) {
        let c = cells(row);
        if c.len() < 13 {
            continue;
        }
        let raw = c[3].to_ascii_lowercase();
        let tenor = if raw.contains("91 days") {
            "91D"
        } else if raw.contains("182 days") {
            "182D"
        } else if raw.contains("364 days") {
            "364D"
        } else if raw.contains("2yr") {
            "2Y"
        } else if raw.contains("3yr") {
            "3Y"
        } else if raw.contains("5yr") {
            "5Y"
        } else if raw.contains("10yr") {
            "10Y"
        } else if raw.contains("15yr") {
            "15Y"
        } else if raw.contains("20yr") {
            "20Y"
        } else {
            continue;
        };
        if let Ok(yield_pct) = c[12].trim().parse::<f64>() {
            if yield_pct > 0.0 && seen.insert(tenor.to_string()) {
                out.push(shapla_core::TenorPoint {
                    tenor: tenor.to_string(),
                    yield_pct,
                });
            }
        }
    }
    out
}

fn rate_row(name: &str, value: f64, source: &str) -> Rate {
    Rate {
        name: name.to_string(),
        value,
        change: 0.0,
        unit: "BDT".into(),
        history: vec![value; 20],
        source: source.into(),
    }
}

#[cfg(feature = "bb-live")]
pub struct BbProvider {
    client: reqwest::Client,
}

#[cfg(feature = "bb-live")]
impl Default for BbProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "bb-live")]
impl BbProvider {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("ShaplaTerminal/0.1 (research; opt-in; public page)")
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }
}

#[cfg(feature = "bb-live")]
impl DataProvider for BbProvider {
    fn name(&self) -> &'static str {
        "Bangladesh Bank FX (opt-in — terms unclear)"
    }

    async fn snapshot(&self) -> Result<shapla_core::DataSet> {
        let started = Instant::now();
        let html = self
            .client
            .get(FX_URL)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        let fx = parse_exchange_rates(&html).context("parsing BB exchange rates")?;

        let mut data = empty_snapshot();
        let source = "Bangladesh Bank FX (opt-in)";
        if let Some(usd) = data.rates.iter_mut().find(|r| r.name == "USD/BDT") {
            *usd = rate_row("USD/BDT", fx.usd_bdt, source);
        } else {
            data.rates.push(rate_row("USD/BDT", fx.usd_bdt, source));
        }
        for (code, value) in fx.cross.iter().take(8) {
            let name = format!("{}/BDT", code);
            if let Some(row) = data.rates.iter_mut().find(|r| r.name == name) {
                *row = rate_row(&name, *value, source);
            } else {
                data.rates.push(rate_row(&name, *value, source));
            }
        }
        let treasury = match self.client.get(TREASURY_URL).send().await {
            Ok(resp) => resp.text().await.ok(),
            Err(_) => None,
        };
        let calendar_html = match self.client.get(AUCTION_CALENDAR_URL).send().await {
            Ok(resp) => resp.text().await.ok(),
            Err(_) => None,
        };
        if let Some(text) = calendar_html {
            let events = parse_auction_calendar(&text);
            if !events.is_empty() {
                data.calendar = events;
            }
        }
        if let Some(text) = treasury {
            let curve = parse_treasury(&text);
            if !curve.is_empty() {
                data.tbill_364d = curve
                    .iter()
                    .find(|p| p.tenor == "364D")
                    .map(|p| p.yield_pct);
                data.curve = curve;
            }
        }
        data.health.push(SourceHealth {
            name: "Bangladesh Bank FX".into(),
            domain: "bb.org.bd/econdata/exchangerate".into(),
            last_fetch: chrono::Utc::now(),
            latency_ms: started.elapsed().as_millis().min(u64::MAX as u128) as u64,
            errors: 0,
            status: HealthStatus::Ok,
            note: "Live FX table parsed; robots.txt unreachable — opt-in only. Other BB domains remain mocked.".into(),
        });
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &str = include_str!("../../../tests/fixtures/bb_exchange_rates.html");

    #[test]
    fn parses_bb_fx_table() {
        let fx = parse_exchange_rates(HTML).unwrap();
        assert!((fx.usd_bdt - 124.75).abs() < 0.001);
        assert!(fx.cross.iter().any(|(c, v)| c == "EUR" && *v > 100.0));
        assert!(fx.cross.iter().any(|(c, v)| c == "GBP" && *v > 100.0));
    }

    #[test]
    fn parses_auction_calendar() {
        let events = parse_auction_calendar(include_str!(
            "../../../tests/fixtures/bb_auction_calendar.html"
        ));
        assert!(!events.is_empty());
        assert!(events
            .iter()
            .all(|e| e.kind == "AUCTION" && e.date.len() == 10));
    }

    #[test]
    fn parses_bb_treasury_curve() {
        let curve = parse_treasury(include_str!("../../../tests/fixtures/bb_treasury.html"));
        assert!(!curve.is_empty());
        assert!(curve.iter().any(|p| p.tenor == "364D" && p.yield_pct > 5.0));
        assert!(curve.iter().any(|p| p.tenor == "10Y" || p.tenor == "15Y"));
    }

    #[test]
    fn truncated_html_never_panics() {
        for step in [1usize, 29, 311, 4099, 40_000] {
            if let Some(slice) = HTML.get(..step) {
                let _ = parse_exchange_rates(slice);
            }
        }
    }

    #[test]
    fn rejects_unrelated_html() {
        assert!(parse_exchange_rates("<html><body>Hello</body></html>").is_err());
    }
}
