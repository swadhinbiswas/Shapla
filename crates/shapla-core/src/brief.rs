//! Data-driven morning brief and export helpers.
//!
//! The brief is generated from the same `DataSet` the UI renders, so it cannot
//! silently disagree with the terminal. It is always labelled as derived data.

use crate::format::{self, NumberMode};
use crate::DataSet;

fn pct(value: f64) -> String {
    format::pct_symbol(value, 2)
}

fn top_movers(data: &DataSet, mode: NumberMode) -> (Vec<String>, Vec<String>) {
    let mut list = data.instruments.clone();
    list.sort_by(|a, b| {
        b.change_pct
            .partial_cmp(&a.change_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let gainers = list
        .iter()
        .take(3)
        .map(|q| {
            format!(
                "{} {} ({})",
                q.symbol,
                format::decimal(q.price, 2, mode),
                pct(q.change_pct)
            )
        })
        .collect();
    let losers = list
        .iter()
        .rev()
        .take(3)
        .map(|q| {
            format!(
                "{} {} ({})",
                q.symbol,
                format::decimal(q.price, 2, mode),
                pct(q.change_pct)
            )
        })
        .collect();
    (gainers, losers)
}

/// Produce a markdown brief. `mode` controls huge-number grouping.
pub fn generate(data: &DataSet, mode: NumberMode) -> String {
    let mut out = String::new();
    out.push_str("# Shapla Morning Brief\n\n");
    out.push_str(&format!(
        "_Generated from {} data; delayed/unofficial. Not investment advice._\n\n",
        if data.live_prices {
            "live exchange"
        } else {
            "demo/cached"
        }
    ));

    out.push_str("## What changed\n\n");
    for idx in data.indices.iter().take(3) {
        out.push_str(&format!(
            "- {} {} ({})\n",
            idx.symbol,
            format::decimal(idx.value, 2, mode),
            pct(idx.change_pct)
        ));
    }
    if let Some(usd) = data.rates.iter().find(|r| r.name == "USD/BDT") {
        out.push_str(&format!("- USD/BDT {:.2}\n", usd.value));
    }
    let (gainers, losers) = top_movers(data, mode);
    out.push_str(&format!("- Gainers: {}\n", gainers.join(", ")));
    out.push_str(&format!("- Losers: {}\n", losers.join(", ")));
    out.push('\n');

    out.push_str("## Today's calendar\n\n");
    for event in data.calendar.iter().take(5) {
        out.push_str(&format!(
            "- {} {} — {}\n",
            event.date, event.time, event.title
        ));
    }
    out.push('\n');

    out.push_str("## Risks to watch\n\n");
    let advances = data
        .instruments
        .iter()
        .filter(|q| q.change_pct > 0.0)
        .count();
    let declines = data
        .instruments
        .iter()
        .filter(|q| q.change_pct < 0.0)
        .count();
    out.push_str(&format!(
        "- Breadth: {} advances / {} declines\n",
        advances, declines
    ));
    if let Some(npl) = data.macro_series.iter().find(|s| s.name == "NPL ratio") {
        out.push_str(&format!(
            "- Bank NPL ratio: {:.1}%\n",
            npl.values.last().copied().unwrap_or(0.0)
        ));
    }
    if let Some(cpi) = data.macro_series.iter().find(|s| s.name == "CPI inflation") {
        out.push_str(&format!(
            "- CPI inflation: {:.1}%\n",
            cpi.values.last().copied().unwrap_or(0.0)
        ));
    }
    out.push_str("- Verify all figures against primary sources before acting.\n");
    out
}

pub fn holdings_csv(data: &DataSet) -> String {
    let mut out = String::from("symbol,quantity,avg_cost,market_price,market_value,pnl\n");
    for h in &data.holdings {
        out.push_str(&format!(
            "{},{},{},{},{:.2},{:.2}\n",
            csv_escape(&h.symbol),
            h.quantity,
            h.avg_cost,
            h.market_price,
            h.market_value(),
            h.pnl()
        ));
    }
    out
}

pub fn watchlist_csv(symbols: &[String], data: &DataSet) -> String {
    let mut out = String::from("symbol,name,price,change_pct,sector\n");
    for symbol in symbols {
        if let Some(q) = data.instruments.iter().find(|q| &q.symbol == symbol) {
            out.push_str(&format!(
                "{},{},{:.2},{:.2},{}\n",
                csv_escape(&q.symbol),
                csv_escape(&q.name),
                q.price,
                q.change_pct,
                csv_escape(&q.sector)
            ));
        }
    }
    out
}

pub fn instruments_csv(data: &DataSet) -> String {
    let mut out = String::from("symbol,name,sector,category,price,change_pct,volume,turnover\n");
    for q in &data.instruments {
        out.push_str(&format!(
            "{},{},{},{},{:.2},{:.2},{:.0},{:.0}\n",
            csv_escape(&q.symbol),
            csv_escape(&q.name),
            csv_escape(&q.sector),
            csv_escape(&q.category),
            q.price,
            q.change_pct,
            q.volume,
            q.turnover
        ));
    }
    out
}

pub fn rates_csv(data: &DataSet) -> String {
    let mut out = String::from("name,value,change,unit,source\n");
    for r in &data.rates {
        out.push_str(&format!(
            "{},{:.4},{:.4},{},{}\n",
            csv_escape(&r.name),
            r.value,
            r.change,
            csv_escape(&r.unit),
            csv_escape(&r.source)
        ));
    }
    out
}

pub fn news_markdown(data: &DataSet) -> String {
    let mut out =
        String::from("# Shapla News & Filings\n\n_ headlines only; links are not copied _\n\n");
    for item in data.news.iter().chain(data.filings.iter()).take(40) {
        out.push_str(&format!(
            "- {} [{}] {} {}\n",
            item.time,
            item.source,
            item.headline,
            format::pct_symbol(item.sentiment, 2)
        ));
    }
    out
}

pub fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_escaping() {
        assert_eq!(csv_escape("plain"), "plain");
        assert_eq!(csv_escape("a,b"), "\"a,b\"");
        assert_eq!(csv_escape("a\"b"), "\"a\"\"b\"");
    }

    #[test]
    fn number_mode_is_consistent() {
        let mut data = crate::DataSet {
            schema: 2,
            indices: vec![],
            instruments: vec![],
            candles: vec![],
            sectors: vec![],
            rates: vec![],
            curve: vec![],
            macro_series: vec![],
            news: vec![],
            filings: vec![],
            calendar: vec![],
            districts: vec![],
            holdings: vec![],
            health: vec![],
            tick: 0,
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
        };
        data.instruments.push(crate::Quote {
            symbol: "BIG".into(),
            name: "Big".into(),
            price: 100_000.0,
            prev_close: 99_000.0,
            open: 99_000.0,
            day_high: 100_000.0,
            day_low: 99_000.0,
            trade_count: 0,
            change_pct: 1.0,
            volume: 0.0,
            turnover: 0.0,
            sector: "X".into(),
            category: "A".into(),
            week52_high: 0.0,
            week52_low: 0.0,
            pe: None,
            pb: None,
            eps: None,
            nav: None,
            yield_pct: None,
            market_cap: 0.0,
        });
        let indian = generate(&data, NumberMode::Indian);
        let international = generate(&data, NumberMode::International);
        assert!(indian.contains("1,00,000.00"));
        assert!(international.contains("100,000.00"));
        assert!(!international.contains("1,00,000.00"));
    }

    #[test]
    fn brief_is_data_driven() {
        let data = crate::DataSet {
            schema: 2,
            indices: vec![],
            instruments: vec![],
            candles: vec![],
            sectors: vec![],
            rates: vec![],
            curve: vec![],
            macro_series: vec![],
            news: vec![],
            filings: vec![],
            calendar: vec![],
            districts: vec![],
            holdings: vec![],
            health: vec![],
            tick: 0,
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
        };
        let brief = generate(&data, NumberMode::Indian);
        assert!(brief.contains("Morning Brief"));
        assert!(brief.contains("Not investment advice"));
        assert!(brief.contains("Breadth: 0 advances / 0 declines"));
        assert!(holdings_csv(&data).starts_with("symbol,quantity"));
    }
}
