//! Open JSON APIs: World Bank, IMF DataMapper, FRED, USGS, Open-Meteo.

use crate::provider::{Ctx, Output, Provider, Record};
use anyhow::{anyhow, Result};
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use serde_json::Value;

// ───────────── World Bank ─────────────
pub struct WorldBank;

/// (indicator code, series suffix, unit)
const WB_INDICATORS: &[(&str, &str, &str)] = &[
    ("NY.GDP.MKTP.KD.ZG", "gdp_growth", "%"),
    ("FP.CPI.TOTL.ZG", "cpi_inflation", "%"),
    ("PA.NUS.FCRF", "official_fx_bdt_per_usd", "BDT/USD"),
    ("FI.RES.TOTL.CD", "reserves_usd", "USD"),
    ("BX.TRF.PWKR.CD.DT", "remittances_usd", "USD"),
    ("SP.POP.TOTL", "population", "persons"),
    ("NE.EXP.GNFS.ZS", "exports_pct_gdp", "% GDP"),
];

pub fn parse_worldbank(v: &Value, suffix: &str, unit: &str) -> Vec<Record> {
    let mut out = vec![];
    if let Some(arr) = v.get(1).and_then(|x| x.as_array()) {
        for row in arr {
            if let (Some(date), Some(val)) = (row["date"].as_str(), row["value"].as_f64()) {
                out.push(Record::obs(format!("wb.{suffix}"), date, val, unit));
            }
        }
    }
    out
}

#[async_trait]
impl Provider for WorldBank {
    fn id(&self) -> &'static str { "worldbank" }
    async fn fetch(&self, ctx: &Ctx) -> Result<Output> {
        let mut recs = vec![];
        let mut raw = None;
        for (code, suffix, unit) in WB_INDICATORS {
            let url = format!("https://api.worldbank.org/v2/country/BGD/indicator/{code}?format=json&per_page=100");
            if let Some((b, id)) = ctx.get_saved(self.id(), &url, &[]).await? {
                raw = Some(id);
                let v: Value = serde_json::from_slice(&b)?;
                recs.extend(parse_worldbank(&v, suffix, unit));
            }
        }
        Ok(Output { raw_id: raw, records: recs })
    }
}

// ───────────── IMF DataMapper ─────────────
pub struct ImfDataMapper;

const IMF_INDICATORS: &[(&str, &str, &str)] = &[
    ("NGDP_RPCH", "gdp_growth", "%"),
    ("PCPIPCH", "cpi_inflation", "%"),
    ("BCA_NGDPD", "current_account_pct_gdp", "% GDP"),
    ("GGXWDG_NGDP", "gov_debt_pct_gdp", "% GDP"),
];

pub fn parse_imf(v: &Value, code: &str, suffix: &str, unit: &str) -> Vec<Record> {
    let mut out = vec![];
    if let Some(m) = v["values"][code]["BGD"].as_object() {
        for (year, val) in m {
            if let Some(x) = val.as_f64() {
                out.push(Record::obs(format!("imf.{suffix}"), year.clone(), x, unit));
            }
        }
    }
    out
}

#[async_trait]
impl Provider for ImfDataMapper {
    fn id(&self) -> &'static str { "imf_datamapper" }
    async fn fetch(&self, ctx: &Ctx) -> Result<Output> {
        let mut recs = vec![];
        let mut raw = None;
        for (code, suffix, unit) in IMF_INDICATORS {
            let url = format!("https://www.imf.org/external/datamapper/api/v1/{code}/BGD");
            if let Some((b, id)) = ctx.get_saved(self.id(), &url, &[]).await? {
                raw = Some(id);
                let v: Value = serde_json::from_slice(&b)?;
                recs.extend(parse_imf(&v, code, suffix, unit));
            }
        }
        Ok(Output { raw_id: raw, records: recs })
    }
}

// ───────────── FRED (needs FRED_API_KEY) ─────────────
pub struct Fred;

const FRED_SERIES: &[(&str, &str, &str)] = &[
    ("DCOILBRENTEU", "brent_usd", "USD/bbl"),
    ("DFF", "fed_funds_rate", "%"),
    ("DTWEXBGS", "usd_broad_index", "index"),
    ("DGS10", "ust_10y", "%"),
    ("XRNCUSBDA618NRUG", "bdt_per_usd_annual", "BDT/USD"),
];

pub fn parse_fred(v: &Value, suffix: &str, unit: &str) -> Vec<Record> {
    let mut out = vec![];
    if let Some(arr) = v["observations"].as_array() {
        for o in arr {
            // FRED uses "." for missing values
            if let (Some(d), Some(val)) = (o["date"].as_str(), o["value"].as_str().and_then(|s| s.parse::<f64>().ok())) {
                out.push(Record::obs(format!("fred.{suffix}"), d, val, unit));
            }
        }
    }
    out
}

#[async_trait]
impl Provider for Fred {
    fn id(&self) -> &'static str { "fred" }
    async fn fetch(&self, ctx: &Ctx) -> Result<Output> {
        let key = std::env::var("FRED_API_KEY").map_err(|_| anyhow!("FRED_API_KEY not set (free key from fred.stlouisfed.org)"))?;
        let start = (Utc::now() - Duration::days(730)).format("%Y-%m-%d");
        let mut recs = vec![];
        let mut raw = None;
        for (sid, suffix, unit) in FRED_SERIES {
            let url = format!(
                "https://api.stlouisfed.org/fred/series/observations?series_id={sid}&api_key={key}&file_type=json&observation_start={start}"
            );
            if let Some((b, id)) = ctx.get_saved(self.id(), &url, &[]).await? {
                raw = Some(id);
                let v: Value = serde_json::from_slice(&b)?;
                recs.extend(parse_fred(&v, suffix, unit));
            }
        }
        Ok(Output { raw_id: raw, records: recs })
    }
}

// ───────────── USGS earthquakes ─────────────
pub struct Usgs;

pub fn parse_usgs(v: &Value) -> Vec<Record> {
    let mut out = vec![];
    if let Some(feats) = v["features"].as_array() {
        for f in feats {
            let p = &f["properties"];
            let c = &f["geometry"]["coordinates"];
            let (Some(id), Some(ms), Some(lon), Some(lat)) =
                (f["id"].as_str(), p["time"].as_i64(), c[0].as_f64(), c[1].as_f64()) else { continue };
            let time = DateTime::from_timestamp_millis(ms).map(|d| d.to_rfc3339()).unwrap_or_default();
            out.push(Record::Quake {
                id: id.into(), time, mag: p["mag"].as_f64(),
                place: p["place"].as_str().unwrap_or("").into(),
                lat, lon, depth_km: c[2].as_f64(),
            });
        }
    }
    out
}

#[async_trait]
impl Provider for Usgs {
    fn id(&self) -> &'static str { "usgs_quakes" }
    async fn fetch(&self, ctx: &Ctx) -> Result<Output> {
        let start = (Utc::now() - Duration::days(30)).format("%Y-%m-%d");
        // bounding box around Bangladesh and neighbours
        let url = format!(
            "https://earthquake.usgs.gov/fdsnws/event/1/query?format=geojson&minlatitude=19&maxlatitude=29&minlongitude=87&maxlongitude=94&minmagnitude=3&starttime={start}"
        );
        match ctx.get_saved(self.id(), &url, &[]).await? {
            Some((b, id)) => Ok(Output { raw_id: Some(id), records: parse_usgs(&serde_json::from_slice(&b)?) }),
            None => Ok(Output { raw_id: None, records: vec![] }),
        }
    }
}

// ───────────── Open-Meteo (NON-COMMERCIAL use only) ─────────────
pub struct OpenMeteo;

const CITIES: &[(&str, f64, f64)] = &[
    ("Dhaka", 23.81, 90.41),
    ("Chattogram", 22.36, 91.78),
    ("Sylhet", 24.90, 91.87),
    ("Khulna", 22.82, 89.55),
    ("Rajshahi", 24.37, 88.60),
];

pub fn parse_open_meteo(v: &Value, city: &str) -> Vec<Record> {
    let mut out = vec![];
    let h = &v["hourly"];
    if let Some(times) = h["time"].as_array() {
        for (i, t) in times.iter().enumerate() {
            out.push(Record::Weather {
                location: city.into(),
                ts: t.as_str().unwrap_or("").into(),
                temp_c: h["temperature_2m"][i].as_f64(),
                precip_mm: h["precipitation"][i].as_f64(),
            });
        }
    }
    out
}

#[async_trait]
impl Provider for OpenMeteo {
    fn id(&self) -> &'static str { "open_meteo" }
    async fn fetch(&self, ctx: &Ctx) -> Result<Output> {
        let mut recs = vec![];
        let mut raw = None;
        for (name, lat, lon) in CITIES {
            let url = format!(
                "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&hourly=temperature_2m,precipitation&forecast_days=3&timezone=UTC"
            );
            if let Some((b, id)) = ctx.get_saved(self.id(), &url, &[]).await? {
                raw = Some(id);
                recs.extend(parse_open_meteo(&serde_json::from_slice(&b)?, name));
            }
        }
        Ok(Output { raw_id: raw, records: recs })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn worldbank_skips_nulls() {
        let v = json!([{"page":1}, [{"date":"2023","value":5.8},{"date":"2022","value":null}]]);
        assert_eq!(parse_worldbank(&v, "gdp_growth", "%").len(), 1);
    }

    #[test]
    fn fred_skips_dot() {
        let v = json!({"observations":[{"date":"2026-01-01","value":"."},{"date":"2026-01-02","value":"71.2"}]});
        assert_eq!(parse_fred(&v, "brent_usd", "USD/bbl").len(), 1);
    }

    #[test]
    fn usgs_parses_feature() {
        let v = json!({"features":[{"id":"us1","properties":{"mag":4.1,"place":"X","time":1700000000000i64},"geometry":{"coordinates":[91.0,24.0,10.0]}}]});
        assert_eq!(parse_usgs(&v).len(), 1);
    }
}
