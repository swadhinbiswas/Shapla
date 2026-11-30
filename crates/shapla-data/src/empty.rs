//! An honest empty snapshot: no generated numbers, no invented events.
//!
//! Panels that have no permitted live source stay empty and say so through the
//! Sources & Health page. This replaces the old demo snapshot as the startup
//! state; real providers fill in what they are allowed to fetch.

use chrono::Utc;
use shapla_core::{DataSet, HealthStatus, SourceHealth};

pub fn empty_snapshot() -> DataSet {
    DataSet {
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
        health: vec![SourceHealth {
            name: "GEO boundaries".into(),
            domain: "HDX COD-AB BGD".into(),
            last_fetch: Utc::now(),
            latency_ms: 0,
            errors: 0,
            status: HealthStatus::Ok,
            note: "Real simplified polygons embedded (8/64/507)".into(),
        }],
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_snapshot_has_no_fabricated_records() {
        let d = empty_snapshot();
        assert!(d.instruments.is_empty());
        assert!(d.indices.is_empty());
        assert!(d.rates.is_empty());
        assert!(d.news.is_empty());
        assert!(d.calendar.is_empty());
        assert!(d.holdings.is_empty());
        assert!(d.health.iter().any(|h| h.name == "GEO boundaries"));
    }
}
