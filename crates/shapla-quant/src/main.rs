//! JSON engine for the `bdquant` Python library.
//!
//! Reads one request object from stdin and writes one response object to
//! stdout. Every computation delegates to a tested `shapla-core` function, so
//! Python and the Rust TUI cannot diverge.

use serde::Deserialize;
use serde_json::{json, Value};
use shapla_core::{backtest, paper, research_report, risk, signals, validation, IndexQuote};
use std::io::{self, Read, Write};

#[derive(Deserialize)]
struct OrderJson {
    date: String,
    symbol: String,
    category: String,
    side: String,
    quantity: f64,
    execution_price: f64,
    day_change_pct: f64,
    avg_daily_value: f64,
}

#[derive(Deserialize)]
struct IndexJson {
    symbol: String,
    name: String,
    history: Vec<f64>,
    #[serde(default)]
    history_dates: Vec<String>,
}

#[derive(Deserialize)]
struct PaperRequest {
    date: String,
    #[serde(default)]
    data_as_of: String,
    generated_at: String,
    regime: String,
    #[serde(default)]
    signals: Vec<paper::PaperSignal>,
    #[serde(default)]
    prev_hash: String,
}

#[derive(Deserialize, Default)]
struct Request {
    op: String,
    #[serde(default)]
    returns: Vec<f64>,
    #[serde(default)]
    benchmark: Vec<f64>,
    #[serde(default)]
    prices: Vec<f64>,
    #[serde(default)]
    indices: Vec<IndexJson>,
    #[serde(default)]
    orders: Vec<OrderJson>,
    #[serde(default)]
    signals: Vec<f64>,
    #[serde(default)]
    forward_returns: Vec<f64>,
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    initial_cash: Option<f64>,
    #[serde(default)]
    ledger: Vec<Value>,
    #[serde(default)]
    paper: Option<PaperRequest>,
    #[serde(default)]
    params: Params,
}

#[derive(Deserialize)]
struct Params {
    #[serde(default = "default_periods")]
    periods_per_year: f64,
    #[serde(default = "default_lookback")]
    lookback: usize,
    #[serde(default)]
    skip: usize,
    #[serde(default = "default_horizon")]
    horizon: usize,
    #[serde(default = "default_trials")]
    trials: usize,
    #[serde(default = "default_boot")]
    bootstrap: usize,
    #[serde(default)]
    seed: u64,
    #[serde(default = "default_confidence")]
    confidence: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            periods_per_year: 252.0,
            lookback: 5,
            skip: 0,
            horizon: 5,
            trials: 1,
            bootstrap: 1000,
            seed: 7,
            confidence: 0.95,
        }
    }
}

fn default_periods() -> f64 {
    252.0
}
fn default_lookback() -> usize {
    5
}
fn default_horizon() -> usize {
    5
}
fn default_trials() -> usize {
    1
}
fn default_boot() -> usize {
    1000
}
fn default_confidence() -> f64 {
    0.95
}

fn moments(r: &[f64]) -> (f64, f64) {
    risk::higher_moments(r).unwrap_or((0.0, 0.0))
}

fn handle(req: Request) -> Result<Value, String> {
    match req.op.as_str() {
        "version" => Ok(json!({
            "engine": "shapla-quant",
            "version": env!("CARGO_PKG_VERSION"),
            "schema": 2,
            "verified_regimes": backtest::verified(),
        })),

        "frictions" => {
            let r = req
                .date
                .as_deref()
                .and_then(backtest::regime_for)
                .or_else(backtest::latest_regime)
                .ok_or("no regime available")?;
            let f = shapla_core::analytics::Friction::from_regime(r);
            Ok(json!({
                "regime": r.id,
                "start": r.start,
                "end": r.end,
                "verified": backtest::verified(),
                "verified_on": backtest::verified_on_label(),
                "sources": r.sources,
                "commission_buy_pct": r.commission_buy_pct,
                "commission_sell_pct": r.commission_sell_pct,
                "exchange_fee_pct": r.exchange_fee_pct,
                "cdbl_fee_pct": r.cdbl_fee_pct,
                "ait_buy_pct": r.ait_buy_pct,
                "ait_sell_pct": r.ait_sell_pct,
                "ipf_pct": r.ipf_pct,
                "all_in_buy_pct": f.buy_cost_pct(),
                "all_in_sell_pct": f.sell_cost_pct(),
                "circuit_bands": backtest::circuit_summary(),
                "settlement_days": r.settlement_days,
                "settlement_days_z": r.settlement_days_z,
                "capital_gains_tax_pct": r.cgt_rate_pct,
                "capital_gains_exemption_bdt": r.cgt_exemption_bdt,
            }))
        }

        "risk" => {
            let r = &req.returns;
            let (skew, kurt) = moments(r);
            let bench = if req.benchmark.is_empty() {
                None
            } else {
                risk::beta_and_corr(r, &req.benchmark)
            };
            Ok(json!({
                "observations": r.len(),
                "sharpe": risk::sharpe(r, 0.0, req.params.periods_per_year),
                "sortino": risk::sortino(r, 0.0, req.params.periods_per_year),
                "stdev": risk::stdev(r),
                "max_drawdown": risk::max_drawdown(r).map(|(d, n)| json!({"pct": d, "sessions": n})),
                "var_95": risk::value_at_risk(r, req.params.confidence),
                "expected_shortfall": risk::expected_shortfall(r, req.params.confidence),
                "skewness": skew,
                "excess_kurtosis": kurt,
                "beta": bench.map(|b| b.0),
                "correlation": bench.map(|b| b.1),
            }))
        }

        "signals" => {
            let r = &req.returns;
            let ic = if req.signals.is_empty() {
                None
            } else {
                signals::information_coefficient(&req.signals, &req.forward_returns)
            };
            Ok(json!({
                "momentum": signals::momentum(&req.prices, req.params.lookback, req.params.skip),
                "short_term_reversal": signals::short_term_reversal(r, req.params.lookback),
                "low_volatility": signals::low_volatility(r, req.params.lookback, req.params.periods_per_year),
                "information_coefficient": ic,
                "ranks": signals::ranks(&req.signals),
                "zscores": signals::cross_sectional_zscores(&req.signals),
            }))
        }

        "validate" => {
            let r = &req.returns;
            let (skew, kurt) = moments(r);
            let sr = risk::sharpe(r, 0.0, 1.0);
            Ok(json!({
                "observations": r.len(),
                "walk_forward": validation::walk_forward(
                    r.len(),
                    req.params.lookback,
                    req.params.horizon,
                    req.params.horizon,
                    3,
                ).into_iter().map(|f| json!({
                    "train_start": f.train_start,
                    "train_end": f.train_end,
                    "test_start": f.test_start,
                    "test_end": f.test_end,
                })).collect::<Vec<_>>(),
                "bootstrap_ci": validation::bootstrap_ci(
                    r, req.params.bootstrap, req.params.seed, req.params.confidence,
                ).map(|(a, b)| json!({"lower": a, "upper": b})),
                "deflated_sharpe": sr.and_then(|s| risk::deflated_sharpe_ratio(
                    s, req.params.trials, skew, kurt, r.len(),
                )),
                "cost_sensitivity": validation::cost_sensitivity(
                    r, 0.001, &[1.0, 2.0, 4.0],
                ).into_iter().map(|(m, v)| json!({"multiplier": m, "mean_return": v})).collect::<Vec<_>>(),
            }))
        }

        "backtest" => {
            let mut p = backtest::PortfolioState::new(req.initial_cash.unwrap_or(1_000_000.0));
            let mut fills = Vec::new();
            for o in &req.orders {
                let side = match o.side.to_ascii_lowercase().as_str() {
                    "buy" => backtest::Side::Buy,
                    "sell" => backtest::Side::Sell,
                    other => return Err(format!("unknown side: {}", other)),
                };
                let order = backtest::OrderRequest {
                    date: o.date.clone(),
                    symbol: o.symbol.clone(),
                    category: o.category.clone(),
                    side,
                    quantity: o.quantity,
                    execution_price: o.execution_price,
                    day_change_pct: o.day_change_pct,
                    avg_daily_value: o.avg_daily_value,
                };
                p.settle(&o.date);
                match p.execute(&order) {
                    Some(f) => fills.push(json!({
                        "reason": format!("{:?}", f.reason),
                        "quantity": f.quantity,
                        "price": f.price,
                        "cash_delta": f.cash_delta,
                    })),
                    None => return Err(format!("no regime for date {}", o.date)),
                }
                let mut prices = std::collections::BTreeMap::new();
                prices.insert(o.symbol.clone(), o.execution_price);
                p.mark(&prices);
            }
            Ok(json!({
                "fills": fills,
                "cash": p.cash,
                "settled_cash": p.settled_cash,
                "positions": p.positions,
                "equity_curve": p.equity_curve,
            }))
        }

        "seal" => {
            let p = req.paper.ok_or("missing paper record")?;
            let prev = if p.prev_hash.is_empty() {
                paper::GENESIS.to_string()
            } else {
                p.prev_hash
            };
            let day = paper::sealed_day(
                p.date,
                p.data_as_of,
                p.generated_at,
                p.regime,
                p.signals,
                prev,
            );
            Ok(serde_json::to_value(day).map_err(|e| e.to_string())?)
        }

        "reconcile" => {
            let days: Vec<paper::PaperDay> = req
                .ledger
                .into_iter()
                .map(serde_json::from_value::<paper::PaperDay>)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("invalid ledger record: {}", e))?;
            Ok(json!({ "intact": paper::verify_chain(&days), "records": days.len() }))
        }

        "report" => {
            let mut indices: Vec<IndexQuote> = Vec::new();
            for i in &req.indices {
                let value = i.history.last().copied().unwrap_or(0.0);
                indices.push(IndexQuote {
                    symbol: i.symbol.clone(),
                    name: i.name.clone(),
                    value,
                    change_pct: 0.0,
                    turnover: 0.0,
                    history: i.history.clone(),
                    history_dates: i.history_dates.clone(),
                    source: "bdquant payload".into(),
                });
            }
            Ok(json!({ "markdown": research_report::generate(&indices) }))
        }

        other => Err(format!("unknown op: {}", other)),
    }
}

fn main() {
    let mut input = String::new();
    if let Err(e) = io::stdin().read_to_string(&mut input) {
        eprintln!("{}", e);
        std::process::exit(1);
    }
    let result = serde_json::from_str::<Request>(&input)
        .map_err(|e| format!("invalid request: {}", e))
        .and_then(handle);
    let (value, code) = match result {
        Ok(v) => (v, 0),
        Err(e) => (json!({ "error": e }), 1),
    };
    println!("{}", value);
    let _ = io::stdout().flush();
    if code != 0 {
        std::process::exit(code);
    }
}
