//! Bangladesh-specific backtest friction engine.
//!
//! All regulatory values are VERIFIED and dated in `config/regimes.yaml`, with
//! primary-source IDs attached to every regime. No fee or price limit is
//! hardcoded in the trading logic. See `docs/REGIME_SOURCES.md`.

use chrono::Datelike;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const REGIME_FILE: &str = include_str!("../../../config/regimes.yaml");

/// One price band of the BSEC/DSE tiered circuit breaker.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct CircuitBand {
    pub max_price: f64,
    pub pct: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Regime {
    pub id: String,
    pub start: String,
    pub end: Option<String>,
    /// Standard retail brokerage, both sides.
    pub commission_buy_pct: f64,
    pub commission_sell_pct: f64,
    /// DSE Clearing & Settlement transaction charge ("laga"), both sides.
    pub exchange_fee_pct: f64,
    /// CDBL depository transaction fee, both sides.
    pub cdbl_fee_pct: f64,
    /// Investor Protection Fund contribution, both sides.
    pub ipf_pct: f64,
    /// Advance income tax collected by the exchange, per side.
    pub ait_buy_pct: f64,
    pub ait_sell_pct: f64,
    /// Annual capital-gains tax rate above the exemption (not a per-trade cost).
    pub cgt_rate_pct: f64,
    pub cgt_exemption_bdt: f64,
    /// Temporary flat downward limit, when in force; otherwise tiered.
    pub circuit_lower_override_pct: Option<f64>,
    pub settlement_days: u32,
    /// Z-category contracts settle on T+3; all others on T+2.
    pub settlement_days_z: u32,
    /// Research capacity assumption — NOT a regulator limit.
    pub max_participation_pct: f64,
    /// Retail short selling is unavailable in practice; policy, not a fee.
    pub short_allowed: bool,
    /// Research policy: Z names are excluded (T+3, no margin, no netting).
    pub excluded_categories: Vec<String>,
    pub sources: Vec<String>,
    pub source_note: String,
}

#[derive(Debug, Deserialize)]
struct RegimeFile {
    verified: Option<bool>,
    verified_on: Option<String>,
    circuit_bands: Vec<CircuitBand>,
    sources: Option<Vec<SourceRef>>,
    regimes: Vec<Regime>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SourceRef {
    pub id: String,
    pub title: String,
    pub url: String,
}

static FILE: OnceLock<RegimeFile> = OnceLock::new();

fn file() -> &'static RegimeFile {
    FILE.get_or_init(|| {
        serde_yaml::from_str(REGIME_FILE).unwrap_or(RegimeFile {
            verified: Some(false),
            verified_on: None,
            circuit_bands: vec![],
            sources: None,
            regimes: vec![],
        })
    })
}

/// Source catalogue attached to the verified rule file.
pub fn sources() -> &'static [SourceRef] {
    static S: OnceLock<Vec<SourceRef>> = OnceLock::new();
    S.get_or_init(|| file().sources.clone().unwrap_or_default())
}

/// Whether the embedded rule file is marked verified.
pub fn verified() -> bool {
    file().verified.unwrap_or(false)
}

/// Date on which the embedded rule values were verified.
pub fn verified_on_label() -> &'static str {
    file().verified_on.as_deref().unwrap_or("unknown")
}

/// Human-readable tiered circuit schedule (upper limits).
pub fn circuit_summary() -> String {
    file()
        .circuit_bands
        .iter()
        .map(|b| format!("{:.2}", b.pct))
        .collect::<Vec<_>>()
        .join(" / ")
        + "%"
}

pub fn regimes() -> &'static [Regime] {
    &file().regimes
}

/// The most recent configured regime (used for UI status, not execution).
pub fn latest_regime() -> Option<&'static Regime> {
    regimes().last()
}

/// Select the rule regime effective on an ISO date.
pub fn regime_for(date: &str) -> Option<&'static Regime> {
    regimes().iter().find(|r| {
        date >= r.start.as_str() && r.end.as_ref().map(|e| date <= e.as_str()).unwrap_or(true)
    })
}

/// Tiered circuit percentage applicable to a reference price.
pub fn circuit_band_pct(price: f64) -> Option<f64> {
    if !price.is_finite() || price <= 0.0 {
        return None;
    }
    file()
        .circuit_bands
        .iter()
        .find(|b| price <= b.max_price)
        .map(|b| b.pct)
}

/// Effective price-limit percentage for a side on a given regime.
/// The 2024 temporary rule applied a flat 3% downward limit while the upper
/// limit kept the tiered schedule.
pub fn circuit_limit(price: f64, is_sell: bool, regime: &Regime) -> Option<f64> {
    let tiered = circuit_band_pct(price)?;
    if is_sell {
        Some(regime.circuit_lower_override_pct.unwrap_or(tiered))
    } else {
        Some(tiered)
    }
}

/// All-in cost percentage on one side of a trade, from the dated regime.
pub fn side_cost_pct(side: Side, regime: &Regime) -> f64 {
    match side {
        Side::Buy => {
            regime.commission_buy_pct
                + regime.exchange_fee_pct
                + regime.cdbl_fee_pct
                + regime.ait_buy_pct
                + regime.ipf_pct
        }
        Side::Sell => {
            regime.commission_sell_pct
                + regime.exchange_fee_pct
                + regime.cdbl_fee_pct
                + regime.ait_sell_pct
                + regime.ipf_pct
        }
    }
}

/// Settlement cycle for a category: T+3 for Z, T+2 for all others.
pub fn settlement_days(category: &str, regime: &Regime) -> u32 {
    if category.eq_ignore_ascii_case("Z") {
        regime.settlement_days_z
    } else {
        regime.settlement_days
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillReason {
    Filled,
    Partial,
    CircuitLocked,
    LiquidityCap,
    InsufficientSettledCash,
    ShortNotAllowed,
    CategoryExcluded,
}

#[derive(Clone, Debug)]
pub struct OrderRequest {
    pub date: String,
    pub symbol: String,
    pub category: String,
    pub side: Side,
    pub quantity: f64,
    /// Next-day execution price (never the signal-day close).
    pub execution_price: f64,
    pub day_change_pct: f64,
    pub avg_daily_value: f64,
}

#[derive(Clone, Debug)]
pub struct Fill {
    pub reason: FillReason,
    pub quantity: f64,
    pub price: f64,
    pub cash_delta: f64,
}

#[derive(Clone, Debug)]
pub struct PortfolioState {
    pub cash: f64,
    pub settled_cash: f64,
    pub positions: BTreeMap<String, f64>,
    pending: Vec<(String, f64)>,
    pub equity_curve: Vec<f64>,
}

impl PortfolioState {
    pub fn new(initial_cash: f64) -> Self {
        Self {
            cash: initial_cash,
            settled_cash: initial_cash,
            positions: BTreeMap::new(),
            pending: vec![],
            equity_curve: vec![initial_cash],
        }
    }

    /// Move matured sale proceeds into settled cash at the start of a day.
    pub fn settle(&mut self, date: &str) {
        let mut matured = 0.0;
        self.pending.retain(|(due, amount)| {
            if due.as_str() <= date {
                matured += *amount;
                false
            } else {
                true
            }
        });
        self.settled_cash += matured;
    }

    pub fn mark(&mut self, prices: &BTreeMap<String, f64>) {
        let value: f64 = self.cash
            + self
                .positions
                .iter()
                .map(|(s, q)| q * prices.get(s).copied().unwrap_or(0.0))
                .sum::<f64>();
        self.equity_curve.push(value);
    }

    /// Execute one order under the regime effective on the order date.
    pub fn execute(&mut self, order: &OrderRequest) -> Option<Fill> {
        let regime = regime_for(&order.date)?;
        if regime
            .excluded_categories
            .iter()
            .any(|c| c == &order.category)
        {
            return Some(Fill {
                reason: FillReason::CategoryExcluded,
                quantity: 0.0,
                price: 0.0,
                cash_delta: 0.0,
            });
        }
        if order.side == Side::Sell
            && !regime.short_allowed
            && self.positions.get(&order.symbol).copied().unwrap_or(0.0) < order.quantity
        {
            return Some(Fill {
                reason: FillReason::ShortNotAllowed,
                quantity: 0.0,
                price: 0.0,
                cash_delta: 0.0,
            });
        }
        let limit = circuit_limit(order.execution_price, order.side == Side::Sell, regime)
            .unwrap_or(f64::INFINITY);
        if order.day_change_pct.abs() >= limit {
            return Some(Fill {
                reason: FillReason::CircuitLocked,
                quantity: 0.0,
                price: 0.0,
                cash_delta: 0.0,
            });
        }
        let order_value = order.quantity * order.execution_price;
        let cap = regime.max_participation_pct / 100.0 * order.avg_daily_value.max(1.0);
        if order_value > cap {
            let allowed = (cap / order.execution_price.max(0.01)).max(0.0);
            if allowed <= 0.0 {
                return Some(Fill {
                    reason: FillReason::LiquidityCap,
                    quantity: 0.0,
                    price: 0.0,
                    cash_delta: 0.0,
                });
            }
            return self.execute_at(order, allowed, regime, FillReason::Partial);
        }
        self.execute_at(order, order.quantity, regime, FillReason::Filled)
    }

    fn execute_at(
        &mut self,
        order: &OrderRequest,
        qty: f64,
        regime: &Regime,
        reason: FillReason,
    ) -> Option<Fill> {
        let impact = (qty * order.execution_price / order.avg_daily_value.max(1.0)).min(1.0) * 0.01;
        let price = if order.side == Side::Buy {
            order.execution_price * (1.0 + impact)
        } else {
            order.execution_price * (1.0 - impact)
        };
        let notional = qty * price;
        match order.side {
            Side::Buy => {
                // All-in buy cost: brokerage + exchange + CDBL + AIT + IPF.
                let cost = notional * (1.0 + side_cost_pct(Side::Buy, regime) / 100.0);
                if cost > self.settled_cash {
                    return Some(Fill {
                        reason: FillReason::InsufficientSettledCash,
                        quantity: 0.0,
                        price: 0.0,
                        cash_delta: 0.0,
                    });
                }
                self.settled_cash -= cost;
                self.cash -= cost;
                *self.positions.entry(order.symbol.clone()).or_insert(0.0) += qty;
                Some(Fill {
                    reason,
                    quantity: qty,
                    price,
                    cash_delta: -cost,
                })
            }
            Side::Sell => {
                // All-in sell deduction: brokerage + exchange + CDBL + AIT + IPF.
                let proceeds = notional * (1.0 - side_cost_pct(Side::Sell, regime) / 100.0);
                self.cash += proceeds;
                let due = settlement_date(&order.date, settlement_days(&order.category, regime));
                self.pending.push((due, proceeds));
                let entry = self.positions.entry(order.symbol.clone()).or_insert(0.0);
                *entry = (*entry - qty).max(0.0);
                Some(Fill {
                    reason,
                    quantity: qty,
                    price,
                    cash_delta: proceeds,
                })
            }
        }
    }
}

/// Approximate settlement date by adding trading days (weekends skipped).
pub fn settlement_date(date: &str, days: u32) -> String {
    let mut d = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .unwrap_or_else(|_| chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    let mut added = 0;
    while added < days {
        d = d.succ_opt().unwrap_or(d);
        if d.weekday().num_days_from_monday() < 5 {
            added += 1;
        }
    }
    d.format("%Y-%m-%d").to_string()
}

/// Result of the engine's deterministic self-check.
#[derive(Clone, Copy, Debug)]
pub struct SelfTest {
    pub expected_net_return: f64,
    pub actual_net_return: f64,
    pub passed: bool,
}

/// Verify the engine against a hand-computed buy-and-hold result.
///
/// This is a UNIT TEST FIXTURE, not market data. It exists so a backtest that
/// disagrees with arithmetic is caught before any research is trusted.
pub fn engine_self_test() -> SelfTest {
    let initial = 100_000.0;
    let mut p = PortfolioState::new(initial);
    let common = OrderRequest {
        date: "2026-11-30".into(),
        symbol: "TEST".into(),
        category: "A".into(),
        side: Side::Buy,
        quantity: 100.0,
        execution_price: 100.0,
        day_change_pct: 0.0,
        avg_daily_value: 1_000_000_000_000_000.0,
    };
    let r = latest_regime();
    let buy = p.execute(&common).expect("a regime");
    let mut sell = common;
    sell.side = Side::Sell;
    sell.execution_price = 110.0;
    let sold = p.execute(&sell).expect("sell");
    p.mark(&{
        let mut m = BTreeMap::new();
        m.insert("TEST".to_string(), 110.0);
        m
    });

    // Analytic net return under the same fee schedule (impact is negligible
    // at this order size and included by using the engine's own fill prices).
    let (buy_factor, sell_factor) = r
        .map(|r| {
            (
                1.0 + side_cost_pct(Side::Buy, r) / 100.0,
                1.0 - side_cost_pct(Side::Sell, r) / 100.0,
            )
        })
        .unwrap_or((1.0, 1.0));
    let expected =
        (110.0 * sell_factor * sold.quantity - 100.0 * buy_factor * buy.quantity) / initial;
    let actual = p.equity_curve.last().copied().unwrap_or(initial) / initial - 1.0;
    SelfTest {
        expected_net_return: expected,
        actual_net_return: actual,
        passed: (expected - actual).abs() < 1e-9,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(side: Side, qty: f64, change: f64) -> OrderRequest {
        OrderRequest {
            date: "2026-11-30".into(),
            symbol: "GP".into(),
            category: "A".into(),
            side,
            quantity: qty,
            execution_price: 100.0,
            day_change_pct: change,
            avg_daily_value: 10_000_000.0,
        }
    }

    #[test]
    fn engine_self_check_matches_arithmetic() {
        let t = engine_self_test();
        assert!(
            t.passed,
            "expected {:.8}, got {:.8}",
            t.expected_net_return, t.actual_net_return
        );
        assert!(t.actual_net_return > 0.0);
    }

    #[test]
    fn regimes_are_verified_and_sourced() {
        assert!(verified(), "the embedded regime file must be verified");
        assert!(sources().len() >= 10);
        assert!(regimes().len() >= 6);
        let r = regime_for("2026-11-30").expect("a regime");
        assert_eq!(r.id, "exchange-set-parameters-2026");
        assert_eq!(r.settlement_days, 2);
        assert_eq!(r.settlement_days_z, 3);
        assert_eq!(r.ait_sell_pct, 0.05);
        assert_eq!(r.commission_sell_pct, 0.50);
        assert_eq!(r.exchange_fee_pct, 0.025);
        assert_eq!(r.cdbl_fee_pct, 0.015);
        assert!(!r.sources.is_empty());
        assert!(regime_for("2024-06-01")
            .unwrap()
            .sources
            .iter()
            .any(|s| s == "SRC-CIRCUIT-2024-04"));
    }

    #[test]
    fn tiered_and_temporary_circuits() {
        assert_eq!(circuit_band_pct(100.0), Some(10.0));
        assert_eq!(circuit_band_pct(300.0), Some(8.75));
        assert_eq!(circuit_band_pct(750.0), Some(7.5));
        assert_eq!(circuit_band_pct(1500.0), Some(6.25));
        assert_eq!(circuit_band_pct(3000.0), Some(5.0));
        assert_eq!(circuit_band_pct(9000.0), Some(3.75));
        let r = latest_regime().unwrap();
        assert_eq!(circuit_limit(100.0, false, r), Some(10.0));
        let temp = regime_for("2024-06-01").unwrap();
        assert_eq!(circuit_limit(100.0, true, temp), Some(3.0));
        assert_eq!(circuit_limit(100.0, false, temp), Some(10.0));
    }

    #[test]
    fn all_in_costs_and_category_settlement() {
        let r = latest_regime().unwrap();
        // 0.50 brokerage + 0.025 exchange + 0.015 CDBL + 0.05 AIT + 0.0001 IPF.
        assert!((side_cost_pct(Side::Buy, r) - 0.5901).abs() < 1e-9);
        assert!((side_cost_pct(Side::Sell, r) - 0.5901).abs() < 1e-9);
        assert_eq!(settlement_days("A", r), 2);
        assert_eq!(settlement_days("Z", r), 3);
    }

    #[test]
    fn circuit_and_liquidity_blocks() {
        let mut p = PortfolioState::new(10_000_000.0);
        let locked = p.execute(&order(Side::Buy, 10.0, 10.0)).unwrap();
        assert_eq!(locked.reason, FillReason::CircuitLocked);
        let capped = p.execute(&order(Side::Buy, 200_000.0, 1.0)).unwrap();
        assert_eq!(capped.reason, FillReason::Partial);
        assert!(capped.quantity > 0.0 && capped.quantity < 200_000.0);
    }

    #[test]
    fn t_plus_2_settlement() {
        let mut p = PortfolioState::new(100_000.0);
        p.execute(&order(Side::Buy, 100.0, 1.0));
        let cash_before_sell = p.cash;
        let settled_before_sell = p.settled_cash;
        let sell = p.execute(&order(Side::Sell, 100.0, 1.0)).unwrap();
        assert_eq!(sell.reason, FillReason::Filled);
        assert!(p.cash > cash_before_sell);
        // Sale proceeds are not yet settled — settled_cash must not change.
        assert_eq!(p.settled_cash, settled_before_sell);
        p.settle("2026-12-01");
        assert_eq!(p.settled_cash, settled_before_sell);
        p.settle("2026-12-02");
        assert!(p.settled_cash > settled_before_sell);
    }
}
