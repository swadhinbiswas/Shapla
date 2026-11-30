//! Decision-grade analytics with honest availability handling.
//!
//! Every function here is deterministic and unit-tested. Inputs that the
//! public DSE feed does not provide are `Option` and return `None` rather than
//! being guessed. The UI must render `None` as "unavailable".

use serde::{Deserialize, Serialize};

/// Bangladesh trading frictions. Values are percentages of trade value,
/// taken from the verified dated regimes in `config/regimes.yaml`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Friction {
    /// Standard retail brokerage, buy side.
    pub buy_commission_pct: f64,
    /// Standard retail brokerage, sell side.
    pub sell_commission_pct: f64,
    /// DSE clearing & settlement transaction charge, both sides.
    pub exchange_fee_pct: f64,
    /// CDBL depository transaction fee, both sides.
    pub cdbl_fee_pct: f64,
    /// Advance income tax collected by the exchange, buy side.
    pub ait_buy_pct: f64,
    /// Advance income tax collected by the exchange, sell side.
    pub ait_sell_pct: f64,
    /// Investor Protection Fund contribution, both sides.
    pub ipf_pct: f64,
}

impl Default for Friction {
    /// FY2025-26 / 2026 verified retail schedule.
    fn default() -> Self {
        Self {
            buy_commission_pct: 0.50,
            sell_commission_pct: 0.50,
            exchange_fee_pct: 0.025,
            cdbl_fee_pct: 0.015,
            ait_buy_pct: 0.05,
            ait_sell_pct: 0.05,
            ipf_pct: 0.0001,
        }
    }
}

impl Friction {
    /// Build the friction schedule from a dated regime.
    pub fn from_regime(r: &crate::backtest::Regime) -> Self {
        Self {
            buy_commission_pct: r.commission_buy_pct,
            sell_commission_pct: r.commission_sell_pct,
            exchange_fee_pct: r.exchange_fee_pct,
            cdbl_fee_pct: r.cdbl_fee_pct,
            ait_buy_pct: r.ait_buy_pct,
            ait_sell_pct: r.ait_sell_pct,
            ipf_pct: r.ipf_pct,
        }
    }

    pub fn buy_cost_pct(self) -> f64 {
        self.buy_commission_pct
            + self.exchange_fee_pct
            + self.cdbl_fee_pct
            + self.ait_buy_pct
            + self.ipf_pct
    }

    pub fn sell_cost_pct(self) -> f64 {
        self.sell_commission_pct
            + self.exchange_fee_pct
            + self.cdbl_fee_pct
            + self.ait_sell_pct
            + self.ipf_pct
    }
}

/// 100 - sponsor/director - government holdings.
pub fn true_free_float_pct(sponsor_director_pct: f64, govt_pct: f64) -> Option<f64> {
    if !sponsor_director_pct.is_finite() || !govt_pct.is_finite() {
        return None;
    }
    let value = 100.0 - sponsor_director_pct - govt_pct;
    (0.0..=100.0).contains(&value).then_some(value)
}

/// Daily turnover as a percentage of the free-float share count.
pub fn float_turnover_ratio(daily_volume: f64, free_float_shares: f64) -> Option<f64> {
    if !daily_volume.is_finite() || !free_float_shares.is_finite() || free_float_shares <= 0.0 {
        return None;
    }
    Some(daily_volume / free_float_shares * 100.0)
}

/// Exit price needed to break even after commissions, CDBL/exchange fees and AIT.
pub fn net_breakeven_price(buy_price: f64, friction: Friction) -> Option<f64> {
    if !buy_price.is_finite() || buy_price <= 0.0 {
        return None;
    }
    let buy_factor = 1.0 + friction.buy_cost_pct() / 100.0;
    let sell_factor = 1.0 - friction.sell_cost_pct() / 100.0;
    if sell_factor <= 0.0 {
        return None;
    }
    Some(buy_price * buy_factor / sell_factor)
}

/// Days needed to exit a position at a maximum participation rate (default 15%).
pub fn days_to_exit(
    position_bdt: f64,
    avg_20d_turnover_bdt: f64,
    participation: f64,
) -> Option<f64> {
    if !position_bdt.is_finite()
        || !avg_20d_turnover_bdt.is_finite()
        || !participation.is_finite()
        || position_bdt < 0.0
        || avg_20d_turnover_bdt <= 0.0
        || !(0.0..=1.0).contains(&participation)
    {
        return None;
    }
    Some(position_bdt / (participation * avg_20d_turnover_bdt))
}

/// Smart Money Accumulation Score, 0..100.
///
/// Components: 3-month institutional+foreign holding delta (40%), 5-day
/// block volume / free float (30%), close vs VWAP strength (15%), and cash
/// conversion NOCFPS/EPS (15%). Every component is optional; a missing one
/// returns `None` so the UI cannot present a partial score as complete.
pub struct SmartMoneyInputs {
    pub inst_foreign_delta_3m_pct: Option<f64>,
    pub block_volume_free_float_5d_pct: Option<f64>,
    pub close_vs_vwap_pct: Option<f64>,
    pub nocfps_eps: Option<f64>,
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

pub fn smart_money_score(input: &SmartMoneyInputs) -> Option<f64> {
    let a = input.inst_foreign_delta_3m_pct?;
    let b = input.block_volume_free_float_5d_pct?;
    let c = input.close_vs_vwap_pct?;
    let d = input.nocfps_eps?;
    if ![a, b, c, d].iter().all(|v| v.is_finite()) {
        return None;
    }
    let score = clamp01(a / 2.0) * 40.0
        + clamp01(b / 5.0) * 30.0
        + clamp01((c + 1.0) / 2.0) * 15.0
        + clamp01(d / 1.5) * 15.0;
    Some(score.clamp(0.0, 100.0))
}

/// Equity risk premium: DS30 earnings yield minus the 364-day T-bill yield.
pub fn erp_spread(ds30_earnings_yield_pct: f64, tbill_364d_yield_pct: f64) -> Option<f64> {
    if !ds30_earnings_yield_pct.is_finite() || !tbill_364d_yield_pct.is_finite() {
        return None;
    }
    Some(ds30_earnings_yield_pct - tbill_364d_yield_pct)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regime {
    RiskOnLiquidityExpansion,
    NeutralSelective,
    DefensiveRateTightening,
}

impl Regime {
    pub fn label(self) -> &'static str {
        match self {
            Regime::RiskOnLiquidityExpansion => "RISK-ON / LIQUIDITY EXPANSION",
            Regime::NeutralSelective => "NEUTRAL / SELECTIVE",
            Regime::DefensiveRateTightening => "DEFENSIVE / RATE TIGHTENING",
        }
    }
}

/// Classify the market from ERP, call money and DSEX breadth ratio.
/// `breadth_ratio` = advances / (advances + declines); 0.5 is balanced.
pub fn classify_regime(
    erp_pct: Option<f64>,
    call_money_pct: Option<f64>,
    breadth_ratio: Option<f64>,
) -> Option<Regime> {
    let erp = erp_pct?;
    let call = call_money_pct?;
    let breadth = breadth_ratio?;
    if ![erp, call, breadth].iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(if erp > 2.0 && call < 9.5 && breadth > 0.55 {
        Regime::RiskOnLiquidityExpansion
    } else if erp < 0.0 || call > 11.0 || breadth < 0.4 {
        Regime::DefensiveRateTightening
    } else {
        Regime::NeutralSelective
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_float_and_turnover() {
        assert_eq!(true_free_float_pct(35.0, 5.0), Some(60.0));
        assert_eq!(true_free_float_pct(98.0, 5.0), None);
        assert_eq!(float_turnover_ratio(1_000.0, 10_000.0), Some(10.0));
        assert_eq!(float_turnover_ratio(1.0, 0.0), None);
    }

    #[test]
    fn breakeven_covers_all_frictions() {
        let exit = net_breakeven_price(100.0, Friction::default()).unwrap();
        assert!(exit > 100.0);
        let f = Friction::default();
        let net = exit * (1.0 - f.sell_cost_pct() / 100.0);
        let cost = 100.0 * (1.0 + f.buy_cost_pct() / 100.0);
        assert!((net - cost).abs() < 1e-9);
        assert_eq!(net_breakeven_price(-1.0, f), None);
    }

    #[test]
    fn liquidity_exit() {
        let days = days_to_exit(1_000_000.0, 10_000_000.0, 0.15).unwrap();
        assert!((days - 0.6667).abs() < 0.001);
        assert_eq!(days_to_exit(1.0, 0.0, 0.15), None);
    }

    #[test]
    fn smart_score_requires_all_inputs() {
        let partial = SmartMoneyInputs {
            inst_foreign_delta_3m_pct: Some(1.0),
            block_volume_free_float_5d_pct: Some(2.0),
            close_vs_vwap_pct: Some(0.5),
            nocfps_eps: None,
        };
        assert_eq!(smart_money_score(&partial), None);
        let full = SmartMoneyInputs {
            nocfps_eps: Some(1.2),
            ..partial
        };
        let score = smart_money_score(&full).unwrap();
        assert!(score > 0.0 && score <= 100.0);
    }

    #[test]
    fn regime_classification() {
        assert_eq!(
            classify_regime(Some(3.0), Some(9.0), Some(0.6)),
            Some(Regime::RiskOnLiquidityExpansion)
        );
        assert_eq!(
            classify_regime(Some(-1.0), Some(11.5), Some(0.3)),
            Some(Regime::DefensiveRateTightening)
        );
        assert_eq!(classify_regime(None, Some(9.0), Some(0.6)), None);
    }
}
