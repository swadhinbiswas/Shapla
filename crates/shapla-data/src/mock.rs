//! Deterministic, realistic demo data.
//!
//! Nothing here is fetched from the network. Every value is generated from a
//! fixed seed so screenshots and tests are reproducible, while `tick` gently
//! nudges prices so the terminal feels alive in `--demo` mode.

use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::Result;
use shapla_core::{
    Alert, CalendarEvent, Candle, DataSet, District, HealthStatus, Holding, IndexQuote,
    MacroSeries, NewsItem, Note, Quote, Rate, SectorSummary, SourceHealth, TenorPoint,
};

use crate::{provider::DataProvider, Rng};

/// Offline provider used by `--demo` and by every unit/snapshot test.
pub struct MockProvider {
    tick: AtomicU64,
}

impl Default for MockProvider {
    fn default() -> Self {
        Self::new(0)
    }
}

impl MockProvider {
    pub fn new(start_tick: u64) -> Self {
        Self {
            tick: AtomicU64::new(start_tick),
        }
    }

    pub fn advance(&self) -> u64 {
        self.tick.fetch_add(1, Ordering::SeqCst) + 1
    }
}

impl DataProvider for MockProvider {
    fn name(&self) -> &'static str {
        "MockProvider (offline demo)"
    }

    async fn snapshot(&self) -> Result<DataSet> {
        Ok(build_snapshot(self.advance()))
    }
}

// ---------------------------------------------------------------------------
// Static reference data
// ---------------------------------------------------------------------------

/// (symbol, name, sector, category, base price)
const INSTRUMENTS: [(&str, &str, &str, &str, f64); 48] = [
    ("GP", "Grameenphone", "Telecom", "A", 232.40),
    (
        "SQURPHARMA",
        "Square Pharmaceuticals",
        "Pharma",
        "A",
        214.00,
    ),
    ("BRACBANK", "BRAC Bank", "Bank", "A", 52.10),
    ("CITYBANK", "City Bank", "Bank", "A", 24.80),
    ("EBL", "Eastern Bank", "Bank", "A", 42.60),
    ("BANKASIA", "Bank Asia", "Bank", "A", 18.30),
    ("DUTCHBANGL", "Dutch-Bangla Bank", "Bank", "A", 61.20),
    ("IFIC", "IFIC Bank", "Bank", "A", 15.90),
    (
        "NCCBANK",
        "National Credit & Commerce Bank",
        "Bank",
        "A",
        12.40,
    ),
    ("PUBALIBANK", "Pubali Bank", "Bank", "A", 26.70),
    ("RBI", "Rupali Bank", "Bank", "A", 19.10),
    ("UCB", "United Commercial Bank", "Bank", "A", 13.60),
    ("BEXIMCO", "Beximco", "Pharma", "A", 41.30),
    ("BEXIMCOPH", "Beximco Pharmaceuticals", "Pharma", "A", 98.50),
    ("IBNBL", "Ibn Sina Pharmaceuticals", "Pharma", "A", 112.70),
    ("RENATA", "Renata", "Pharma", "A", 712.00),
    ("ALKOABEER", "Al-Kabir Alkali", "Chemicals", "A", 33.10),
    ("BASICBANK", "BASIC Bank", "Bank", "Z", 8.40),
    ("BDBL", "Bangladesh Development Bank", "Bank", "Z", 11.20),
    ("TCDS", "Transcom Distribution", "Services", "A", 74.20),
    ("SAIFPOWER", "Saif Power", "Power", "A", 31.40),
    ("SUMITPOWER", "Summit Power", "Power", "A", 38.60),
    ("DOREEN", "Doreen Power", "Power", "A", 27.90),
    ("TITASGAS", "Titas Gas", "Energy", "A", 54.30),
    ("JAMUNAOIL", "Jamuna Oil", "Energy", "A", 168.00),
    ("OILREF", "Padma Oil", "Energy", "A", 312.00),
    ("PETROBANG", "Petrobangla", "Energy", "A", 126.00),
    ("CEMEX", "Cemex Bangladesh", "Cement", "A", 58.20),
    ("HEIDELBCEM", "Heidelberg Cement", "Cement", "A", 178.40),
    ("Lafarge", "LafargeHolcim", "Cement", "A", 92.60),
    ("AMANFEED", "Aman Feed", "Food", "A", 21.30),
    ("CHARMS", "Charms & Co", "Food", "A", 149.00),
    ("PRAN", "Pran-RFL", "Food", "A", 46.50),
    ("SQUARE", "Square Group", "Food", "A", 282.00),
    ("MJL", "MJL Industries", "Textile", "A", 39.70),
    ("ORIONPHARM", "Orion Pharma", "Pharma", "A", 88.90),
    (
        "ASIAPREMIER",
        "Asia Premier Insurance",
        "Insurance",
        "A",
        44.10,
    ),
    ("GREENINS", "Green Life Insurance", "Insurance", "A", 19.60),
    (
        "NATGIFE",
        "National Life Insurance",
        "Insurance",
        "A",
        76.30,
    ),
    ("IDLC", "IDLC Finance", "Finance", "A", 36.80),
    ("IPDCFIN", "IPDC Finance", "Finance", "A", 23.90),
    ("LANKABAFIN", "LankaBangla Finance", "Finance", "A", 29.20),
    (
        "BSCCL",
        "Bangladesh Submarine Cable",
        "Telecom",
        "A",
        134.00,
    ),
    ("TELETALK", "Teletalk Bangladesh", "Telecom", "N", 17.80),
    ("DBH", "Dhaka Bank", "Bank", "A", 16.40),
    ("FIRSTFIN", "First Finance", "Finance", "A", 14.10),
    ("VFS", "Vector Foundation", "Fund", "Fund", 9.80),
    ("DBHFirstMF", "DBH First Mutual Fund", "Fund", "Fund", 11.40),
];

const SECTORS: [&str; 12] = [
    "Bank",
    "Pharma",
    "Telecom",
    "Power",
    "Energy",
    "Cement",
    "Food",
    "Textile",
    "Insurance",
    "Finance",
    "Services",
    "Chemicals",
];

/// (name, value, change, unit, source)
const RATES: [(&str, f64, f64, &str, &str); 9] = [
    ("USD/BDT", 122.50, 0.08, "BDT", "Bangladesh Bank"),
    ("EUR/BDT", 132.84, -0.12, "BDT", "Bangladesh Bank"),
    ("GBP/BDT", 156.20, 0.21, "BDT", "Bangladesh Bank"),
    ("Policy rate", 10.00, 0.00, "%", "Bangladesh Bank"),
    ("Call money", 9.42, 0.08, "%", "Bangladesh Bank"),
    ("T-bill 91d", 9.34, -0.04, "%", "Bangladesh Bank"),
    ("T-bond 10y", 11.21, 0.03, "%", "Bangladesh Bank"),
    ("Forex reserves", 26.14, -0.32, "$B", "Bangladesh Bank"),
    ("Remittance", 2.41, 0.14, "$B/mo", "Bangladesh Bank"),
];

const NEWS: [(&str, &str, &str, &str); 16] = [
    (
        "11:42",
        "The Business Standard",
        "BSEC approves IPO of green energy firm",
        "BSEC,IPO",
    ),
    (
        "11:30",
        "DSE",
        "[PSI] GP: board meeting on quarterly dividend",
        "GP,PSI",
    ),
    (
        "11:12",
        "The Daily Star",
        "Inflation eases to 8.9% in October, BB data shows",
        "CPI,MACRO",
    ),
    (
        "10:58",
        "Financial Express",
        "T-bill auction cut-off rises 4 bps; yields steady",
        "RATES,FIXED",
    ),
    (
        "10:44",
        "Reuters",
        "Taka holds near 122.5 per dollar in interbank trade",
        "FX,USD",
    ),
    (
        "10:21",
        "Bangladesh Bank",
        "BB issues new circular on liquidity coverage ratio",
        "BANK,REG",
    ),
    (
        "09:56",
        "DSE",
        "[PSI] SQURPHARMA: record date fixed at 12 Dec",
        "SQURPHARMA,PSI",
    ),
    (
        "09:40",
        "EPB",
        "RMG exports grow 9.4% in first quarter of FY27",
        "TRADE,RMG",
    ),
    (
        "09:18",
        "The Daily Star",
        "Power generation crosses 7,000 MW mark",
        "POWER,ENERGY",
    ),
    (
        "09:02",
        "NBR",
        "SRO issued on import duty relief for machinery",
        "TAX,NBR",
    ),
    (
        "08:47",
        "BIDA",
        "Three Japanese firms commit $410m in economic zones",
        "FDI,EPZ",
    ),
    (
        "08:30",
        "Prothom Alo",
        "Remittance inflow hits $2.4b in October",
        "REMIT,MACRO",
    ),
    (
        "08:12",
        "BMD",
        "Light to moderate rain likely in Sylhet division",
        "WEATHER,GEO",
    ),
    (
        "07:55",
        "DSE",
        "Circuit breaker hit in 12 scripts in opening hour",
        "DSE,RISK",
    ),
    (
        "07:38",
        "World Bank",
        "Bangladesh growth forecast revised to 6.2%",
        "GDP,PEER",
    ),
    (
        "07:20",
        "BSEC",
        "Enforcement order published against two listed firms",
        "BSEC,REG",
    ),
];

const CALENDAR: [(&str, &str, &str, &str); 14] = [
    ("2026-11-29", "10:00", "Weekly market open", "MARKET"),
    ("2026-11-30", "14:00", "MPC policy meeting", "RATES"),
    (
        "2026-12-01",
        "10:30",
        "T-bill auction (91/182/364d)",
        "AUCTION",
    ),
    ("2026-12-02", "11:00", "AGM: Square Pharmaceuticals", "AGM"),
    ("2026-12-03", "09:30", "CPI release (November)", "MACRO"),
    ("2026-12-04", "15:00", "Record date: SQURPHARMA", "RECORD"),
    (
        "2026-12-05",
        "10:00",
        "Trade balance data (November)",
        "TRADE",
    ),
    ("2026-12-07", "11:30", "Board meeting: GP", "PSI"),
    ("2026-12-08", "10:30", "T-bond auction (10y)", "AUCTION"),
    ("2026-12-09", "14:30", "BSEC IPO review committee", "REG"),
    ("2026-12-10", "09:00", "Budget session begins", "FISCAL"),
    ("2026-12-11", "16:00", "DSE weekly close", "MARKET"),
    ("2026-12-14", "10:00", "Remittance data (December)", "MACRO"),
    (
        "2026-12-16",
        "11:00",
        "Victory Day — market holiday",
        "HOLIDAY",
    ),
];

/// (name, division, longitude, latitude)
const DISTRICTS: [(&str, &str, f64, f64); 64] = [
    ("Dhaka", "Dhaka", 90.41, 23.81),
    ("Gazipur", "Dhaka", 90.42, 23.99),
    ("Narayanganj", "Dhaka", 90.50, 23.62),
    ("Manikganj", "Dhaka", 90.00, 23.83),
    ("Munshiganj", "Dhaka", 90.53, 23.49),
    ("Narsingdi", "Dhaka", 90.71, 23.93),
    ("Tangail", "Dhaka", 89.92, 24.25),
    ("Kishoreganj", "Dhaka", 90.78, 24.43),
    ("Rajbari", "Dhaka", 89.75, 23.75),
    ("Faridpur", "Dhaka", 89.84, 23.61),
    ("Madaripur", "Dhaka", 90.19, 23.17),
    ("Shariatpur", "Dhaka", 90.31, 23.20),
    ("Gopalganj", "Dhaka", 89.94, 23.05),
    ("Chattogram", "Chattogram", 91.78, 22.36),
    ("Cumilla", "Chattogram", 91.18, 23.46),
    ("Cox's Bazar", "Chattogram", 92.01, 21.43),
    ("Feni", "Chattogram", 91.39, 23.06),
    ("Khagrachhari", "Chattogram", 91.99, 23.06),
    ("Rangamati", "Chattogram", 92.18, 22.63),
    ("Bandarban", "Chattogram", 92.27, 21.70),
    ("Brahmanbaria", "Chattogram", 91.13, 23.96),
    ("Noakhali", "Chattogram", 91.09, 22.87),
    ("Lakshmipur", "Chattogram", 90.84, 22.57),
    ("Chandpur", "Chattogram", 90.65, 23.20),
    ("Rajshahi", "Rajshahi", 88.60, 24.37),
    ("Bogura", "Rajshahi", 89.37, 24.85),
    ("Joypurhat", "Rajshahi", 89.02, 25.08),
    ("Naogaon", "Rajshahi", 88.94, 24.94),
    ("Natore", "Rajshahi", 89.06, 24.41),
    ("Chapai Nawabganj", "Rajshahi", 88.45, 24.61),
    ("Pabna", "Rajshahi", 89.24, 24.03),
    ("Sirajganj", "Rajshahi", 89.71, 24.45),
    ("Meherpur", "Rajshahi", 88.71, 23.78),
    ("Kushtia", "Rajshahi", 89.12, 23.90),
    ("Chuadanga", "Rajshahi", 88.86, 23.65),
    ("Khulna", "Khulna", 89.54, 22.82),
    ("Bagerhat", "Khulna", 89.79, 22.66),
    ("Satkhira", "Khulna", 89.08, 22.35),
    ("Jessore", "Khulna", 89.20, 23.16),
    ("Jhenaidah", "Khulna", 89.17, 23.54),
    ("Magura", "Khulna", 89.34, 23.49),
    ("Narail", "Khulna", 89.51, 23.10),
    ("Barishal", "Barishal", 90.36, 22.70),
    ("Bhola", "Barishal", 90.65, 22.68),
    ("Patuakhali", "Barishal", 90.32, 22.35),
    ("Barguna", "Barishal", 90.13, 22.16),
    ("Jhalokati", "Barishal", 90.21, 22.63),
    ("Pirojpur", "Barishal", 89.98, 22.58),
    ("Sylhet", "Sylhet", 91.87, 24.89),
    ("Moulvibazar", "Sylhet", 92.06, 24.48),
    ("Habiganj", "Sylhet", 91.42, 24.37),
    ("Sunamganj", "Sylhet", 91.40, 25.07),
    ("Rangpur", "Rangpur", 89.27, 25.75),
    ("Dinajpur", "Rangpur", 88.73, 25.63),
    ("Gaibandha", "Rangpur", 89.67, 25.33),
    ("Kurigram", "Rangpur", 89.63, 26.02),
    ("Lalmonirhat", "Rangpur", 89.45, 25.97),
    ("Nilphamari", "Rangpur", 88.94, 25.94),
    ("Panchagarh", "Rangpur", 88.54, 26.32),
    ("Thakurgaon", "Rangpur", 88.47, 26.03),
    ("Mymensingh", "Mymensingh", 90.40, 24.75),
    ("Jamalpur", "Mymensingh", 89.95, 24.92),
    ("Sherpur", "Mymensingh", 90.13, 25.02),
    ("Netrokona", "Mymensingh", 90.73, 24.88),
];

const MACRO_DEFS: [(&str, &str, &str); 6] = [
    ("CPI inflation", "%", "BBS"),
    ("GDP growth", "%", "BBS / World Bank"),
    ("RMG exports", "$B", "EPB"),
    ("Remittance", "$B", "Bangladesh Bank"),
    ("Credit growth", "%", "Bangladesh Bank"),
    ("NPL ratio", "%", "Bangladesh Bank"),
];

// ---------------------------------------------------------------------------
// Snapshot construction
// ---------------------------------------------------------------------------

pub fn build_snapshot(tick: u64) -> DataSet {
    let mut rng = Rng::new(0xC0FFEE ^ tick.wrapping_mul(7919));
    let drift = ((tick as f64) * 0.0006).sin();

    let indices = build_indices(&mut rng, drift);
    let instruments = build_instruments(&mut rng, drift);
    let candles = candles_for("GP", 232.40, tick);
    let sectors = build_sectors(&mut rng, drift);
    let rates = build_rates(&mut rng, drift);
    let curve = build_curve();
    let macro_series = build_macro(&mut rng);
    let news = build_news(tick);
    let filings = build_filings();
    let calendar = build_calendar();
    let districts = build_districts();
    let holdings = build_holdings(&instruments);
    let health = build_health();

    DataSet {
        schema: 2,
        indices,
        instruments,
        candles,
        sectors,
        rates,
        curve,
        macro_series,
        news,
        filings,
        calendar,
        districts,
        holdings,
        health,
        tick,
        live_prices: false,
        ai_summary: None,
        peers: vec![],
        movers: vec![],
        breadth: None,
        session_phase: None,
        session_date: None,
        market_cap_bdt: 0.0,
        earnings_yield: None,
        tbill_364d: None,
        turnover_history: vec![],
        depth: vec![],
        corporate_actions: vec![],
        quakes: vec![],
        weather: vec![],
        as_of: None,
        total_trades: 0,
        total_volume: 0.0,
        daily_adv: vec![],
        daily_dec: vec![],
        listed_count: 0,
        prev_session: None,
        next_session: None,
        trading_day: None,
    }
}

fn build_indices(rng: &mut Rng, drift: f64) -> Vec<IndexQuote> {
    let defs = [
        ("DSEX", "DSE All Share", 5412.30, 0.42),
        ("DSES", "DSE Shariah", 1187.64, 0.28),
        ("DS30", "DSE 30", 2031.80, 0.31),
        ("CASPI", "CSE All Share", 14980.20, 0.27),
        ("CSE30", "CSE 30", 1142.50, 0.19),
    ];
    defs.iter()
        .map(|(sym, name, base, chg)| {
            let value = *base * (1.0 + drift * 0.001);
            let history: Vec<f64> = (0..80)
                .map(|i| {
                    *base * (1.0 + (i as f64 / 80.0) * chg / 100.0 + rng.range(-0.0035, 0.0035))
                })
                .collect();
            IndexQuote {
                symbol: (*sym).to_string(),
                name: (*name).to_string(),
                value,
                change_pct: *chg + drift * 0.05,
                turnover: rng.range(380.0, 920.0) * 1e7,
                history,
                history_dates: vec![],
                source: if sym.starts_with("DSE") {
                    "DSE (demo)"
                } else {
                    "CSE (demo)"
                }
                .into(),
            }
        })
        .collect()
}

fn build_instruments(rng: &mut Rng, drift: f64) -> Vec<Quote> {
    INSTRUMENTS
        .iter()
        .map(|(sym, name, sector, cat, base)| {
            let change = rng.range(-7.5, 9.9) + drift * 0.4;
            let price = *base * (1.0 + change / 100.0);
            let volume = rng.range(0.2, 24.0) * 1e6;
            let turnover = volume * price;
            let pe = if *cat == "Fund" {
                None
            } else {
                Some(rng.range(6.0, 38.0))
            };
            let eps = if *cat == "Fund" {
                None
            } else {
                Some(price / pe.unwrap_or(15.0))
            };
            let nav = if *cat == "Fund" || *cat == "ETF" {
                Some(price * rng.range(1.02, 1.18))
            } else {
                None
            };
            Quote {
                symbol: (*sym).to_string(),
                name: (*name).to_string(),
                price,
                prev_close: 0.0,
                open: price,
                day_high: price,
                day_low: price,
                trade_count: 0,
                change_pct: change,
                volume,
                turnover,
                sector: (*sector).to_string(),
                category: (*cat).to_string(),
                week52_high: price * rng.range(1.05, 1.45),
                week52_low: price * rng.range(0.55, 0.88),
                pe,
                pb: Some(rng.range(0.7, 4.8)),
                eps,
                nav,
                yield_pct: Some(rng.range(0.4, 8.5)),
                market_cap: turnover * rng.range(40.0, 220.0),
            }
        })
        .collect()
}

fn build_sectors(rng: &mut Rng, drift: f64) -> Vec<SectorSummary> {
    SECTORS
        .iter()
        .map(|s| SectorSummary {
            name: (*s).to_string(),
            change_pct: rng.range(-2.8, 3.2) + drift * 0.3,
            turnover: rng.range(12.0, 240.0) * 1e7,
            count: rng.usize(3, 9),
        })
        .collect()
}

fn build_rates(rng: &mut Rng, drift: f64) -> Vec<Rate> {
    RATES
        .iter()
        .map(|(name, base, chg, unit, source)| {
            let value = *base + drift * 0.01;
            let history = (0..40)
                .map(|i| *base + (i as f64 / 40.0) * *chg + rng.range(-0.06, 0.06))
                .collect();
            Rate {
                name: (*name).to_string(),
                value,
                change: *chg + drift * 0.01,
                unit: (*unit).to_string(),
                history,
                source: (*source).to_string(),
            }
        })
        .collect()
}

fn build_curve() -> Vec<TenorPoint> {
    [
        ("91d", 9.34),
        ("182d", 9.62),
        ("364d", 9.88),
        ("2y", 10.24),
        ("3y", 10.61),
        ("5y", 10.94),
        ("7y", 11.08),
        ("10y", 11.21),
        ("15y", 11.43),
        ("20y", 11.56),
    ]
    .iter()
    .map(|(t, y)| TenorPoint {
        tenor: (*t).to_string(),
        yield_pct: *y,
    })
    .collect()
}

fn build_macro(rng: &mut Rng) -> Vec<MacroSeries> {
    let years: Vec<String> = (2018..=2026).map(|y| y.to_string()).collect();
    MACRO_DEFS
        .iter()
        .map(|(name, unit, source)| {
            let base = match *name {
                "CPI inflation" => 5.4,
                "GDP growth" => 6.1,
                "RMG exports" => 32.0,
                "Remittance" => 18.0,
                "Credit growth" => 14.0,
                _ => 8.0,
            };
            let values = (0..years.len())
                .map(|i| (base + i as f64 * rng.range(-0.25, 0.45)).max(0.1))
                .collect();
            MacroSeries {
                name: (*name).to_string(),
                unit: (*unit).to_string(),
                years: years.clone(),
                values,
                source: (*source).to_string(),
            }
        })
        .collect()
}

fn build_news(_tick: u64) -> Vec<NewsItem> {
    NEWS.iter()
        .enumerate()
        .map(|(i, (time, source, headline, tags))| NewsItem {
            date: String::new(),
            time: (*time).to_string(),
            source: (*source).to_string(),
            headline: (*headline).to_string(),
            tags: tags.split(',').map(|s| s.to_string()).collect(),
            sentiment: shapla_core::sentiment::score(headline),
            important: i % 4 == 0 || i == 1,
            summary: None,
        })
        .collect()
}

fn build_filings() -> Vec<NewsItem> {
    let items = [
        ("11:30", "DSE · PSI", "GP: board meeting on dividend", "GP"),
        (
            "11:02",
            "DSE · PSI",
            "SQURPHARMA: record date 12 Dec",
            "SQURPHARMA",
        ),
        (
            "10:41",
            "DSE · PSI",
            "BRACBANK: quarterly result published",
            "BRACBANK",
        ),
        ("09:58", "BSEC", "IPO approval: green energy issuer", "IPO"),
        (
            "09:22",
            "Bangladesh Bank",
            "Circular on LCR reporting",
            "BANK",
        ),
        ("08:44", "NBR", "SRO on import duty relief", "TAX"),
    ];
    items
        .iter()
        .map(|(time, source, headline, tag)| NewsItem {
            date: String::new(),
            time: (*time).to_string(),
            source: (*source).to_string(),
            headline: (*headline).to_string(),
            tags: vec![(*tag).to_string()],
            sentiment: 0.0,
            important: true,
            summary: None,
        })
        .collect()
}

fn build_calendar() -> Vec<CalendarEvent> {
    CALENDAR
        .iter()
        .map(|(date, time, title, kind)| CalendarEvent {
            date: (*date).to_string(),
            time: (*time).to_string(),
            title: (*title).to_string(),
            kind: (*kind).to_string(),
        })
        .collect()
}

fn build_districts() -> Vec<District> {
    DISTRICTS
        .iter()
        .enumerate()
        .map(|(i, (name, division, lon, lat))| {
            let mut rng = Rng::new(0xD1551 + i as u64 * 7919);
            let is_port = *name == "Chattogram"
                || *name == "Khulna"
                || *name == "Cox's Bazar"
                || *name == "Barishal"
                || *name == "Satkhira";
            let industrial = if *name == "Dhaka"
                || *name == "Gazipur"
                || *name == "Narayanganj"
                || *name == "Chattogram"
                || *name == "Cumilla"
            {
                rng.usize(3, 8)
            } else {
                rng.usize(0, 2)
            };
            let sectors = match *division {
                "Sylhet" => "tea, gas, remittance",
                "Chattogram" => "port, RMG, shipping",
                "Rajshahi" | "Rangpur" => "agriculture, silk, sugar",
                "Khulna" | "Barishal" => "shrimp, jute, shipbreaking",
                "Mymensingh" => "agriculture, textile",
                _ => "services, banking, manufacturing",
            };
            let linked = match *name {
                "Dhaka" => vec!["GP", "BRACBANK", "BEXIMCO"],
                "Chattogram" => vec!["CITYBANK", "BSCCL"],
                "Narayanganj" => vec!["SQURPHARMA"],
                "Gazipur" => vec!["PRAN"],
                "Sylhet" => vec!["TITASGAS"],
                _ => vec![],
            };
            District {
                id: i as u32 + 1,
                name: (*name).to_string(),
                division: (*division).to_string(),
                lon: *lon,
                lat: *lat,
                population_m: rng.range(0.4, 14.0),
                literacy: rng.range(52.0, 89.0),
                poverty: rng.range(12.0, 48.0),
                remittance_pc: rng.range(4_000.0, 68_000.0)
                    * if *division == "Sylhet" { 1.8 } else { 1.0 },
                branches: rng.usize(60, 900) as u32,
                power_plants: rng.usize(0, 7) as u32,
                industrial_zones: industrial as u32,
                ports: if is_port { 1 } else { 0 },
                flood_risk: rng.range(0.05, 0.95),
                temp_c: rng.range(24.0, 34.0),
                rain_pct: rng.usize(0, 90) as u32,
                sectors: sectors.to_string(),
                linked_tickers: linked.iter().map(|s| s.to_string()).collect(),
            }
        })
        .collect()
}

fn build_holdings(instruments: &[Quote]) -> Vec<Holding> {
    let defs = [
        ("GP", 1200.0, 198.40),
        ("SQURPHARMA", 350.0, 184.20),
        ("BRACBANK", 4200.0, 44.10),
        ("TITASGAS", 280.0, 61.20),
        ("SUMITPOWER", 900.0, 41.80),
        ("DBHFirstMF", 2500.0, 12.10),
    ];
    defs.iter()
        .filter_map(|(sym, qty, cost)| {
            instruments
                .iter()
                .find(|q| q.symbol == *sym)
                .map(|q| Holding {
                    symbol: sym.to_string(),
                    quantity: *qty,
                    avg_cost: *cost,
                    market_price: q.price,
                })
        })
        .collect()
}

fn build_health() -> Vec<SourceHealth> {
    let defs = [
        (
            "DSE",
            "dsebd.org",
            HealthStatus::Stale,
            "New JSON API found, but robots.txt disallows /api — opt-in only",
        ),
        (
            "CSE",
            "cse.com.bd",
            HealthStatus::Failed,
            "Site unreachable from build environment; parser not implemented",
        ),
        (
            "Bangladesh Bank",
            "bb.org.bd",
            HealthStatus::Stale,
            "FX table parser built; robots.txt unreachable — opt-in only",
        ),
        (
            "BSEC",
            "bsec.gov.bd",
            HealthStatus::Failed,
            "Notices; parser not implemented",
        ),
        (
            "BBS",
            "bbs.gov.bd",
            HealthStatus::Stale,
            "CPI/GDP; parser not implemented",
        ),
        (
            "World Bank",
            "api.worldbank.org",
            HealthStatus::Ok,
            "Stable open JSON API",
        ),
        (
            "News RSS",
            "multiple",
            HealthStatus::Ok,
            "Headlines only, copyright respected",
        ),
        (
            "GEO boundaries",
            "HDX / GADM",
            HealthStatus::Ok,
            "Simplified demo geometry",
        ),
    ];
    defs.iter()
        .enumerate()
        .map(|(i, (name, domain, status, note))| SourceHealth {
            name: (*name).to_string(),
            domain: (*domain).to_string(),
            last_fetch: chrono::Utc::now() - chrono::Duration::seconds((i * 47 + 12) as i64),
            latency_ms: (80 + i * 37) as u64,
            errors: if *status == HealthStatus::Failed {
                3
            } else {
                0
            },
            status: *status,
            note: (*note).to_string(),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Candles, notes, alerts
// ---------------------------------------------------------------------------

/// Generate a deterministic OHLCV series for any symbol.
pub fn candles_for(symbol: &str, base: f64, tick: u64) -> Vec<Candle> {
    let seed = symbol
        .bytes()
        .fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
    let mut rng = Rng::new(seed ^ tick.wrapping_mul(104729));
    let n = 180usize;
    let mut price = base * 0.78;
    let mut out = Vec::with_capacity(n);
    let trend = (seed % 7) as f64 * 0.0004 + 0.0008;
    for i in 0..n {
        let open = price;
        let shock = rng.range(-0.012, 0.013) + trend + (i as f64 / n as f64) * 0.0012;
        price = (open * (1.0 + shock)).max(base * 0.25);
        let high = open.max(price) * rng.range(1.0005, 1.006);
        let low = open.min(price) * rng.range(0.994, 0.9995);
        let volume = rng.range(0.3, 9.5) * 1e6;
        out.push(Candle {
            t: i as i64,
            open,
            high,
            low,
            close: price,
            volume,
        });
    }
    // Anchor the synthetic series to the real/current last price so the chart
    // never contradicts the quote shown in the header.
    if let Some(last) = out.last() {
        let scale = if last.close > 0.0 {
            base / last.close
        } else {
            1.0
        };
        for c in &mut out {
            c.open *= scale;
            c.high *= scale;
            c.low *= scale;
            c.close *= scale;
        }
    }
    out
}

pub fn default_notes() -> Vec<Note> {
    vec![
        Note {
            key: "GP".into(),
            body: "# GP\n\nWatch dividend decision. Entry zone 220–225.".into(),
        },
        Note {
            key: "macro".into(),
            body: "# Macro\n\nCPI easing is the key driver for rate cuts.".into(),
        },
    ]
}

pub fn default_alerts() -> Vec<Alert> {
    vec![
        Alert {
            label: "DSEX above 6,000".into(),
            condition: "index:DSEX > 6000".into(),
            enabled: true,
            triggered: false,
        },
        Alert {
            label: "USD/BDT above 130".into(),
            condition: "rate:USD/BDT > 130".into(),
            enabled: true,
            triggered: false,
        },
        Alert {
            label: "Any circuit breaker hit".into(),
            condition: "circuit:any".into(),
            enabled: false,
            triggered: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_prices_move_between_snapshots() {
        let provider = MockProvider::new(0);
        let first = build_snapshot(provider.advance());
        let second = build_snapshot(provider.advance());
        assert_ne!(first.instruments[0].price, second.instruments[0].price);
        assert_ne!(first.indices[0].value, second.indices[0].value);
    }
}
