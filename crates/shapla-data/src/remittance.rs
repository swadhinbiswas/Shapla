//! Bangladesh Bank wage-earner remittance tables.
//!
//! The page at `/econdata/wageremitance` is a POST form: `period=monthly` or
//! `period=yearly`. It returns a single table with USD million and BDT billion
//! columns. No PDF parsing is needed.

use shapla_core::{HealthStatus, MacroSeries, SourceHealth};

pub const URL: &str = "https://www.bb.org.bd/en/index.php/econdata/wageremitance";

fn strip(input: &str) -> String {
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
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cells(row: &str) -> Vec<String> {
    row.split("<td")
        .skip(1)
        .chain(row.split("<th").skip(1))
        .filter_map(|part| part.split('>').nth(1))
        .map(|after| strip(after.split("</").next().unwrap_or("")))
        .collect()
}

/// Parse one remittance table into `(period label, USD million, BDT billion)`.
pub fn parse_table(html: &str) -> Vec<(String, f64, f64)> {
    let mut out = Vec::new();
    let mut fy = String::new();
    for row in html.split("<tr").skip(1) {
        let chunk = row.split("</tr>").next().unwrap_or(row);
        let is_group = chunk.contains("colspan=\"3\"") || chunk.contains("colspan='3'");
        let c = cells(chunk);
        if is_group {
            if let Some(first) = c.first() {
                fy = first.clone();
            }
            continue;
        }
        if c.len() < 3 || c[0].eq_ignore_ascii_case("year/month") {
            continue;
        }
        let (Ok(usd_m), Ok(bdt_bn)) = (
            c[1].replace(',', "").parse::<f64>(),
            c[2].replace(',', "").parse::<f64>(),
        ) else {
            continue;
        };
        let label = if fy.is_empty() {
            c[0].clone()
        } else {
            format!("{} {}", fy, c[0])
        };
        out.push((label, usd_m, bdt_bn));
    }
    out.reverse(); // oldest → newest, as charts expect
    out
}

pub async fn enrich(data: &mut shapla_core::DataSet, client: &reqwest::Client) {
    let mut ok = true;
    for (period, label, unit) in [
        ("monthly", "Remittance monthly (BB)", "USD M"),
        ("yearly", "Remittance FY (BB)", "USD M"),
    ] {
        match client.post(URL).form(&[("period", period)]).send().await {
            Ok(resp) => match resp.text().await {
                Ok(text) => {
                    let rows = parse_table(&text);
                    if rows.is_empty() {
                        ok = false;
                        continue;
                    }
                    let years: Vec<String> = rows.iter().map(|(l, _, _)| l.clone()).collect();
                    let values: Vec<f64> = rows.iter().map(|(_, usd, _)| *usd).collect();
                    data.macro_series.push(MacroSeries {
                        name: label.into(),
                        unit: unit.into(),
                        years,
                        values,
                        source: "Bangladesh Bank remittance (live)".into(),
                    });
                    if period == "monthly" {
                        let bdt: Vec<f64> = rows.iter().map(|(_, _, b)| *b).collect();
                        data.macro_series.push(MacroSeries {
                            name: "Remittance monthly BDT (BB)".into(),
                            unit: "BDT Bn".into(),
                            years: rows.iter().map(|(l, _, _)| l.clone()).collect(),
                            values: bdt,
                            source: "Bangladesh Bank remittance (live)".into(),
                        });
                    }
                }
                Err(_) => ok = false,
            },
            Err(_) => ok = false,
        }
    }
    data.health.push(SourceHealth {
        name: "BB remittance".into(),
        domain: "bb.org.bd/econdata/wageremitance".into(),
        last_fetch: chrono::Utc::now(),
        latency_ms: 0,
        errors: if ok { 0 } else { 1 },
        status: if ok {
            HealthStatus::Ok
        } else {
            HealthStatus::Stale
        },
        note: "Monthly and FY wage-earner remittance (USD M / BDT Bn)".into(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bb_remittance_table() {
        let html = include_str!("../../../tests/fixtures/bb_remittance_monthly.html");
        let rows = parse_table(html);
        assert!(rows.len() > 10);
        assert!(rows
            .iter()
            .any(|(l, usd, bdt)| l.contains("October") && *usd > 2000.0 && *bdt > 200.0));
        assert!(parse_table("<html></html>").is_empty());
    }
}
