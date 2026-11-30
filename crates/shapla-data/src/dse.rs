//! DSE live-JSON parser and opt-in provider.
//!
//! ⚠️ `https://dsebd.org/robots.txt` currently contains `Disallow: /api`.
//! Nothing in this module makes a network request unless the `dse-live`
//! feature is compiled **and** the user passes `--dse-live`. Obtain permission
//! from the exchange before enabling it. The parser is fully testable offline
//! against the fixtures in `tests/fixtures/`.

use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use shapla_core::{Breadth, HealthStatus, IndexQuote, Mover, Quote, SourceHealth};
use std::time::{Duration, Instant};

use crate::{empty::empty_snapshot, provider::DataProvider};

pub const SNAPSHOT_URL: &str = "https://dsebd.org/api/live/snapshot";
pub const INTRADAY_URL: &str = "https://dsebd.org/api/live/index-intraday?code=DSEX";
/// One year of real daily index closes — the longest public range offered.
pub const HISTORY_URL: &str = "https://www.dse.com.bd/api/live/index-history?code=DSEX&range=1Y";

/// Public history is available only for the three exchange indices.
pub fn history_url(code: &str) -> String {
    format!(
        "https://www.dse.com.bd/api/live/index-history?code={}&range=1Y",
        code
    )
}

/// Parsed exchange data. Everything not present here stays mocked.
#[derive(Clone)]
pub struct ParsedMarket {
    pub indices: Vec<IndexQuote>,
    pub instruments: Vec<Quote>,
    pub movers: Vec<Mover>,
    pub trade_time: String,
    pub breadth: Breadth,
    pub session_phase: Option<String>,
    pub session_date: Option<String>,
    pub market_cap_bdt: f64,
    pub trades: u64,
    pub volume: f64,
    pub prev_session: Option<shapla_core::SessionStats>,
    pub next_session: Option<shapla_core::NextSession>,
    pub trading_day: Option<bool>,
    pub turnover_history: Vec<f64>,
    pub daily_adv: Vec<f64>,
    pub daily_dec: Vec<f64>,
    pub traded_rows: usize,
    pub total_rows: usize,
}

fn field<'a>(row: &'a [Value], cols: &[String], name: &str) -> Option<&'a Value> {
    cols.iter().position(|c| c == name).and_then(|i| row.get(i))
}

fn as_f64(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

fn as_str(v: Option<&Value>) -> &str {
    v.and_then(Value::as_str).unwrap_or("")
}

fn index_name(key: &str) -> &'static str {
    match key {
        "DSEX" => "DSE All Share Price Index",
        "DSES" => "DSE Shariah Index",
        "DS30" => "DSE 30",
        "CASPI" => "CSE All Share Price Index",
        "CSE30" => "CSE 30",
        _ => "Index",
    }
}

/// Parse a `/api/live/snapshot` payload. `history` is the intraday series used
/// for the DSEX sparkline; it may be empty.
pub fn parse_snapshot(text: &str, history: &[f64]) -> Result<ParsedMarket> {
    let root: Value = serde_json::from_str(text).context("invalid DSE snapshot JSON")?;
    let market = root
        .get("market")
        .ok_or_else(|| anyhow!("snapshot has no market object"))?;
    let prices = root
        .get("prices")
        .ok_or_else(|| anyhow!("snapshot has no prices object"))?;

    let mut indices = Vec::new();
    if let Some(rows) = market.get("indices").and_then(Value::as_array) {
        for r in rows {
            let key = as_str(r.get("key")).to_string();
            if key.is_empty() {
                continue;
            }
            indices.push(IndexQuote {
                name: index_name(&key).to_string(),
                symbol: key.clone(),
                value: as_f64(r.get("value")),
                change_pct: as_f64(r.get("percent")),
                turnover: 0.0,
                history: if key == "DSEX" {
                    history.to_vec()
                } else {
                    Vec::new()
                },
                history_dates: vec![],
                source: "DSE live JSON (opt-in, delayed)".into(),
            });
        }
    }
    if let Some(total) = market.get("totals") {
        let turnover = as_f64(total.get("turnover")) * 1e6; // API reports million BDT
        for idx in &mut indices {
            idx.turnover = turnover;
        }
    }

    let cols: Vec<String> = prices
        .get("cols")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default();
    let mut instruments = Vec::new();
    let total_rows = prices
        .get("rows")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    if let Some(rows) = prices.get("rows").and_then(Value::as_array) {
        for row in rows {
            let row = match row.as_array() {
                Some(r) => r,
                None => continue,
            };
            let symbol = as_str(field(row, &cols, "code")).to_string();
            if symbol.is_empty() {
                continue;
            }
            let price = as_f64(field(row, &cols, "ltp"));
            if price <= 0.0 {
                continue;
            }
            let asset_type = as_str(field(row, &cols, "assetType"));
            let category = if asset_type == "MF" || asset_type == "ETF" {
                "Fund".to_string()
            } else {
                as_str(field(row, &cols, "category")).to_string()
            };
            let sector = {
                let s = as_str(field(row, &cols, "sector"));
                if s.is_empty() {
                    "Other".to_string()
                } else {
                    s.to_string()
                }
            };
            instruments.push(Quote {
                name: symbol.clone(),
                symbol,
                price,
                prev_close: as_f64(field(row, &cols, "ycp")),
                open: as_f64(field(row, &cols, "open")),
                day_high: as_f64(field(row, &cols, "high")),
                day_low: as_f64(field(row, &cols, "low")),
                trade_count: field(row, &cols, "trades")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                change_pct: as_f64(field(row, &cols, "percent")),
                volume: as_f64(field(row, &cols, "volume")),
                turnover: as_f64(field(row, &cols, "value")) * 1e6,
                sector,
                category,
                // The API exposes the session's high/low, not a 52-week range.
                // `DataSet.live_prices` tells the UI to label these as Day H/L.
                week52_high: as_f64(field(row, &cols, "high")),
                week52_low: as_f64(field(row, &cols, "low")),
                pe: None,
                pb: None,
                eps: None,
                nav: None,
                yield_pct: None,
                market_cap: 0.0,
            });
        }
    }
    if indices.is_empty() || instruments.is_empty() {
        return Err(anyhow!(
            "snapshot contained no usable indices or instruments"
        ));
    }

    let breadth = {
        let b = market.get("breadth");
        let n = |k: &str| {
            b.and_then(|v| v.get(k))
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32
        };
        Breadth {
            advanced: n("advanced"),
            declined: n("declined"),
            unchanged: n("unchanged"),
            traded: n("traded"),
        }
    };
    let totals = market.get("totals");
    let trade_time = totals
        .and_then(|v| v.get("tradeTime"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let market_cap_bdt = totals
        .and_then(|v| v.get("marketCap"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let trades = totals
        .and_then(|v| v.get("trades"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let volume = totals
        .and_then(|v| v.get("volume"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let session = market.get("session");
    let session_phase = session
        .and_then(|v| v.get("phase"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let session_date = session
        .and_then(|v| v.get("sessionDate"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let trading_day = session
        .and_then(|v| v.get("tradingDay"))
        .and_then(Value::as_bool);
    let prev_session = market
        .get("previousSession")
        .map(|p| shapla_core::SessionStats {
            date: as_str(p.get("date")).to_string(),
            turnover: as_f64(p.get("turnover")),
            volume: as_f64(p.get("volume")),
            trades: p.get("trades").and_then(Value::as_u64).unwrap_or(0),
            advanced: p.get("advanced").and_then(Value::as_u64).unwrap_or(0) as u32,
            declined: p.get("declined").and_then(Value::as_u64).unwrap_or(0) as u32,
            unchanged: p.get("unchanged").and_then(Value::as_u64).unwrap_or(0) as u32,
        });
    let next_session = session
        .and_then(|v| v.get("next"))
        .map(|n| shapla_core::NextSession {
            date: as_str(n.get("date")).to_string(),
            pre_opening: as_str(n.get("preOpening")).to_string(),
            opening: as_str(n.get("opening")).to_string(),
            closing: as_str(n.get("closing")).to_string(),
            post_closing: as_str(n.get("postClosing")).to_string(),
        });

    let mut movers = Vec::new();
    if let Some(groups) = market.get("movers") {
        for side in ["gainers", "losers"] {
            if let Some(rows) = groups.get(side).and_then(Value::as_array) {
                for row in rows {
                    movers.push(Mover {
                        symbol: as_str(row.get("code")).to_string(),
                        price: as_f64(row.get("ltp")),
                        change_pct: as_f64(row.get("percent")),
                        open: as_f64(row.get("open")),
                        high: as_f64(row.get("high")),
                        low: as_f64(row.get("low")),
                    });
                }
            }
        }
    }

    let traded_rows = instruments.len();
    // topMovers cp/ol provide a second mover view with closep/ycp/pct.
    if let Some(top) = market.get("topMovers") {
        for side in ["cp", "ol"] {
            if let Some(groups) = top.get(side) {
                for group in ["gainers", "losers"] {
                    if let Some(rows) = groups.get(group).and_then(Value::as_array) {
                        for row in rows {
                            let symbol = as_str(row.get("code")).to_string();
                            if symbol.is_empty() {
                                continue;
                            }
                            movers.push(Mover {
                                symbol,
                                price: as_f64(row.get("closep")),
                                change_pct: as_f64(row.get("pct")),
                                open: as_f64(row.get("ycp")),
                                high: as_f64(row.get("high")),
                                low: as_f64(row.get("low")),
                            });
                        }
                    }
                }
            }
        }
    }
    let daily = market.get("dailyTotals").and_then(Value::as_array);
    let turnover_history: Vec<f64> = daily
        .map(|rows| rows.iter().map(|r| as_f64(r.get("turnover"))).collect())
        .unwrap_or_default();
    let daily_adv: Vec<f64> = daily
        .map(|rows| rows.iter().map(|r| as_f64(r.get("advanced"))).collect())
        .unwrap_or_default();
    let daily_dec: Vec<f64> = daily
        .map(|rows| rows.iter().map(|r| as_f64(r.get("declined"))).collect())
        .unwrap_or_default();

    Ok(ParsedMarket {
        indices,
        instruments,
        movers,
        trade_time,
        breadth,
        session_phase,
        session_date,
        market_cap_bdt,
        trades,
        volume,
        prev_session,
        next_session,
        trading_day,
        turnover_history,
        daily_adv,
        daily_dec,
        traded_rows,
        total_rows,
    })
}

fn parse_points(text: &str) -> Result<Vec<f64>> {
    let root: Value = serde_json::from_str(text).context("invalid DSE points JSON")?;
    let points = root
        .get("points")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("payload has no points array"))?;
    let values: Vec<f64> = points
        .iter()
        .filter_map(|p| p.get("value").and_then(Value::as_f64))
        .collect();
    if values.is_empty() {
        return Err(anyhow!("points array was empty"));
    }
    Ok(values)
}

pub fn parse_intraday(text: &str) -> Result<Vec<f64>> {
    parse_points(text)
}

pub fn parse_history(text: &str) -> Result<Vec<f64>> {
    parse_points(text)
}

/// Real dated index history. Both arrays have the same length and order.
pub fn parse_history_points(text: &str) -> Result<(Vec<String>, Vec<f64>)> {
    let root: Value = serde_json::from_str(text).context("invalid DSE history JSON")?;
    let points = root
        .get("points")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("payload has no points array"))?;
    let mut dates = Vec::with_capacity(points.len());
    let mut values = Vec::with_capacity(points.len());
    for p in points {
        if let Some(v) = p.get("value").and_then(Value::as_f64) {
            dates.push(as_str(p.get("t")).to_string());
            values.push(v);
        }
    }
    if values.is_empty() {
        return Err(anyhow!("points array was empty"));
    }
    Ok((dates, values))
}

/// Opt-in provider. All non-market domains are filled from the mock snapshot.
pub struct DseJsonProvider {
    client: reqwest::Client,
}

impl Default for DseJsonProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl DseJsonProvider {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("ShaplaTerminal/0.1 (research; opt-in; public JSON)")
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }

    async fn get(&self, url: &str) -> Result<String> {
        let resp = self.client.get(url).send().await?.error_for_status()?;
        Ok(resp.text().await?)
    }
}

/// Apply a parsed exchange snapshot to an empty dataset. Shared by the live
/// provider and the ETL silver stage so both produce identical typed data.
pub fn apply_snapshot(parsed: ParsedMarket) -> shapla_core::DataSet {
    let mut data = empty_snapshot();
    data.indices = parsed.indices;
    data.instruments = parsed.instruments;
    // Sector summaries derived from the exchange's own sector column.
    let mut groups: std::collections::BTreeMap<String, (f64, f64, usize)> =
        std::collections::BTreeMap::new();
    for q in &data.instruments {
        let e = groups.entry(q.sector.clone()).or_insert((0.0, 0.0, 0));
        e.0 += q.change_pct * q.turnover;
        e.1 += q.turnover;
        e.2 += 1;
    }
    data.sectors = groups
        .into_iter()
        .map(
            |(name, (change, turnover, _count))| shapla_core::SectorSummary {
                name,
                // Turnover-weighted sector return, not a naive mean.
                change_pct: if turnover <= 0.0 {
                    0.0
                } else {
                    change / turnover
                },
                turnover,
                count: _count,
            },
        )
        .collect();
    data.movers = parsed.movers;
    data.breadth = Some(parsed.breadth);
    data.session_phase = parsed.session_phase;
    data.session_date = parsed.session_date;
    data.market_cap_bdt = parsed.market_cap_bdt;
    data.total_trades = parsed.trades;
    data.total_volume = parsed.volume;
    data.as_of = if parsed.trade_time.is_empty() {
        None
    } else {
        Some(parsed.trade_time.clone())
    };
    data.turnover_history = parsed.turnover_history.clone();
    data.daily_adv = parsed.daily_adv.clone();
    data.daily_dec = parsed.daily_dec.clone();
    data.listed_count = parsed.total_rows;
    data.prev_session = parsed.prev_session.clone();
    data.next_session = parsed.next_session.clone();
    data.trading_day = parsed.trading_day;
    data.live_prices = true;
    data
}

impl DataProvider for DseJsonProvider {
    fn name(&self) -> &'static str {
        "DSE live JSON (opt-in — verify permission)"
    }

    async fn snapshot(&self) -> Result<shapla_core::DataSet> {
        let started = Instant::now();
        let snapshot = self.get(SNAPSHOT_URL).await?;
        let intraday = self.get(INTRADAY_URL).await.unwrap_or_default();
        let history = parse_intraday(&intraday).unwrap_or_default();
        let parsed = parse_snapshot(&snapshot, &history)?;

        let mut data = apply_snapshot(parsed.clone());

        // Historical candles are NOT synthesised. They remain empty until a
        // licensed history feed supplies them, so charts show "requires feed".
        // Real one-year daily closes for all three public indices. This is the
        // longest history the exchange exposes without a licensed feed.
        for code in ["DSEX", "DS30", "DSES"] {
            if let Ok(h) = self.get(&history_url(code)).await {
                if let Ok((dates, values)) = parse_history_points(&h) {
                    if let Some(idx) = data.indices.iter_mut().find(|i| i.symbol == code) {
                        idx.history_dates = dates;
                        idx.history = values;
                    }
                }
            }
        }

        let latency = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
        data.health.push(SourceHealth {
            name: "DSE live JSON".into(),
            domain: "dsebd.org/api/live".into(),
            last_fetch: chrono::Utc::now(),
            latency_ms: latency,
            errors: 0,
            status: HealthStatus::Ok,
            note: format!(
                "Opt-in only; robots.txt disallows /api. {} · {} adv/{} dec · {}/{} rows traded · {} daily totals. Delayed/unofficial.",
                parsed.trade_time,
                parsed.breadth.advanced,
                parsed.breadth.declined,
                parsed.traded_rows,
                parsed.total_rows,
                parsed.turnover_history.len()
            ),
        });
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNAPSHOT: &str = include_str!("../../../tests/fixtures/dse_snapshot.json");
    const INTRADAY: &str = include_str!("../../../tests/fixtures/dse_intraday.json");
    const HISTORY: &str = include_str!("../../../tests/fixtures/dse_index_history.json");

    #[test]
    fn parses_live_snapshot() {
        let history = parse_intraday(INTRADAY).unwrap();
        assert!(history.len() > 50);
        let parsed = parse_snapshot(SNAPSHOT, &history).unwrap();
        assert_eq!(parsed.indices.len(), 3);
        assert!(parsed.indices.iter().any(|i| i.symbol == "DSEX"));
        // 629 symbols in the fixture, 383 with a positive last price.
        assert_eq!(parsed.instruments.len(), 383);
        assert_eq!(parsed.indices[0].source, "DSE live JSON (opt-in, delayed)");
        assert_eq!(
            (
                parsed.breadth.advanced,
                parsed.breadth.declined,
                parsed.breadth.unchanged
            ),
            (143, 182, 58)
        );
        assert!(parsed.movers.len() >= 20);
        assert_eq!(parsed.turnover_history.len(), 10);
        assert_eq!((parsed.traded_rows, parsed.total_rows), (383, 629));
        assert!(parsed.market_cap_bdt > 0.0);
        assert!(parsed.instruments.iter().all(|q| q.pe.is_none()));
    }

    #[test]
    fn parses_history_ranges() {
        assert!(parse_history(HISTORY).unwrap().len() > 10);
    }

    #[test]
    fn truncated_fixtures_never_panic() {
        for step in [1usize, 17, 257, 4093, 65_000] {
            if let Some(slice) = SNAPSHOT.get(..step) {
                let _ = parse_snapshot(slice, &[]);
            }
        }
        let _ = parse_snapshot("\u{0}{ bad json", &[]);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_snapshot("not json", &[]).is_err());
        assert!(parse_snapshot("{}", &[]).is_err());
        assert!(parse_points("{}").is_err());
    }
}
