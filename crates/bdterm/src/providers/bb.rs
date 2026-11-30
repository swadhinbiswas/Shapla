//! Bangladesh Bank exchange-rate page (HTML table).
//! The column layout is NOT verified: save a fixture from the live page, check which column is
//! buy/sell/average, and tighten `parse_fx_table`. Until then rows are emitted as c1..cN and flagged `parsed`.

use crate::provider::{Ctx, Output, Provider, Record};
use anyhow::Result;
use async_trait::async_trait;
use chrono::Utc;
use regex::Regex;
use scraper::{Html, Selector};

pub struct BbFx;

pub fn extract_tables(html: &str) -> Vec<Vec<Vec<String>>> {
    let doc = Html::parse_document(html);
    let (t, tr, cell) = (
        Selector::parse("table").unwrap(),
        Selector::parse("tr").unwrap(),
        Selector::parse("td, th").unwrap(),
    );
    doc.select(&t)
        .map(|table| {
            table
                .select(&tr)
                .map(|row| row.select(&cell).map(|c| c.text().collect::<String>().trim().to_string()).collect())
                .collect()
        })
        .collect()
}

pub fn parse_fx_table(html: &str, as_of: &str) -> Vec<Record> {
    let code_re = Regex::new(r"^[A-Z]{3}$").unwrap();
    let mut out = vec![];
    for table in extract_tables(html) {
        for row in table {
            let Some(code) = row.iter().find(|c| code_re.is_match(c)) else { continue };
            let mut idx = 0;
            for cell in &row {
                if let Ok(v) = cell.replace(',', "").parse::<f64>() {
                    idx += 1;
                    out.push(Record::Obs {
                        series: format!("bb.fx.{code}.c{idx}"),
                        as_of: as_of.into(),
                        dims: String::new(),
                        value: v,
                        unit: "BDT".into(),
                        parsed: true,
                    });
                }
            }
        }
    }
    out
}

#[async_trait]
impl Provider for BbFx {
    fn id(&self) -> &'static str { "bb_fx" }
    async fn fetch(&self, ctx: &Ctx) -> Result<Output> {
        let url = "https://www.bb.org.bd/en/index.php/econdata/exchangerate";
        match ctx.get_saved(self.id(), url, &[]).await? {
            Some((b, id)) => {
                let html = String::from_utf8_lossy(&b);
                let today = Utc::now().format("%Y-%m-%d").to_string();
                Ok(Output { raw_id: Some(id), records: parse_fx_table(&html, &today) })
            }
            None => Ok(Output { raw_id: None, records: vec![] }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_usd_row() {
        let html = "<table><tr><th>Currency</th><th>Rate</th></tr><tr><td>USD</td><td>122.50</td></tr></table>";
        let r = parse_fx_table(html, "2026-11-28");
        assert_eq!(r.len(), 1);
    }
}
