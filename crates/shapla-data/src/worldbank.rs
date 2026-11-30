//! World Bank open-data provider (no permission required).
//!
//! Fills real GDP/CPI values for Bangladesh and four peer countries. FX and
//! other domains are left empty rather than invented.

use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use shapla_core::{HealthStatus, PeerCountry};
use std::time::Duration;

use crate::{empty::empty_snapshot, provider::DataProvider};

pub const GDP_URL: &str = "https://api.worldbank.org/v2/country/BGD;IND;PAK;LKA;VNM/indicator/NY.GDP.MKTP.KD.ZG?format=json&per_page=100&date=2023:2025";
pub const CPI_URL: &str = "https://api.worldbank.org/v2/country/BGD;IND;PAK;LKA;VNM/indicator/FP.CPI.TOTL.ZG?format=json&per_page=100&date=2023:2025";

const NAMES: [(&str, &str); 5] = [
    ("BGD", "Bangladesh"),
    ("IND", "India"),
    ("PAK", "Pakistan"),
    ("LKA", "Sri Lanka"),
    ("VNM", "Vietnam"),
];

/// Parse a World Bank indicator response into `(country_code, year, value)`.
pub fn parse_indicator(text: &str) -> Result<Vec<(String, String, f64)>> {
    let root: Value = serde_json::from_str(text).context("invalid World Bank JSON")?;
    let rows = root
        .get(1)
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("World Bank payload has no data array"))?;
    let mut out = Vec::new();
    for row in rows {
        let code = row
            .get("countryiso3code")
            .and_then(Value::as_str)
            .unwrap_or("");
        let year = row.get("date").and_then(Value::as_str).unwrap_or("");
        if let Some(value) = row.get("value").and_then(Value::as_f64) {
            if !code.is_empty() && !year.is_empty() {
                out.push((code.to_string(), year.to_string(), value));
            }
        }
    }
    if out.is_empty() {
        return Err(anyhow!("World Bank response had no usable values"));
    }
    Ok(out)
}

/// Latest value per country from a parsed series.
pub fn latest(rows: &[(String, String, f64)]) -> std::collections::HashMap<String, f64> {
    let mut best: std::collections::HashMap<String, (String, f64)> =
        std::collections::HashMap::new();
    for (code, year, value) in rows {
        match best.get(code) {
            Some((best_year, _)) if year.as_str() < best_year.as_str() => {}
            _ => {
                best.insert(code.clone(), (year.clone(), *value));
            }
        }
    }
    best.into_iter().map(|(k, (_, v))| (k, v)).collect()
}

/// Parse an IMF DataMapper indicator response for Bangladesh.
pub fn parse_imf(text: &str, code: &str) -> Result<Vec<(String, f64)>> {
    let root: Value = serde_json::from_str(text).context("invalid IMF JSON")?;
    let years = root
        .get("values")
        .and_then(|v| v.get(code))
        .and_then(|v| v.get("BGD"))
        .and_then(Value::as_object)
        .ok_or_else(|| anyhow!("IMF payload has no BGD series"))?;
    let mut out: Vec<(String, f64)> = years
        .iter()
        .filter_map(|(y, v)| v.as_f64().map(|n| (y.clone(), n)))
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    if out.is_empty() {
        return Err(anyhow!("IMF series was empty"));
    }
    Ok(out)
}

pub struct WorldBankProvider {
    client: reqwest::Client,
}

impl Default for WorldBankProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl WorldBankProvider {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("ShaplaTerminal/0.1 (research; open World Bank API)")
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }

    async fn fetch(&self, url: &str) -> Result<Vec<(String, String, f64)>> {
        let text = self
            .client
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        parse_indicator(&text)
    }
}

impl DataProvider for WorldBankProvider {
    fn name(&self) -> &'static str {
        "World Bank open data (real macro)"
    }

    async fn snapshot(&self) -> Result<shapla_core::DataSet> {
        let mut data = empty_snapshot();
        let gdp = self.fetch(GDP_URL).await?;
        let cpi = self.fetch(CPI_URL).await?;
        let gdp_latest = latest(&gdp);
        let cpi_latest = latest(&cpi);

        data.peers = NAMES
            .iter()
            .map(|(code, name)| PeerCountry {
                code: (*code).to_string(),
                name: (*name).to_string(),
                gdp_growth: gdp_latest.get(*code).copied(),
                cpi: cpi_latest.get(*code).copied(),
                fx: "n/a".into(),
            })
            .collect();

        let years: Vec<String> = gdp
            .iter()
            .filter(|(c, _, _)| c == "BGD")
            .map(|(_, y, _)| y.clone())
            .collect();
        let values: Vec<f64> = gdp
            .iter()
            .filter(|(c, _, _)| c == "BGD")
            .map(|(_, _, v)| *v)
            .collect();
        if !values.is_empty() {
            data.macro_series.push(shapla_core::MacroSeries {
                name: "GDP growth".into(),
                unit: "%".into(),
                years,
                values,
                source: "World Bank API (live)".into(),
            });
        }
        let cpi_years: Vec<String> = cpi
            .iter()
            .filter(|(c, _, _)| c == "BGD")
            .map(|(_, y, _)| y.clone())
            .collect();
        let cpi_values: Vec<f64> = cpi
            .iter()
            .filter(|(c, _, _)| c == "BGD")
            .map(|(_, _, v)| *v)
            .collect();
        if !cpi_values.is_empty() {
            data.macro_series.push(shapla_core::MacroSeries {
                name: "CPI inflation".into(),
                unit: "%".into(),
                years: cpi_years,
                values: cpi_values,
                source: "World Bank API (live)".into(),
            });
        }

        // Additional open indicators from the bdterm source catalog.
        const EXTRA: [(&str, &str, &str); 5] = [
            ("PA.NUS.FCRF", "Official FX", "BDT/USD"),
            ("FI.RES.TOTL.CD", "FX reserves", "USD"),
            ("BX.TRF.PWKR.CD.DT", "Remittance", "USD"),
            ("SP.POP.TOTL", "Population", "persons"),
            ("NE.EXP.GNFS.ZS", "Exports % GDP", "% GDP"),
        ];
        for (code, name, unit) in EXTRA {
            let url = format!(
                "https://api.worldbank.org/v2/country/BGD/indicator/{code}?format=json&per_page=12&date=2014:2025"
            );
            if let Ok(rows) = self.fetch(&url).await {
                let years: Vec<String> = rows
                    .iter()
                    .filter(|(c, _, _)| c == "BGD")
                    .map(|(_, y, _)| y.clone())
                    .collect();
                let values: Vec<f64> = rows
                    .iter()
                    .filter(|(c, _, _)| c == "BGD")
                    .map(|(_, _, v)| *v)
                    .collect();
                if !values.is_empty() {
                    data.macro_series.push(shapla_core::MacroSeries {
                        name: name.into(),
                        unit: unit.into(),
                        years,
                        values,
                        source: "World Bank API (live)".into(),
                    });
                }
            }
        }

        // IMF DataMapper (open, no key): four additional macro series.
        const IMF: [(&str, &str, &str); 4] = [
            ("NGDP_RPCH", "IMF GDP growth", "%"),
            ("PCPIPCH", "IMF CPI inflation", "%"),
            ("BCA_NGDPD", "Current account % GDP", "% GDP"),
            ("GGXWDG_NGDP", "Gov debt % GDP", "% GDP"),
        ];
        let mut imf_ok = true;
        // IMF's endpoint rejects requests carrying a User-Agent header.
        let imf_client = reqwest::Client::new();
        for (code, name, unit) in IMF {
            let url = format!("https://www.imf.org/external/datamapper/api/v1/{code}/BGD");
            // IMF uses a different JSON shape, so fetch and parse directly.
            if let Ok(resp) = imf_client.get(&url).send().await {
                if let Ok(text) = resp.text().await {
                    if let Ok(rows) = parse_imf(&text, code) {
                        let years: Vec<String> = rows.iter().map(|(y, _)| y.clone()).collect();
                        let values: Vec<f64> = rows.iter().map(|(_, v)| *v).collect();
                        data.macro_series.push(shapla_core::MacroSeries {
                            name: name.into(),
                            unit: unit.into(),
                            years,
                            values,
                            source: "IMF DataMapper (live)".into(),
                        });
                    } else {
                        imf_ok = false;
                    }
                } else {
                    imf_ok = false;
                }
            } else {
                imf_ok = false;
            }
        }
        data.health.push(shapla_core::SourceHealth {
            name: "IMF DataMapper".into(),
            domain: "imf.org/external/datamapper".into(),
            last_fetch: chrono::Utc::now(),
            latency_ms: 0,
            errors: if imf_ok { 0 } else { 1 },
            status: if imf_ok {
                HealthStatus::Ok
            } else {
                HealthStatus::Stale
            },
            note: "Live IMF macro series for Bangladesh".into(),
        });

        if let Some(h) = data.health.iter_mut().find(|h| h.name == "World Bank") {
            h.status = HealthStatus::Ok;
            h.note = "Live World Bank GDP/CPI; 5 countries".into();
            h.last_fetch = chrono::Utc::now();
        } else {
            data.health.push(shapla_core::SourceHealth {
                name: "World Bank".into(),
                domain: "api.worldbank.org".into(),
                last_fetch: chrono::Utc::now(),
                latency_ms: 0,
                errors: 0,
                status: HealthStatus::Ok,
                note: "Live World Bank GDP/CPI; 5 countries".into(),
            });
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GDP: &str = include_str!("../../../tests/fixtures/wb_gdp.json");
    const CPI: &str = include_str!("../../../tests/fixtures/wb_cpi.json");

    #[test]
    fn parses_imf_indicators() {
        let rows = parse_imf(
            include_str!("../../../tests/fixtures/imf_gdp.json"),
            "NGDP_RPCH",
        )
        .unwrap();
        assert!(rows.len() > 10);
        assert!(rows.iter().any(|(y, v)| y == "2025" && *v > 0.0));
        assert!(parse_imf("{}", "NGDP_RPCH").is_err());
    }

    #[test]
    fn parses_worldbank_indicators() {
        let gdp = parse_indicator(GDP).unwrap();
        assert_eq!(gdp.len(), 15);
        let latest = latest(&gdp);
        assert!(latest.get("BGD").is_some_and(|v| *v > 0.0 && *v < 20.0));
        assert!(latest.contains_key("IND"));
        assert_eq!(parse_indicator(CPI).unwrap().len(), 15);
        assert!(parse_indicator("{}").is_err());
    }
}
