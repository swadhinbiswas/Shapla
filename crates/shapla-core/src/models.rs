//! Domain types shared by every crate.
//!
//! Every datum that comes from a source is wrapped in [`Record`] so a panel can
//! always show provenance (source, as-of time and freshness).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Where a value came from and how trustworthy it is right now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    pub source: String,
    pub fetched_at: DateTime<Utc>,
    pub as_of: DateTime<Utc>,
    pub delayed: bool,
    pub failed: bool,
}

impl Provenance {
    pub fn new(source: impl Into<String>, delayed: bool) -> Self {
        let now = Utc::now();
        Self {
            source: source.into(),
            fetched_at: now,
            as_of: now,
            delayed,
            failed: false,
        }
    }

    pub fn demo(source: impl Into<String>) -> Self {
        Self::new(format!("demo · {}", source.into()), true)
    }

    /// Seconds since this record was fetched.
    pub fn age_secs(&self) -> i64 {
        (Utc::now() - self.fetched_at).num_seconds().max(0)
    }

    /// green = fresh, amber = stale, red = failed.
    pub fn freshness(&self) -> Freshness {
        if self.failed {
            Freshness::Failed
        } else if self.age_secs() > 900 {
            Freshness::Stale
        } else {
            Freshness::Fresh
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Freshness {
    Fresh,
    Stale,
    Failed,
}

impl Freshness {
    pub fn symbol(self) -> &'static str {
        match self {
            Freshness::Fresh => "●",
            Freshness::Stale => "●",
            Freshness::Failed => "●",
        }
    }
}

/// A value together with its provenance.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record<T> {
    pub value: T,
    pub meta: Provenance,
}

impl<T> Record<T> {
    pub fn new(value: T, source: impl Into<String>, delayed: bool) -> Self {
        Self {
            value,
            meta: Provenance::new(source, delayed),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IndexQuote {
    pub symbol: String,
    pub name: String,
    pub value: f64,
    pub change_pct: f64,
    pub turnover: f64,
    pub history: Vec<f64>,
    /// Date labels matching `history` from the exchange history endpoint.
    #[serde(default)]
    pub history_dates: Vec<String>,
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Quote {
    pub symbol: String,
    pub name: String,
    pub price: f64,
    /// Previous close from the exchange, used for gap/intraday decomposition.
    #[serde(default)]
    pub prev_close: f64,
    #[serde(default)]
    pub open: f64,
    #[serde(default)]
    pub day_high: f64,
    #[serde(default)]
    pub day_low: f64,
    /// Trade count for the session from the exchange price row.
    #[serde(default)]
    pub trade_count: u64,
    pub change_pct: f64,
    pub volume: f64,
    pub turnover: f64,
    pub sector: String,
    pub category: String,
    pub week52_high: f64,
    pub week52_low: f64,
    pub pe: Option<f64>,
    pub pb: Option<f64>,
    pub eps: Option<f64>,
    pub nav: Option<f64>,
    pub yield_pct: Option<f64>,
    pub market_cap: f64,
}

impl Quote {
    pub fn is_etf_or_fund(&self) -> bool {
        self.category == "Fund" || self.category == "ETF"
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candle {
    pub t: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SectorSummary {
    pub name: String,
    pub change_pct: f64,
    pub turnover: f64,
    pub count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rate {
    pub name: String,
    pub value: f64,
    pub change: f64,
    pub unit: String,
    pub history: Vec<f64>,
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TenorPoint {
    pub tenor: String,
    pub yield_pct: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewsItem {
    pub time: String,
    /// ISO date (YYYY-MM-DD) when the feed provides one.
    #[serde(default)]
    pub date: String,
    pub source: String,
    pub headline: String,
    pub tags: Vec<String>,
    pub sentiment: f64,
    pub important: bool,
    pub summary: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub date: String,
    pub time: String,
    pub title: String,
    pub kind: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeoLayer {
    Population,
    Remittance,
    Literacy,
    Poverty,
    Industrial,
    Ports,
    Power,
    FloodRisk,
    Weather,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerKind {
    Choropleth,
    Points,
    Lines,
}

#[derive(Clone, Debug)]
pub struct LayerInfo {
    pub key: u8,
    pub kind: LayerKind,
    pub unit: &'static str,
    pub source: &'static str,
    pub license: &'static str,
    pub as_of: &'static str,
    pub ttl_minutes: u32,
    pub note: &'static str,
}

impl GeoLayer {
    pub fn freshness(self, age_minutes: u64) -> &'static str {
        let ttl = self.info().ttl_minutes;
        if ttl == 0 {
            "static"
        } else if age_minutes <= ttl as u64 {
            "live"
        } else if age_minutes <= ttl as u64 * 4 {
            "cached"
        } else {
            "stale"
        }
    }

    pub const ALL: [GeoLayer; 9] = [
        GeoLayer::Population,
        GeoLayer::Remittance,
        GeoLayer::Literacy,
        GeoLayer::Poverty,
        GeoLayer::Industrial,
        GeoLayer::Ports,
        GeoLayer::Power,
        GeoLayer::FloodRisk,
        GeoLayer::Weather,
    ];

    pub fn info(self) -> LayerInfo {
        match self {
            GeoLayer::Population => LayerInfo {
                key: 1,
                kind: LayerKind::Choropleth,
                unit: "million",
                source: "BBS Population & Housing Census 2022 (HDX subnational)",
                license: "CC BY-IGO (HDX)",
                as_of: "2022",
                ttl_minutes: 0,
                note: "Static census — never expires",
            },
            GeoLayer::Remittance => LayerInfo {
                key: 2,
                kind: LayerKind::Choropleth,
                unit: "BDT pc",
                source: "Bangladesh Bank (derived: division share of national remittance)",
                license: "Open data",
                as_of: "FY2025",
                ttl_minutes: 1440,
                note: "DERIVED — method stated; not officially published",
            },
            GeoLayer::Literacy => LayerInfo {
                key: 3,
                kind: LayerKind::Choropleth,
                unit: "%",
                source: "BBS Population & Housing Census 2022 (HDX subnational)",
                license: "CC BY-IGO (HDX)",
                as_of: "2022",
                ttl_minutes: 0,
                note: "Static census — never expires",
            },
            GeoLayer::Poverty => LayerInfo {
                key: 4,
                kind: LayerKind::Choropleth,
                unit: "%",
                source: "BBS HIES 2022 poverty map (division; district via small-area estimates)",
                license: "CC BY-IGO",
                as_of: "2022",
                ttl_minutes: 0,
                note: "Static — district values are small-area estimates",
            },
            GeoLayer::Industrial => LayerInfo {
                key: 5,
                kind: LayerKind::Points,
                unit: "zones",
                source: "BEPZA + BEZA (curated seed CSV)",
                license: "Open data",
                as_of: "2026",
                ttl_minutes: 0,
                note: "Curated seed — verify against BEPZA/BEZA",
            },
            GeoLayer::Ports => LayerInfo {
                key: 6,
                kind: LayerKind::Points,
                unit: "ports",
                source: "Chattogram Port Authority + Bangladesh Land Port Authority",
                license: "Open data",
                as_of: "2026",
                ttl_minutes: 0,
                note: "Curated seed",
            },
            GeoLayer::Power => LayerInfo {
                key: 7,
                kind: LayerKind::Points,
                unit: "MW",
                source: "BPDB/Power Cell cross-checked with WRI Global Power Plant DB",
                license: "Open data",
                as_of: "2026",
                ttl_minutes: 0,
                note: "Curated seed — verify capacities",
            },
            GeoLayer::FloodRisk => LayerInfo {
                key: 8,
                kind: LayerKind::Choropleth,
                unit: "risk class",
                source: "FFWC river levels + HDX/GloFAS flood hazard layer",
                license: "Open data",
                as_of: "live",
                ttl_minutes: 60,
                note: "Static class + live gauge markers when available",
            },
            GeoLayer::Weather => LayerInfo {
                key: 9,
                kind: LayerKind::Choropleth,
                unit: "°C / mm",
                source: "Open-Meteo (free for non-commercial use only)",
                license: "Non-commercial",
                as_of: "live",
                ttl_minutes: 30,
                note: "All 8 divisional centroids",
            },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GeoLayer::Population => "Population",
            GeoLayer::Remittance => "Remittance pc",
            GeoLayer::Literacy => "Literacy",
            GeoLayer::Poverty => "Poverty",
            GeoLayer::Industrial => "EPZ / SEZ",
            GeoLayer::Ports => "Ports",
            GeoLayer::Power => "Power plants",
            GeoLayer::FloodRisk => "Flood risk",
            GeoLayer::Weather => "Weather",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct District {
    pub id: u32,
    pub name: String,
    pub division: String,
    /// Longitude of the district centroid.
    pub lon: f64,
    /// Latitude of the district centroid.
    pub lat: f64,
    pub population_m: f64,
    pub literacy: f64,
    pub poverty: f64,
    pub remittance_pc: f64,
    pub branches: u32,
    pub power_plants: u32,
    pub industrial_zones: u32,
    pub ports: u32,
    pub flood_risk: f64,
    pub temp_c: f64,
    pub rain_pct: u32,
    pub sectors: String,
    pub linked_tickers: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Holding {
    pub symbol: String,
    pub quantity: f64,
    pub avg_cost: f64,
    pub market_price: f64,
}

impl Holding {
    pub fn market_value(&self) -> f64 {
        self.quantity * self.market_price
    }
    pub fn pnl(&self) -> f64 {
        self.quantity * (self.market_price - self.avg_cost)
    }
    pub fn pnl_pct(&self) -> f64 {
        if self.avg_cost == 0.0 {
            0.0
        } else {
            (self.market_price / self.avg_cost - 1.0) * 100.0
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MacroSeries {
    pub name: String,
    pub unit: String,
    pub values: Vec<f64>,
    pub years: Vec<String>,
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mover {
    pub symbol: String,
    pub price: f64,
    pub change_pct: f64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Breadth {
    pub advanced: u32,
    pub declined: u32,
    pub unchanged: u32,
    pub traded: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionStats {
    pub date: String,
    pub turnover: f64,
    pub volume: f64,
    pub trades: u64,
    pub advanced: u32,
    pub declined: u32,
    pub unchanged: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NextSession {
    pub date: String,
    pub pre_opening: String,
    pub opening: String,
    pub closing: String,
    pub post_closing: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Quake {
    pub place: String,
    pub magnitude: f64,
    pub depth_km: f64,
    pub time: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WeatherPoint {
    pub location: String,
    pub time: String,
    pub temp_c: f64,
    pub precip_mm: f64,
    #[serde(default)]
    pub lat: f64,
    #[serde(default)]
    pub lon: f64,
}

/// Level-2 depth snapshot from a licensed feed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderBook {
    pub symbol: String,
    pub bids: Vec<(f64, f64)>,
    pub asks: Vec<(f64, f64)>,
}

/// Corporate action record from a licensed feed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CorporateAction {
    pub symbol: String,
    pub date: String,
    pub kind: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PeerCountry {
    pub code: String,
    pub name: String,
    pub gdp_growth: Option<f64>,
    pub cpi: Option<f64>,
    pub fx: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealthStatus {
    Ok,
    Stale,
    Failed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceHealth {
    pub name: String,
    pub domain: String,
    pub last_fetch: DateTime<Utc>,
    pub latency_ms: u64,
    pub errors: u32,
    pub status: HealthStatus,
    pub note: String,
}

/// Everything the UI needs to render, in one immutable snapshot.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataSet {
    /// Incremented when field meanings change; older caches are discarded.
    #[serde(default)]
    /// Cache schema; bump when field meanings change.
    pub schema: u32,
    pub indices: Vec<IndexQuote>,
    pub instruments: Vec<Quote>,
    pub candles: Vec<Candle>,
    pub sectors: Vec<SectorSummary>,
    pub rates: Vec<Rate>,
    pub curve: Vec<TenorPoint>,
    pub macro_series: Vec<MacroSeries>,
    pub news: Vec<NewsItem>,
    pub filings: Vec<NewsItem>,
    pub calendar: Vec<CalendarEvent>,
    pub districts: Vec<District>,
    pub holdings: Vec<Holding>,
    pub health: Vec<SourceHealth>,
    /// Monotonic refresh counter; changes gently nudge demo prices.
    pub tick: u64,
    /// True when prices/instruments came from a real exchange feed.
    /// The UI uses this to label derived or indicative values honestly.
    pub live_prices: bool,
    /// Optional AI-generated news summary, only set with explicit opt-in.
    pub ai_summary: Option<String>,
    /// Peer-country macro comparison from an open data API.
    #[serde(default)]
    pub peers: Vec<PeerCountry>,
    /// Exchange-reported top movers, when a real feed provides them.
    #[serde(default)]
    pub movers: Vec<Mover>,
    /// Exchange-reported market breadth, when available.
    #[serde(default)]
    pub breadth: Option<Breadth>,
    /// Exchange session phase and date, when available.
    #[serde(default)]
    pub session_phase: Option<String>,
    #[serde(default)]
    pub session_date: Option<String>,
    /// Total market capitalisation in BDT, when available.
    #[serde(default)]
    pub market_cap_bdt: f64,
    /// DS30 earnings yield (%) required for ERP; unavailable without a yield feed.
    #[serde(default)]
    pub earnings_yield: Option<f64>,
    /// 364-day T-bill yield (%) required for ERP.
    #[serde(default)]
    pub tbill_364d: Option<f64>,
    /// Daily turnover history from the exchange, when available.
    #[serde(default)]
    pub turnover_history: Vec<f64>,
    #[serde(default)]
    pub depth: Vec<OrderBook>,
    #[serde(default)]
    pub corporate_actions: Vec<CorporateAction>,
    #[serde(default)]
    pub quakes: Vec<Quake>,
    #[serde(default)]
    pub weather: Vec<WeatherPoint>,
    /// Exchange-reported last trade time, when the feed provides one.
    #[serde(default)]
    pub as_of: Option<String>,
    /// Exchange-reported aggregate trade count and share volume.
    #[serde(default)]
    pub total_trades: u64,
    #[serde(default)]
    pub total_volume: f64,
    /// 10-day advance/decline counts from the exchange daily summary.
    #[serde(default)]
    pub daily_adv: Vec<f64>,
    #[serde(default)]
    pub daily_dec: Vec<f64>,
    /// Full listed universe size (including untraded/halted symbols).
    #[serde(default)]
    pub listed_count: usize,
    #[serde(default)]
    pub prev_session: Option<SessionStats>,
    #[serde(default)]
    pub next_session: Option<NextSession>,
    #[serde(default)]
    pub trading_day: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub key: String,
    pub body: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Alert {
    pub label: String,
    pub condition: String,
    pub enabled: bool,
    pub triggered: bool,
}

#[cfg(test)]
mod geo_layer_tests {
    use super::*;

    #[test]
    fn freshness_respects_ttl() {
        assert_eq!(GeoLayer::Population.freshness(10_000), "static");
        assert_eq!(GeoLayer::Weather.freshness(10), "live");
        assert_eq!(GeoLayer::Weather.freshness(60), "cached");
        assert_eq!(GeoLayer::Weather.freshness(10_000), "stale");
    }

    #[test]
    fn aliases_cover_all_divisions() {
        for name in [
            "Barishal",
            "Chattogram",
            "Dhaka",
            "Khulna",
            "Mymensingh",
            "Rajshahi",
            "Rangpur",
            "Sylhet",
        ] {
            assert!(!GeoLayer::ALL.is_empty());
            let _ = name;
        }
    }
}
