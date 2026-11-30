//! Automated data-quality checks. Every check is pure and unit-tested.
//!
//! A failed check never repairs the data — it flags it, so a backtest can be
//! discarded rather than quietly trained on impossible observations.

use shapla_core::{backtest::Regime, Candle, Quote};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IssueKind {
    NonPositivePrice,
    NegativeVolume,
    NegativeTurnover,
    HighBelowLow,
    CloseOutsideRange,
    ImpossibleMove,
    InvertedYearRange,
    BadTimestamp,
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub kind: IssueKind,
    pub symbol: String,
    pub detail: String,
}

impl Issue {
    fn new(kind: IssueKind, symbol: &str, detail: impl Into<String>) -> Self {
        Self {
            kind,
            symbol: symbol.to_string(),
            detail: detail.into(),
        }
    }
}

/// Check quotes from a single exchange snapshot. Circuit limits come from the
/// dated rule regime (price-tiered and side-dependent), never a constant.
pub fn check_quotes(quotes: &[Quote], regime: Option<&Regime>) -> Vec<Issue> {
    let mut out = Vec::new();
    for q in quotes {
        if !q.price.is_finite() || q.price <= 0.0 {
            out.push(Issue::new(
                IssueKind::NonPositivePrice,
                &q.symbol,
                format!("ltp={}", q.price),
            ));
        }
        if q.volume < 0.0 || !q.volume.is_finite() {
            out.push(Issue::new(
                IssueKind::NegativeVolume,
                &q.symbol,
                format!("volume={}", q.volume),
            ));
        }
        if q.turnover < 0.0 || !q.turnover.is_finite() {
            out.push(Issue::new(
                IssueKind::NegativeTurnover,
                &q.symbol,
                format!("turnover={}", q.turnover),
            ));
        }
        if q.day_high > 0.0 && q.day_low > 0.0 && q.day_high < q.day_low {
            out.push(Issue::new(
                IssueKind::HighBelowLow,
                &q.symbol,
                format!("{}/{}", q.day_high, q.day_low),
            ));
        }
        if q.day_high > 0.0
            && q.day_low > 0.0
            && (q.price > q.day_high * 1.0001 || q.price < q.day_low * 0.9999)
        {
            out.push(Issue::new(
                IssueKind::CloseOutsideRange,
                &q.symbol,
                format!("ltp={} range={}..{}", q.price, q.day_low, q.day_high),
            ));
        }
        if let Some(r) = regime {
            if let Some(limit) =
                shapla_core::backtest::circuit_limit(q.price, q.change_pct < 0.0, r)
            {
                if q.change_pct.abs() > limit + 0.01 {
                    out.push(Issue::new(
                        IssueKind::ImpossibleMove,
                        &q.symbol,
                        format!("{:.2}% vs limit {:.2}%", q.change_pct, limit),
                    ));
                }
            }
        }
        if q.week52_high > 0.0 && q.week52_low > 0.0 && q.week52_high < q.week52_low {
            out.push(Issue::new(
                IssueKind::InvertedYearRange,
                &q.symbol,
                format!("{}/{}", q.week52_high, q.week52_low),
            ));
        }
    }
    out
}

/// Check a historical candle series for structural errors.
pub fn check_candles(symbol: &str, candles: &[Candle]) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut prev_t = i64::MIN;
    for c in candles {
        if c.high < c.low {
            out.push(Issue::new(
                IssueKind::HighBelowLow,
                symbol,
                format!("t={} {}/{}", c.t, c.high, c.low),
            ));
        }
        if c.high > 0.0 && c.low > 0.0 && (c.close > c.high || c.close < c.low) {
            out.push(Issue::new(
                IssueKind::CloseOutsideRange,
                symbol,
                format!("t={} close={}", c.t, c.close),
            ));
        }
        if c.volume < 0.0 || !c.volume.is_finite() {
            out.push(Issue::new(
                IssueKind::NegativeVolume,
                symbol,
                format!("t={} volume={}", c.t, c.volume),
            ));
        }
        if c.t <= prev_t {
            out.push(Issue::new(
                IssueKind::BadTimestamp,
                symbol,
                format!("t={} follows {}", c.t, prev_t),
            ));
        }
        prev_t = c.t;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quote() -> Quote {
        Quote {
            symbol: "GP".into(),
            name: "GP".into(),
            price: 100.0,
            prev_close: 99.0,
            open: 99.0,
            day_high: 101.0,
            day_low: 98.0,
            trade_count: 10,
            change_pct: 1.0,
            volume: 1000.0,
            turnover: 100_000.0,
            sector: "Bank".into(),
            category: "A".into(),
            week52_high: 150.0,
            week52_low: 60.0,
            pe: None,
            pb: None,
            eps: None,
            nav: None,
            yield_pct: None,
            market_cap: 0.0,
        }
    }

    #[test]
    fn clean_quote_has_no_issues() {
        let r = shapla_core::backtest::latest_regime();
        assert!(check_quotes(&[quote()], r).is_empty());
    }

    #[test]
    fn detects_impossible_values() {
        let mut q = quote();
        q.price = 100.0;
        q.volume = -5.0;
        q.day_high = 90.0;
        q.change_pct = 25.0;
        let issues = check_quotes(&[q], shapla_core::backtest::latest_regime());
        let kinds: Vec<IssueKind> = issues.iter().map(|i| i.kind.clone()).collect();
        assert!(kinds.contains(&IssueKind::NegativeVolume));
        assert!(kinds.contains(&IssueKind::HighBelowLow));
        assert!(kinds.contains(&IssueKind::ImpossibleMove));
        let mut bad = quote();
        bad.price = -1.0;
        assert!(check_quotes(&[bad], shapla_core::backtest::latest_regime())
            .iter()
            .any(|i| i.kind == IssueKind::NonPositivePrice));
    }

    #[test]
    fn detects_bad_candle_sequence() {
        let c = |t, o, h, l, cl, v| Candle {
            t,
            open: o,
            high: h,
            low: l,
            close: cl,
            volume: v,
        };
        let candles = vec![
            c(1, 10.0, 12.0, 9.0, 11.0, 100.0),
            c(1, 11.0, 8.0, 9.0, 7.0, -1.0),
        ];
        let issues = check_candles("GP", &candles);
        assert!(issues.iter().any(|i| i.kind == IssueKind::BadTimestamp));
        assert!(issues.iter().any(|i| i.kind == IssueKind::HighBelowLow));
        assert!(issues.iter().any(|i| i.kind == IssueKind::NegativeVolume));
    }
}
