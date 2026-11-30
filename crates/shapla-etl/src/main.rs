//! Bronze → Silver → Gold ETL for Bangladesh market data.
//!
//! Bronze stores immutable, checksummed raw payloads. Silver parses, types and
//! quality-checks them. Gold computes research features and loads the serving
//! cache. Every artifact records the checksum of its inputs (lineage).

use anyhow::{anyhow, Context, Result};
use clap::Parser;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use shapla_core::dataset::{self, DATASET_VERSION};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Parser)]
#[command(name = "shapla-etl")]
struct Cli {
    /// Data directory holding bronze/silver/gold and the SQLite serving cache.
    #[arg(long, default_value = "./etl-data")]
    data_dir: PathBuf,
    /// ETL stage: bronze, silver, gold or all.
    #[arg(long, default_value = "all")]
    stage: String,
    /// Fetch live sources. Offline by default; DSE /api is opt-in.
    #[arg(long)]
    live: bool,
    /// Directory of committed fixtures used when --live is absent.
    #[arg(long, default_value = "tests/fixtures")]
    fixtures: PathBuf,
    /// Run date partition (YYYY-MM-DD). Defaults to today's UTC date.
    #[arg(long)]
    date: Option<String>,
}

#[derive(Clone)]
struct SourceSpec {
    name: &'static str,
    url: &'static str,
    fixture: &'static str,
    ext: &'static str,
}

const SOURCES: &[SourceSpec] = &[
    SourceSpec {
        name: "dse_snapshot",
        url: shapla_data::dse::SNAPSHOT_URL,
        fixture: "dse_snapshot.json",
        ext: "json",
    },
    SourceSpec {
        name: "dse_intraday",
        url: shapla_data::dse::INTRADAY_URL,
        fixture: "dse_intraday.json",
        ext: "json",
    },
    SourceSpec {
        name: "dse_index_history",
        url: shapla_data::dse::HISTORY_URL,
        fixture: "dse_index_history.json",
        ext: "json",
    },
    SourceSpec {
        name: "bb_fx",
        url: shapla_data::bb::FX_URL,
        fixture: "bb_exchange_rates.html",
        ext: "html",
    },
    SourceSpec {
        name: "bb_treasury",
        url: shapla_data::bb::TREASURY_URL,
        fixture: "bb_treasury.html",
        ext: "html",
    },
    SourceSpec {
        name: "bb_auction",
        url: shapla_data::bb::AUCTION_CALENDAR_URL,
        fixture: "bb_auction_calendar.html",
        ext: "html",
    },
    SourceSpec {
        name: "bb_remittance",
        url: shapla_data::remittance::URL,
        fixture: "bb_remittance_monthly.html",
        ext: "html",
    },
    SourceSpec {
        name: "wb_gdp",
        url: shapla_data::worldbank::GDP_URL,
        fixture: "wb_gdp.json",
        ext: "json",
    },
    SourceSpec {
        name: "wb_cpi",
        url: shapla_data::worldbank::CPI_URL,
        fixture: "wb_cpi.json",
        ext: "json",
    },
    SourceSpec {
        name: "rss_tbs",
        url: "https://www.tbsnews.net/economy/rss.xml",
        fixture: "tbs_economy.xml",
        ext: "xml",
    },
    SourceSpec {
        name: "rss_dailystar",
        url: "https://www.thedailystar.net/frontpage/rss.xml",
        fixture: "dailystar_frontpage.xml",
        ext: "xml",
    },
    SourceSpec {
        name: "imf_gdp",
        url: "https://www.imf.org/external/datamapper/api/v1/NGDP_RPCH/BGD",
        fixture: "imf_gdp.json",
        ext: "json",
    },
];

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Artifact {
    name: String,
    path: String,
    rows: Option<usize>,
    bytes: usize,
    sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StageManifest {
    stage: String,
    date: String,
    generated_at: String,
    inputs: Vec<Artifact>,
    outputs: Vec<Artifact>,
    notes: Vec<String>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    fs::write(path, serde_json::to_string_pretty(value)? + "\n")?;
    Ok(())
}

fn artifact(name: &str, path: &Path, rows: Option<usize>, bytes: &[u8]) -> Artifact {
    Artifact {
        name: name.into(),
        path: path.to_string_lossy().into(),
        rows,
        bytes: bytes.len(),
        sha256: digest(bytes),
    }
}

fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn date_partition(cli: &Cli) -> String {
    cli.date
        .clone()
        .unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%d").to_string())
}

/// Extract: write immutable raw payloads plus metadata for one date partition.
fn bronze(cli: &Cli, date: &str) -> Result<StageManifest> {
    let dir = cli.data_dir.join("etl").join("bronze").join(date);
    fs::create_dir_all(&dir)?;
    let client = reqwest::blocking::Client::builder()
        .user_agent("ShaplaETL/0.1 (research; opt-in; polite)")
        .timeout(std::time::Duration::from_secs(20))
        .build()?;

    let mut outputs = Vec::new();
    let mut notes = Vec::new();
    for spec in SOURCES {
        let path = dir.join(format!("{}.{}", spec.name, spec.ext));
        let meta_path = dir.join(format!("{}.meta.json", spec.name));
        let (bytes, origin, status) = if path.exists() {
            let bytes = fs::read(&path)?;
            (bytes, "reused".to_string(), 0)
        } else if cli.live {
            match client.get(spec.url).send() {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    match resp.bytes() {
                        Ok(b) => (b.to_vec(), "live".to_string(), status),
                        Err(e) => {
                            notes.push(format!("{} fetch body failed: {}", spec.name, e));
                            continue;
                        }
                    }
                }
                Err(e) => {
                    notes.push(format!("{} fetch failed: {}", spec.name, e));
                    continue;
                }
            }
        } else {
            let fixture = cli.fixtures.join(spec.fixture);
            let bytes = fs::read(&fixture)
                .with_context(|| format!("missing fixture {}", fixture.display()))?;
            (bytes, "fixture".to_string(), 0)
        };
        fs::write(&path, &bytes)?;
        let meta = serde_json::json!({
            "name": spec.name,
            "url": spec.url,
            "fetched_at": chrono::Utc::now().to_rfc3339(),
            "origin": origin,
            "http_status": status,
            "bytes": bytes.len(),
            "sha256": digest(&bytes),
        });
        write_json(&meta_path, &meta)?;
        outputs.push(artifact(spec.name, &path, None, &bytes));
    }
    let manifest = StageManifest {
        stage: "bronze".into(),
        date: date.into(),
        generated_at: chrono::Utc::now().to_rfc3339(),
        inputs: vec![],
        outputs: outputs.clone(),
        notes,
    };
    write_json(&dir.join("manifest.json"), &manifest)?;
    Ok(manifest)
}

fn read_bronze(cli: &Cli, date: &str, name: &str) -> Result<Vec<u8>> {
    let spec = SOURCES
        .iter()
        .find(|s| s.name == name)
        .ok_or_else(|| anyhow!("unknown source {}", name))?;
    fs::read(
        cli.data_dir
            .join("etl")
            .join("bronze")
            .join(date)
            .join(format!("{}.{}", name, spec.ext)),
    )
    .with_context(|| format!("bronze artifact {} missing", name))
}

/// Type the non-DSE bronze payloads into the shared DataSet. Missing or
/// unparseable sources are skipped with a note; nothing is invented.
fn enrich_from_bronze(cli: &Cli, date: &str, data: &mut shapla_core::DataSet) -> Vec<String> {
    let mut notes = Vec::new();
    if let Ok(raw) = read_bronze(cli, date, "bb_fx") {
        if let Ok(fx) = shapla_data::bb::parse_exchange_rates(&String::from_utf8_lossy(&raw)) {
            let mut rates = vec![shapla_core::Rate {
                name: "USD/BDT".into(),
                value: fx.usd_bdt,
                change: 0.0,
                unit: "BDT".into(),
                history: vec![],
                source: "Bangladesh Bank".into(),
            }];
            rates.extend(fx.cross.into_iter().map(|(name, value)| shapla_core::Rate {
                name,
                value,
                change: 0.0,
                unit: "BDT".into(),
                history: vec![],
                source: "Bangladesh Bank".into(),
            }));
            notes.push(format!("FX rates: {}", rates.len()));
            data.rates = rates;
        }
    }
    if let Ok(raw) = read_bronze(cli, date, "bb_treasury") {
        let curve = shapla_data::bb::parse_treasury(&String::from_utf8_lossy(&raw));
        notes.push(format!("treasury tenors: {}", curve.len()));
        data.curve = curve;
    }
    if let Ok(raw) = read_bronze(cli, date, "bb_auction") {
        let calendar = shapla_data::bb::parse_auction_calendar(&String::from_utf8_lossy(&raw));
        notes.push(format!("auction events: {}", calendar.len()));
        data.calendar = calendar;
    }
    if let Ok(raw) = read_bronze(cli, date, "bb_remittance") {
        let rows = shapla_data::remittance::parse_table(&String::from_utf8_lossy(&raw));
        let mut years = Vec::new();
        let mut usd = Vec::new();
        let mut bdt = Vec::new();
        for (period, u, b) in rows {
            years.push(period);
            usd.push(u);
            bdt.push(b);
        }
        if !years.is_empty() {
            data.macro_series.push(shapla_core::MacroSeries {
                name: "Wage earners remittance".into(),
                unit: "USD M".into(),
                values: usd,
                years: years.clone(),
                source: "Bangladesh Bank".into(),
            });
            data.macro_series.push(shapla_core::MacroSeries {
                name: "Wage earners remittance".into(),
                unit: "BDT Bn".into(),
                values: bdt,
                years,
                source: "Bangladesh Bank".into(),
            });
            notes.push("remittance series: 2".into());
        }
    }
    for (file, name, unit) in [
        ("wb_gdp", "GDP growth (annual %)", "%"),
        ("wb_cpi", "CPI inflation (annual %)", "%"),
    ] {
        if let Ok(raw) = read_bronze(cli, date, file) {
            if let Ok(rows) =
                shapla_data::worldbank::parse_indicator(&String::from_utf8_lossy(&raw))
            {
                data.macro_series.push(shapla_core::MacroSeries {
                    name: name.into(),
                    unit: unit.into(),
                    years: rows.iter().map(|r| r.0.clone()).collect(),
                    values: rows.iter().map(|r| r.2).collect(),
                    source: "World Bank".into(),
                });
                notes.push(format!("{}: {} points", name, rows.len()));
            }
        }
    }
    if let Ok(raw) = read_bronze(cli, date, "imf_gdp") {
        if let Ok(rows) = shapla_data::worldbank::parse_imf(&String::from_utf8_lossy(&raw), "BGD") {
            data.macro_series.push(shapla_core::MacroSeries {
                name: "IMF real GDP growth".into(),
                unit: "%".into(),
                years: rows.iter().map(|r| r.0.clone()).collect(),
                values: rows.iter().map(|r| r.1).collect(),
                source: "IMF DataMapper".into(),
            });
            notes.push(format!("IMF GDP: {} points", rows.len()));
        }
    }
    for (file, name) in [("rss_tbs", "TBS Economy"), ("rss_dailystar", "Daily Star")] {
        if let Ok(raw) = read_bronze(cli, date, file) {
            if let Ok(items) = shapla_data::rss::parse_feed(&String::from_utf8_lossy(&raw), name) {
                notes.push(format!("{} headlines: {}", name, items.len()));
                data.news.extend(items);
            }
        }
    }
    notes
}

/// Transform: parse, type, quality-check and write silver tables with lineage.
fn silver(cli: &Cli, date: &str) -> Result<StageManifest> {
    let bronze_dir = cli.data_dir.join("etl").join("bronze").join(date);
    let bronze_manifest: StageManifest =
        serde_json::from_slice(&fs::read(bronze_dir.join("manifest.json"))?)?;
    let dir = cli.data_dir.join("etl").join("silver").join(date);
    fs::create_dir_all(&dir)?;

    let snapshot_raw = read_bronze(cli, date, "dse_snapshot")?;
    let intraday_raw = read_bronze(cli, date, "dse_intraday")?;
    let history_raw = read_bronze(cli, date, "dse_index_history")?;
    let snapshot_text = String::from_utf8(snapshot_raw.clone())?;
    let intraday_text = String::from_utf8(intraday_raw.clone())?;
    let history_text = String::from_utf8(history_raw.clone())?;
    let intraday = shapla_data::dse::parse_intraday(&intraday_text).unwrap_or_default();
    let parsed = shapla_data::dse::parse_snapshot(&snapshot_text, &intraday)?;
    let mut data = shapla_data::dse::apply_snapshot(parsed);

    let mut source_notes: Vec<String> = Vec::new();
    if let Ok((dates, values)) = shapla_data::dse::parse_history_points(&history_text) {
        if let Some(dsex) = data.indices.iter_mut().find(|i| i.symbol == "DSEX") {
            dsex.history_dates = dates;
            dsex.history = values;
        }
    }

    source_notes.extend(enrich_from_bronze(cli, date, &mut data));

    let regime = shapla_core::backtest::latest_regime();
    let issues = shapla_data::quality::check_quotes(&data.instruments, regime);
    let mut quotes = String::from("symbol,name,sector,category,close,prev_close,open,day_high,day_low,change_pct,volume,turnover,trades,quality_flag\n");
    for q in &data.instruments {
        let bad = issues.iter().any(|i| i.symbol == q.symbol);
        quotes.push_str(&format!(
            "{},{},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.2},{:.2},{},{}\n",
            csv_cell(&q.symbol),
            csv_cell(&q.name),
            csv_cell(&q.sector),
            csv_cell(&q.category),
            q.price,
            q.prev_close,
            q.open,
            q.day_high,
            q.day_low,
            q.change_pct,
            q.volume,
            q.turnover,
            q.trade_count,
            if bad { "REVIEW" } else { "OK" },
        ));
    }
    let prices = dataset::index_prices_csv(&data.indices);
    let mut issue_csv = String::from("kind,symbol,detail\n");
    for i in &issues {
        issue_csv.push_str(&format!(
            "{:?},{},{}\n",
            i.kind,
            csv_cell(&i.symbol),
            csv_cell(&i.detail)
        ));
    }
    let typed = serde_json::to_string(&data)?;

    let macro_csv = dataset::macro_csv(&data.macro_series);
    let mut rates_csv = String::from("name,value,change,unit,source\n");
    for r in &data.rates {
        rates_csv.push_str(&format!(
            "{},{:.6},{:.6},{},{}\n",
            csv_cell(&r.name),
            r.value,
            r.change,
            csv_cell(&r.unit),
            csv_cell(&r.source),
        ));
    }
    let mut curve_csv = String::from("tenor,yield_pct\n");
    for p in &data.curve {
        curve_csv.push_str(&format!("{},{:.6}\n", csv_cell(&p.tenor), p.yield_pct));
    }
    let mut calendar_csv = String::from("date,time,title,kind\n");
    for e in &data.calendar {
        calendar_csv.push_str(&format!(
            "{},{},{},{}\n",
            csv_cell(&e.date),
            csv_cell(&e.time),
            csv_cell(&e.title),
            csv_cell(&e.kind),
        ));
    }
    let mut news_csv = String::from("date,source,headline,sentiment\n");
    for n in &data.news {
        news_csv.push_str(&format!(
            "{},{},{},{:.4}\n",
            csv_cell(&n.date),
            csv_cell(&n.source),
            csv_cell(&n.headline),
            n.sentiment,
        ));
    }

    let mut outputs = Vec::new();
    for (name, text, rows) in [
        (
            "quotes.csv",
            quotes.as_bytes(),
            Some(data.instruments.len()),
        ),
        ("index_prices.csv", prices.as_bytes(), None),
        (
            "quality_issues.csv",
            issue_csv.as_bytes(),
            Some(issues.len()),
        ),
        ("rates.csv", rates_csv.as_bytes(), Some(data.rates.len())),
        ("curve.csv", curve_csv.as_bytes(), Some(data.curve.len())),
        (
            "calendar.csv",
            calendar_csv.as_bytes(),
            Some(data.calendar.len()),
        ),
        (
            "macro.csv",
            macro_csv.as_bytes(),
            Some(data.macro_series.len()),
        ),
        ("news.csv", news_csv.as_bytes(), Some(data.news.len())),
        ("dataset.json", typed.as_bytes(), None),
    ] {
        let p = dir.join(name);
        fs::write(&p, text)?;
        outputs.push(artifact(name, &p, rows, text));
    }
    let manifest = StageManifest {
        stage: "silver".into(),
        date: date.into(),
        generated_at: chrono::Utc::now().to_rfc3339(),
        inputs: bronze_manifest.outputs.clone(),
        outputs,
        notes: {
            let mut n = vec![
                format!(
                    "parsed {} quotes, {} indices",
                    data.instruments.len(),
                    data.indices.len()
                ),
                format!("quality issues: {}", issues.len()),
            ];
            n.extend(source_notes);
            n
        },
    };
    write_json(&dir.join("manifest.json"), &manifest)?;
    Ok(manifest)
}

/// Load: compute gold features and write them plus the serving SQLite cache.
fn gold(cli: &Cli, date: &str) -> Result<StageManifest> {
    let silver_dir = cli.data_dir.join("etl").join("silver").join(date);
    let silver_manifest: StageManifest =
        serde_json::from_slice(&fs::read(silver_dir.join("manifest.json"))?)?;
    let data: shapla_core::DataSet =
        serde_json::from_slice(&fs::read(silver_dir.join("dataset.json"))?)?;
    let dir = cli.data_dir.join("etl").join("gold").join(date);
    fs::create_dir_all(&dir)?;

    let sectors = shapla_core::quant::sector_analytics(&data.instruments);
    let mut ranks: Vec<f64> = data.instruments.iter().map(|q| q.turnover).collect();
    ranks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = ranks.len().max(1);
    let mut factors = String::from("symbol,composite_score,liquidity_pct,sector_rs,gap_pct,range_pct,close_position,avg_ticket\n");
    for q in &data.instruments {
        let liq = ranks.partition_point(|v| *v < q.turnover) as f64 / n as f64 * 100.0;
        let rs = sectors
            .iter()
            .find(|s| s.name == q.sector)
            .map(|s| s.weighted_return)
            .unwrap_or(0.0);
        if let Some(score) = shapla_core::quant::composite_score(q, liq, rs) {
            let m = shapla_core::quant::instrument_metrics(q);
            factors.push_str(&format!(
                "{},{:.4},{:.2},{:.4},{},{},{},{}\n",
                csv_cell(&q.symbol),
                score,
                liq,
                rs,
                m.gap_pct.map(|v| format!("{:.4}", v)).unwrap_or_default(),
                m.range_pct.map(|v| format!("{:.4}", v)).unwrap_or_default(),
                m.close_position
                    .map(|v| format!("{:.4}", v))
                    .unwrap_or_default(),
                m.avg_ticket_bdt
                    .map(|v| format!("{:.2}", v))
                    .unwrap_or_default(),
            ));
        }
    }
    let p = dir.join("factors.csv");
    fs::write(&p, &factors)?;

    // Load stage: publish the typed snapshot into the serving cache.
    let cache_path = cli.data_dir.join("shapla.sqlite");
    shapla_data::cache::Cache::open(&cache_path)?.save(&data)?;

    let manifest = StageManifest {
        stage: "gold".into(),
        date: date.into(),
        generated_at: chrono::Utc::now().to_rfc3339(),
        inputs: silver_manifest.outputs.clone(),
        outputs: vec![artifact("factors.csv", &p, None, factors.as_bytes())],
        notes: vec![
            format!("dataset schema {} verified", data.schema),
            format!("serving cache: {}", cache_path.display()),
            format!("dataset interchange: {}", DATASET_VERSION),
        ],
    };
    write_json(&dir.join("manifest.json"), &manifest)?;
    Ok(manifest)
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let date = date_partition(&cli);
    match cli.stage.as_str() {
        "bronze" => {
            println!("{}", serde_json::to_string_pretty(&bronze(&cli, &date)?)?);
        }
        "silver" => {
            println!("{}", serde_json::to_string_pretty(&silver(&cli, &date)?)?);
        }
        "gold" => {
            println!("{}", serde_json::to_string_pretty(&gold(&cli, &date)?)?);
        }
        "all" => {
            let b = bronze(&cli, &date)?;
            let s = silver(&cli, &date)?;
            let g = gold(&cli, &date)?;
            println!(
                "bronze {} artifacts · silver {} artifacts · gold {} artifacts",
                b.outputs.len(),
                s.outputs.len(),
                g.outputs.len()
            );
            println!("quality notes: {}", s.notes.join("; "));
        }
        other => return Err(anyhow!("unknown stage {}", other)),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cli(dir: PathBuf) -> Cli {
        Cli {
            data_dir: dir,
            stage: "all".into(),
            live: false,
            fixtures: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures"),
            date: Some("2026-11-30".into()),
        }
    }

    #[test]
    fn full_pipeline_is_idempotent_and_lineaged() {
        let dir = std::env::temp_dir().join(format!("shapla-etl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cli = test_cli(dir.clone());
        let b = bronze(&cli, "2026-11-30").unwrap();
        assert!(b.outputs.len() >= 10);
        let b2 = bronze(&cli, "2026-11-30").unwrap();
        assert_eq!(b.outputs[0].sha256, b2.outputs[0].sha256);
        let s = silver(&cli, "2026-11-30").unwrap();
        assert_eq!(s.stage, "silver");
        assert!(s.inputs.len() >= 10);
        assert!(s.outputs.iter().any(|a| a.name == "quality_issues.csv"));
        assert!(s
            .outputs
            .iter()
            .any(|a| a.name == "rates.csv" && a.rows.unwrap_or(0) > 0));
        assert!(s
            .outputs
            .iter()
            .any(|a| a.name == "macro.csv" && a.rows.unwrap_or(0) > 0));
        assert!(s
            .outputs
            .iter()
            .any(|a| a.name == "news.csv" && a.rows.unwrap_or(0) > 0));
        let g = gold(&cli, "2026-11-30").unwrap();
        assert!(g.inputs.iter().any(|a| a.name == "dataset.json"));
        assert!(dir.join("shapla.sqlite").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
