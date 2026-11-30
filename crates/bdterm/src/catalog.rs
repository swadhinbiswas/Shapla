//! Master catalog of sources. `verified = true` means it was checked live during research;
//! `false` means the URL/format/terms come from memory: open the URL and read the terms before relying on it.

pub struct SourceMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub domain: &'static str,
    pub url: &'static str,
    pub method: &'static str,
    pub license: &'static str,
    pub verified: bool,
    pub stale_after_sec: i64,
}

const H: i64 = 3600;
const D: i64 = 86_400;

macro_rules! s {
    ($id:expr, $name:expr, $dom:expr, $url:expr, $m:expr, $lic:expr, $v:expr, $st:expr) => {
        SourceMeta { id: $id, name: $name, domain: $dom, url: $url, method: $m, license: $lic, verified: $v, stale_after_sec: $st }
    };
}

pub const CATALOG: &[SourceMeta] = &[
    // ── FX & rates ──
    s!("bb_fx", "Bangladesh Bank: taka exchange rate", "fx", "https://www.bb.org.bd/en/index.php/econdata/exchangerate", "html", "Public; attribute Bangladesh Bank", true, 2 * D),
    s!("bb_econdata", "Bangladesh Bank: economic data index (remittance, BoP, MFS, interest rates)", "fx", "https://www.bb.org.bd/en/index.php/econdata/index", "xlsx", "Public; attribute Bangladesh Bank", true, 7 * D),
    s!("bb_reserves", "Bangladesh Bank: reserves, call money, auctions, policy rate", "fx", "https://www.bb.org.bd/", "html", "Check terms", false, 3 * D),
    // ── Banking ──
    s!("bb_banks", "Bangladesh Bank: scheduled bank statistics (NPL, capital, branches)", "banking", "https://www.bb.org.bd/en/index.php/econdata/index", "xlsx", "Public; attribute Bangladesh Bank", true, 95 * D),
    // ── Power & energy ──
    s!("bpdb_daily", "BPDB daily generation archive (PDF)", "power", "https://misc.bpdb.gov.bd/daily-generation-archive", "pdf", "Public; check terms", true, 2 * D),
    s!("pgcb_hourly", "PGCB hourly generation/demand/load-shedding", "power", "https://www.pgcb.gov.bd/", "html", "Dataset published separately; check terms", false, 6 * H),
    s!("petrobangla", "Petrobangla gas supply / LNG", "energy", "https://www.petrobangla.org.bd/", "pdf", "Check terms", false, 2 * D),
    // ── Flood / weather / hazards ──
    s!("ffwc", "FFWC flood bulletins (PDF, season Apr–Oct)", "flood", "http://www.ffwc.gov.bd/", "pdf", "Public; check terms", true, 2 * D),
    s!("bmd", "Bangladesh Meteorological Department", "weather", "https://www.bmd.gov.bd/", "html", "Check terms", false, 6 * H),
    s!("open_meteo", "Open-Meteo forecast API", "weather", "https://api.open-meteo.com/v1/forecast", "json", "CC-BY 4.0, free for NON-COMMERCIAL use only", false, 6 * H),
    s!("openaq", "OpenAQ air quality (API key required)", "air", "https://api.openaq.org/v3/", "json", "Per-dataset licences", false, 6 * H),
    s!("usgs_quakes", "USGS earthquakes near Bangladesh", "hazard", "https://earthquake.usgs.gov/fdsnws/event/1/query", "json", "Public domain (US Gov)", false, 6 * H),
    // ── Food prices ──
    s!("dam_prices", "DAM daily market price report (PDF)", "food", "https://dam.gov.bd/market_daily_price_report", "pdf", "Public; check terms", true, 2 * D),
    s!("tcb_prices", "TCB daily prices", "food", "https://www.tcb.gov.bd/", "html", "Check terms", false, 2 * D),
    // ── Macro ──
    s!("bbs", "Bangladesh Bureau of Statistics (CPI, GDP, labour)", "macro", "https://bbs.gov.bd/", "pdf", "Check terms", false, 40 * D),
    s!("worldbank", "World Bank Indicators API", "macro", "https://api.worldbank.org/v2/country/BGD/indicator/", "json", "CC-BY 4.0", false, 30 * D),
    s!("imf_datamapper", "IMF DataMapper API", "macro", "https://www.imf.org/external/datamapper/api/v1/", "json", "Check IMF terms; attribute", false, 30 * D),
    s!("fred", "FRED (Brent, US rates, USD index); free API key", "global", "https://api.stlouisfed.org/fred/series/observations", "json", "Per-series terms; attribute FRED", false, 2 * D),
    s!("eia", "US EIA open data (API key)", "global", "https://api.eia.gov/v2/", "json", "Public domain (US Gov)", false, 2 * D),
    // ── Trade, ports, fiscal, regulation ──
    s!("epb", "Export Promotion Bureau", "trade", "https://epb.gov.bd/", "pdf", "Check terms", false, 40 * D),
    s!("nbr", "National Board of Revenue (customs, SROs)", "trade", "https://nbr.gov.bd/", "pdf", "Check terms", false, 40 * D),
    s!("cpa", "Chattogram Port Authority throughput", "ports", "https://cpa.gov.bd/", "html", "Check terms", false, 7 * D),
    s!("findiv", "Finance Division budget/debt", "fiscal", "https://mof.gov.bd/", "pdf", "Check terms", false, 90 * D),
    s!("bsec", "BSEC notices / IPO approvals", "regulation", "https://sec.gov.bd/", "html", "Check terms (new site)", false, 3 * D),
    s!("egp", "e-GP tender awards", "procurement", "https://www.eprocure.gov.bd/", "html", "Check terms", false, 3 * D),
    s!("rjsc", "RJSC company registrations", "companies", "https://www.roc.gov.bd/", "html", "Check terms", false, 7 * D),
    // ── Stocks ──
    s!("dse", "DSE prices (AUTOMATED ACCESS DISALLOWED: licence or user import)", "stocks", "https://www.dsebd.org/", "import", "Licence required", false, D),
    s!("cse", "CSE prices (check terms)", "stocks", "https://www.cse.com.bd/", "import", "Licence required", false, D),
    s!("user_import", "User-supplied CSV imports", "stocks", "file://local", "import", "User's own data", true, 7 * D),
    // ── News ──
    s!("news_rss", "Outlet RSS feeds (title/link/snippet only), configured in feeds.txt", "news", "feeds.txt", "rss", "Headline + link only", false, 2 * H),
    // ── Geo ──
    s!("hdx_cod_ab", "HDX/BBS COD-AB boundaries: 8 divisions, 64 districts, 507 level-3", "geo", "https://data.humdata.org/dataset/cod-ab-bgd", "json", "Public; flagged needs-improvements (Oct 2024), keep geo_fixes layer", true, 365 * D),
    s!("osm", "OpenStreetMap extract (roads, ports)", "geo", "https://download.geofabrik.de/asia/bangladesh.html", "json", "ODbL: attribution required", false, 30 * D),
    s!("opensky", "OpenSky flights over Dhaka", "alt", "https://opensky-network.org/api/states/all", "json", "Non-commercial limits", false, H),
];
