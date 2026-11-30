//! Reproducible dataset export: portable CSV tables plus a checksummed manifest.
//!
//! Parquet conversion is a documented DuckDB step; the CSV layer is the
//! versioned, human-readable interchange. Every row comes from a real feed.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{IndexQuote, MacroSeries, Quote};

pub const DATASET_VERSION: &str = "v1";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub rows: usize,
    pub bytes: usize,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub generated_at: String,
    pub as_of: Option<String>,
    pub schema: u32,
    pub sources: Vec<String>,
    pub files: Vec<FileEntry>,
    pub note: String,
}

fn cell(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn digest(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    format!("{:x}", h.finalize())
}

/// Daily index closes with the exchange's own date labels.
pub fn index_prices_csv(indices: &[IndexQuote]) -> String {
    let mut out = String::from("date,index,close\n");
    let mut rows: Vec<(String, String, f64)> = Vec::new();
    for idx in indices {
        for (i, v) in idx.history.iter().enumerate() {
            let date = idx
                .history_dates
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("unknown-{}", i));
            rows.push((date, idx.symbol.clone(), *v));
        }
    }
    // Stable ordering: date label, then index code.
    rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    for (date, symbol, close) in rows {
        out.push_str(&format!("{},{},{:.8}\n", cell(&date), cell(&symbol), close));
    }
    out
}

/// Current exchange cross-section. Only real price fields are exported;
/// unavailable fundamentals stay as empty cells, never guessed.
pub fn snapshot_prices_csv(instruments: &[Quote]) -> String {
    let mut out = String::from(
        "symbol,name,sector,category,close,prev_close,open,day_high,day_low,change_pct,volume,turnover,trades,week52_high,week52_low\n",
    );
    for q in instruments {
        out.push_str(&format!(
            "{},{},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.2},{:.2},{},{:.6},{:.6}\n",
            cell(&q.symbol),
            cell(&q.name),
            cell(&q.sector),
            cell(&q.category),
            q.price,
            q.prev_close,
            q.open,
            q.day_high,
            q.day_low,
            q.change_pct,
            q.volume,
            q.turnover,
            q.trade_count,
            q.week52_high,
            q.week52_low,
        ));
    }
    out
}

/// Macro series with publication-year labels as provided by the source.
pub fn macro_csv(series: &[MacroSeries]) -> String {
    let mut out = String::from("name,unit,period,value,source\n");
    for s in series {
        for (i, v) in s.values.iter().enumerate() {
            let period = s.years.get(i).cloned().unwrap_or_default();
            out.push_str(&format!(
                "{},{},{},{:.8},{}\n",
                cell(&s.name),
                cell(&s.unit),
                cell(&period),
                v,
                cell(&s.source),
            ));
        }
    }
    out
}

/// Build a manifest from finished file contents.
pub fn manifest(
    generated_at: String,
    as_of: Option<String>,
    schema: u32,
    files: &[(&str, &str)],
) -> Manifest {
    Manifest {
        version: DATASET_VERSION.into(),
        generated_at,
        as_of,
        schema,
        sources: vec![
            "dse.com.bd/api/live/index-history?range=1Y".into(),
            "dse.com.bd/api/live/snapshot".into(),
            "worldbank.org API / Bangladesh Bank / USGS / Open-Meteo".into(),
        ],
        files: files.iter().map(|(name, text)| FileEntry {
            name: (*name).into(),
            rows: text.lines().count().saturating_sub(1),
            bytes: text.len(),
            sha256: digest(text),
        }).collect(),
        note: "Research only. Historical index range is one year; per-stock history and corporate actions require a licensed feed.".into(),
    }
}

/// Serialize the manifest as pretty JSON.
pub fn manifest_json(m: &Manifest) -> String {
    serde_json::to_string_pretty(m).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idx() -> IndexQuote {
        IndexQuote {
            symbol: "DSEX".into(),
            name: "DSEX".into(),
            value: 5000.0,
            change_pct: 0.0,
            turnover: 0.0,
            history: vec![100.0, 110.0],
            history_dates: vec!["d1".into(), "d2".into()],
            source: "test".into(),
        }
    }

    #[test]
    fn csv_has_real_rows_and_stable_order() {
        let csv = index_prices_csv(&[idx()]);
        assert!(csv.starts_with("date,index,close\n"));
        assert_eq!(csv.lines().count(), 3);
        assert!(csv.contains("d1,DSEX,100.00000000"));
    }

    #[test]
    fn manifest_checksums_are_content_addressed() {
        let m = manifest("t".into(), None, 2, &[("a.csv", "x,y\n1,2\n")]);
        assert_eq!(m.version, "v1");
        assert_eq!(m.files[0].rows, 1);
        assert_eq!(m.files[0].sha256, digest("x,y\n1,2\n"));
        let json = manifest_json(&m);
        assert!(json.contains("\"sha256\""));
    }

    #[test]
    fn csv_cells_are_escaped() {
        assert_eq!(cell("a,b"), "\"a,b\"");
        assert_eq!(cell("a\"b"), "\"a\"\"b\"");
    }
}
