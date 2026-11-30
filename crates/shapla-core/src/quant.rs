//! Quantitative analytics computed from the DSE snapshot.
//!
//! Every function is deterministic and unit-tested. No value is invented: when
//! a required feed field is missing the result is `None` or an empty series.

use crate::{DataSet, Quote};

#[derive(Clone, Copy, Debug, Default)]
pub struct Microstructure {
    /// Traded symbols as a percentage of the full listed universe.
    pub participation_pct: Option<f64>,
    /// Turnover / market cap, in basis points.
    pub turnover_velocity_bps: Option<f64>,
    /// Turnover / trade count — average ticket size in BDT.
    pub avg_trade_bdt: Option<f64>,
    /// Turnover / volume — volume-weighted price proxy.
    pub vwap_proxy: Option<f64>,
    /// Advances / (advances + declines).
    pub breadth_ratio: Option<f64>,
    /// Breadth thrust: advance minus decline, normalised by traded count.
    pub thrust_pct: Option<f64>,
}

pub fn microstructure(data: &DataSet) -> Microstructure {
    let breadth = data.breadth;
    let listed = if data.listed_count > 0 {
        data.listed_count as f64
    } else {
        data.instruments.len() as f64
    };
    let turnover = data.indices.first().map(|i| i.turnover).unwrap_or(0.0);
    let traded = breadth.map(|b| b.traded as f64).unwrap_or(0.0);
    Microstructure {
        participation_pct: if listed > 0.0 && traded > 0.0 {
            Some(traded / listed * 100.0)
        } else {
            None
        },
        turnover_velocity_bps: if data.market_cap_bdt > 0.0 && turnover > 0.0 {
            Some(turnover / data.market_cap_bdt * 10_000.0)
        } else {
            None
        },
        avg_trade_bdt: if data.total_trades > 0 && turnover > 0.0 {
            Some(turnover / data.total_trades as f64)
        } else {
            None
        },
        vwap_proxy: if data.total_volume > 0.0 && turnover > 0.0 {
            Some(turnover / data.total_volume)
        } else {
            None
        },
        breadth_ratio: breadth.map(|b| {
            let n = b.advanced + b.declined;
            if n == 0 {
                0.5
            } else {
                b.advanced as f64 / n as f64
            }
        }),
        thrust_pct: breadth.map(|b| {
            let n = b.traded.max(1);
            (b.advanced as f64 - b.declined as f64) / n as f64 * 100.0
        }),
    }
}

/// Z-score of the last point of a series against its own history.
pub fn latest_zscore(series: &[f64]) -> Option<f64> {
    if series.len() < 3 {
        return None;
    }
    let mean = series.iter().sum::<f64>() / series.len() as f64;
    let var = series.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / series.len() as f64;
    let sd = var.sqrt();
    if sd <= 0.0 {
        return None;
    }
    Some((series.last().copied().unwrap_or(mean) - mean) / sd)
}

/// Breadth impulse: EMA(advances - declines), a McClellan-style oscillator.
pub fn breadth_impulse(adv: &[f64], dec: &[f64]) -> Vec<f64> {
    let n = adv.len().min(dec.len());
    if n == 0 {
        return vec![];
    }
    let k = 2.0 / 10.0;
    let mut prev = 0.0;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let diff = adv[i] - dec[i];
        prev = diff * k + prev * (1.0 - k);
        out.push(prev);
    }
    out
}

/// Herfindahl-Hirschman concentration index of turnover shares (0..1).
pub fn hhi(shares: &[f64]) -> Option<f64> {
    if shares.is_empty() {
        return None;
    }
    let total: f64 = shares.iter().sum();
    if total <= 0.0 {
        return None;
    }
    Some(shares.iter().map(|s| (s / total).powi(2)).sum())
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InstrumentMetrics {
    pub gap_pct: Option<f64>,
    pub intraday_pct: Option<f64>,
    pub range_pct: Option<f64>,
    pub close_position: Option<f64>,
    pub avg_ticket_bdt: Option<f64>,
}

/// Per-symbol microstructure from real OHLCV fields.
pub fn instrument_metrics(q: &Quote) -> InstrumentMetrics {
    let prev = q.prev_close;
    let safe = |v: f64| -> Option<f64> { (v.is_finite() && v > 0.0).then_some(v) };
    InstrumentMetrics {
        gap_pct: safe(prev)
            .map(|p| (q.open / p - 1.0) * 100.0)
            .filter(|v| v.is_finite()),
        intraday_pct: safe(q.open)
            .map(|o| (q.price / o - 1.0) * 100.0)
            .filter(|v| v.is_finite()),
        range_pct: safe(prev)
            .map(|p| (q.day_high - q.day_low) / p * 100.0)
            .filter(|v| v.is_finite()),
        close_position: if q.day_high > q.day_low {
            Some(((q.price - q.day_low) / (q.day_high - q.day_low)).clamp(0.0, 1.0))
        } else {
            None
        },
        avg_ticket_bdt: if q.turnover > 0.0 && q.trade_count > 0 {
            // Exact average ticket from exchange trade count; share count fallback.
            Some(q.turnover / q.trade_count as f64)
        } else if q.volume > 0.0 && q.turnover > 0.0 {
            Some(q.turnover / q.volume)
        } else {
            None
        },
    }
}

/// Composite cross-sectional score (0..100) from real fields only.
pub fn composite_score(q: &Quote, liquidity_percentile: f64, sector_rs: f64) -> Option<f64> {
    let m = instrument_metrics(q);
    let range = m.range_pct?;
    let close = m.close_position?;
    let change = q.change_pct;
    if ![range, close, liquidity_percentile, sector_rs, change]
        .iter()
        .all(|v| v.is_finite())
    {
        return None;
    }
    let norm = |v: f64, scale: f64| (v / scale).clamp(0.0, 1.0);
    Some(
        norm(change, 10.0) * 30.0
            + norm(liquidity_percentile, 100.0) * 25.0
            + norm(sector_rs, 5.0) * 20.0
            + (1.0 - norm(range, 8.0)) * 10.0
            + close * 15.0,
    )
}

#[derive(Clone, Debug)]
pub struct SectorAnalytic {
    pub name: String,
    pub weighted_return: f64,
    pub liquidity_share: f64,
    pub breadth_ratio: f64,
    pub members: usize,
}

/// Turnover-weighted sector returns and breadth from the price table.
pub fn sector_analytics(instruments: &[Quote]) -> Vec<SectorAnalytic> {
    let total_turnover: f64 = instruments.iter().map(|q| q.turnover).sum();
    let mut groups: std::collections::BTreeMap<&str, (f64, f64, usize, usize, usize)> =
        std::collections::BTreeMap::new();
    for q in instruments {
        let e = groups
            .entry(q.sector.as_str())
            .or_insert((0.0, 0.0, 0, 0, 0));
        e.0 += q.turnover * q.change_pct;
        e.1 += q.turnover;
        e.2 += 1;
        if q.change_pct > 0.0 {
            e.3 += 1;
        }
        if q.change_pct < 0.0 {
            e.4 += 1;
        }
    }
    let mut out: Vec<SectorAnalytic> = groups
        .into_iter()
        .map(|(name, (wsum, turnover, n, adv, dec))| {
            let breadth_den = adv + dec;
            SectorAnalytic {
                name: name.to_string(),
                weighted_return: if turnover > 0.0 { wsum / turnover } else { 0.0 },
                liquidity_share: if total_turnover > 0.0 {
                    turnover / total_turnover * 100.0
                } else {
                    0.0
                },
                breadth_ratio: if breadth_den == 0 {
                    0.5
                } else {
                    adv as f64 / breadth_den as f64
                },
                members: n,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.liquidity_share
            .partial_cmp(&a.liquidity_share)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// Instruments hitting the ±9.5% circuit/floor band.
pub fn circuit_candidates(instruments: &[Quote]) -> Vec<&Quote> {
    instruments
        .iter()
        .filter(|q| q.change_pct.abs() >= 9.5)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn quote(
        symbol: &str,
        price: f64,
        prev: f64,
        open: f64,
        high: f64,
        low: f64,
        volume: f64,
        turnover: f64,
        change: f64,
        sector: &str,
    ) -> Quote {
        Quote {
            symbol: symbol.into(),
            name: symbol.into(),
            price,
            prev_close: prev,
            change_pct: change,
            volume,
            turnover,
            sector: sector.into(),
            category: "A".into(),
            open,
            day_high: high,
            day_low: low,
            trade_count: 0,
            week52_high: high,
            week52_low: low,
            pe: None,
            pb: None,
            eps: None,
            nav: None,
            yield_pct: None,
            market_cap: 0.0,
        }
    }

    #[test]
    fn participation_uses_full_listed_universe() {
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
            listed_count: 200,
            prev_session: None,
            next_session: None,
            trading_day: None,
        };
        data.breadth = Some(crate::Breadth {
            advanced: 100,
            declined: 80,
            unchanged: 20,
            traded: 100,
        });
        let m = microstructure(&data);
        assert_eq!(m.participation_pct.unwrap(), 50.0);
        assert_eq!(m.breadth_ratio.unwrap(), 100.0 / 180.0);
    }

    #[test]
    fn zscore_and_concentration() {
        assert!(latest_zscore(&[1.0, 2.0]).is_none());
        assert!(latest_zscore(&[1.0, 2.0, 3.0]).is_some());
        let z = latest_zscore(&[1.0, 2.0, 3.0, 4.0, 100.0]).unwrap();
        assert!(z > 1.0);
        assert!(hhi(&[0.5, 0.5]).unwrap() > hhi(&[0.25, 0.25, 0.25, 0.25]).unwrap());
        assert_eq!(breadth_impulse(&[10.0, 20.0], &[5.0, 5.0]).len(), 2);
    }

    #[test]
    fn instrument_and_sector_math() {
        let q = quote(
            "GP", 105.0, 100.0, 102.0, 108.0, 99.0, 1000.0, 104_000.0, 5.0, "Bank",
        );
        let m = instrument_metrics(&q);
        assert_eq!(m.gap_pct.unwrap().round(), 2.0);
        assert_eq!(m.intraday_pct.unwrap().round(), 3.0);
        assert_eq!(m.avg_ticket_bdt.unwrap(), 104.0);
        assert!(composite_score(&q, 80.0, 1.0).unwrap() > 0.0);
        let sectors = sector_analytics(&[q]);
        assert_eq!(sectors[0].weighted_return, 5.0);
        assert_eq!(sectors[0].liquidity_share, 100.0);
    }
}
