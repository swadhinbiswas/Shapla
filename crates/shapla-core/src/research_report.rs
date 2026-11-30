//! Generated research report from real exchange index history.
//!
//! This module writes no data of its own. It consumes the one-year daily closes
//! provided by the DSE index-history endpoint and computes reproducible
//! descriptive statistics, signal tests and a cost-adjusted benchmark. Where
//! the feed cannot answer a flagship question (e.g. the August 2024 break),
//! the report says so explicitly instead of inventing an answer.

use crate::{analytics::Friction, backtest, risk, signals, validation, IndexQuote};

fn f(v: Option<f64>) -> String {
    v.map(|x| format!("{:.4}", x))
        .unwrap_or_else(|| "n/a".into())
}

fn pct(v: Option<f64>) -> String {
    v.map(|x| format!("{:.2}%", x * 100.0))
        .unwrap_or_else(|| "n/a".into())
}

fn find<'a>(indices: &'a [IndexQuote], code: &str) -> Option<&'a IndexQuote> {
    indices.iter().find(|i| i.symbol == code)
}

/// Spearman IC of a lagged signal against forward returns, plus the number of
/// overlapping observations. `lag` is the lookback in sessions and `skip`
/// removes the most recent sessions from the signal window.
fn signal_study(
    returns: &[f64],
    lookback: usize,
    skip: usize,
    horizon: usize,
) -> (Option<f64>, usize) {
    let start = lookback;
    let end = returns.len().saturating_sub(horizon);
    if end <= start + 5 {
        return (None, 0);
    }
    let mut sig = Vec::new();
    let mut fwd = Vec::new();
    for t in start..end {
        let window = &returns[t - lookback..t - skip];
        let s: f64 = window.iter().sum::<f64>() / window.len() as f64;
        let next = &returns[t..t + horizon];
        let r: f64 = next.iter().sum::<f64>() / next.len() as f64;
        sig.push(s);
        fwd.push(r);
    }
    let ic = signals::information_coefficient(&sig, &fwd);
    (ic, sig.len())
}

/// Non-overlapping forward windows, grouped into blocks. Each block yields one
/// Spearman IC. Bootstrapping these blocks gives an uncertainty estimate that
/// does not treat overlapping daily windows as independent observations.
fn purged_ic_blocks(
    returns: &[f64],
    lookback: usize,
    skip: usize,
    horizon: usize,
    block: usize,
) -> Vec<f64> {
    let step = horizon.max(1);
    let mut pairs: Vec<(f64, f64)> = Vec::new();
    let mut t = lookback;
    while t + horizon <= returns.len() {
        let window = &returns[t - lookback..t - skip];
        let s: f64 = window.iter().sum::<f64>() / window.len() as f64;
        let fwd: f64 = returns[t..t + horizon].iter().sum::<f64>() / horizon as f64;
        pairs.push((s, fwd));
        t += step;
    }
    pairs
        .chunks(block.max(5))
        .filter_map(|chunk| {
            if chunk.len() < 5 {
                return None;
            }
            let a: Vec<f64> = chunk.iter().map(|p| p.0).collect();
            let b: Vec<f64> = chunk.iter().map(|p| p.1).collect();
            signals::information_coefficient(&a, &b)
        })
        .collect()
}

/// Generate a Markdown research report. Every number derives from `indices`.
pub fn generate(indices: &[IndexQuote]) -> String {
    let mut out = String::new();
    let dsex = find(indices, "DSEX");
    let ds30 = find(indices, "DS30");
    let dses = find(indices, "DSES");
    let generated = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    out.push_str("# Bangladesh market research report\n\n");
    out.push_str(&format!("Generated: {}\n\n", generated));
    out.push_str("**Research only — not investment advice.** All figures are computed from the DSE public index-history endpoint. No synthetic data.\n\n");

    let Some(dsex) = dsex else {
        out.push_str("DSEX index history unavailable — no report generated.\n");
        return out;
    };
    let h = &dsex.history;
    let dates = &dsex.history_dates;
    let first = dates.first().map(String::as_str).unwrap_or("unknown");
    let last = dates.last().map(String::as_str).unwrap_or("unknown");

    out.push_str("## Data provenance\n\n");
    out.push_str(&format!(
        "- Source: `dse.com.bd/api/live/index-history?code=DSEX&range=1Y`\n- Observations: {} daily closes ({} to {})\n- Available public range: 1M, 3M or 1Y only. Per-stock history and corporate actions require a licensed feed.\n\n",
        h.len(), first, last,
    ));
    if dates.first().map(|s| s.contains('2') && !s.contains('\'')) == Some(true) {
        out.push_str("> Warning: date labels are exchange-formatted (e.g. `30 Nov '25`) and are used as provided.\n\n");
    }

    let r = risk::returns(h);
    out.push_str("## Descriptives — DSEX\n\n");
    out.push_str("| Metric | Value |\n| --- | --- |\n");
    let total_return: f64 = r.iter().map(|x| 1.0 + x).product::<f64>() - 1.0;
    out.push_str(&format!("| Total return | {} |\n", pct(Some(total_return))));
    out.push_str(&format!(
        "| Annualised Sharpe (rf=0) | {} |\n",
        f(risk::sharpe(&r, 0.0, 252.0))
    ));
    out.push_str(&format!(
        "| Annualised Sortino (MAR=0) | {} |\n",
        f(risk::sortino(&r, 0.0, 252.0))
    ));
    out.push_str(&format!(
        "| Annualised volatility | {} |\n",
        pct(risk::stdev(&r).map(|s| s * 252.0_f64.sqrt()))
    ));
    out.push_str(&format!(
        "| Maximum drawdown | {} |\n",
        risk::max_drawdown(h)
            .map(|(d, n)| format!("{:.2}% over {} sessions", d * 100.0, n))
            .unwrap_or_else(|| "n/a".into())
    ));
    out.push_str(&format!(
        "| Historical VaR 95% (daily) | {} |\n",
        pct(risk::value_at_risk(&r, 0.95))
    ));
    out.push_str(&format!(
        "| Expected Shortfall 95% | {} |\n",
        pct(risk::expected_shortfall(&r, 0.95))
    ));
    let moments = risk::higher_moments(&r).unwrap_or((0.0, 0.0));
    out.push_str(&format!(
        "| Skew / excess kurtosis | {:.3} / {:.3} |\n\n",
        moments.0, moments.1
    ));

    out.push_str("## Report 1 — do simple signals survive costs?\n\n");
    out.push_str("Hypotheses are **pre-registered** in `experiments/registry.yaml` with SHA-256 seals. Here they are tested at the *index level* only — cross-sectional stock signals require licensed per-stock history.\n\n");
    out.push_str("**Caveat:** the daily windows overlap, so the reported t-statistics assume independence and are optimistic. The confidence interval instead bootstraps non-overlapping forward windows grouped into 20-pair blocks; a CI spanning zero means the signal is not distinguishable from noise under purged sampling.\n\n");
    out.push_str("| Signal | IC (Spearman) | Purged IC 95% CI | Observations | t-stat |\n| --- | --- | --- | --- | --- |\n");
    for (name, lookback, skip, horizon) in [
        ("5-day short-term reversal", 5, 0, 5),
        ("21-day momentum (skip 5d)", 26, 5, 5),
        ("63-day momentum (skip 21d)", 84, 21, 5),
    ] {
        let (ic, n) = signal_study(&r, lookback, skip, horizon);
        let blocks = purged_ic_blocks(&r, lookback, skip, horizon, 20);
        let ci = validation::bootstrap_ci(&blocks, 500, 7, 0.95);
        let ci_text = ci
            .map(|(a, b)| format!("{:.3}..{:.3}", a, b))
            .unwrap_or_else(|| "n/a".into());
        let t = ic.and_then(|v| {
            if n > 2 && v.abs() < 1.0 {
                Some(v * ((n as f64 - 2.0) / (1.0 - v * v)).sqrt())
            } else {
                None
            }
        });
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            name,
            f(ic),
            ci_text,
            n,
            f(t),
        ));
    }
    out.push('\n');

    let regime = backtest::latest_regime();
    if let Some(regime) = regime {
        let f_obj = Friction::from_regime(regime);
        let buy_cost = f_obj.buy_cost_pct() / 100.0;
        let sell_cost = f_obj.sell_cost_pct() / 100.0;
        let gross = h.last().copied().unwrap_or(1.0) / h.first().copied().unwrap_or(1.0) - 1.0;
        let net = (1.0 + gross) * (1.0 - buy_cost) * (1.0 - sell_cost) - 1.0;
        out.push_str("### Cost-adjusted buy-and-hold benchmark\n\n");
        out.push_str(&format!(
            "- Regime `{}`: all-in buy {:.4}%, sell {:.4}% (source IDs: {}).\n",
            regime.id,
            f_obj.buy_cost_pct(),
            f_obj.sell_cost_pct(),
            regime.sources.len(),
        ));
        out.push_str(&format!(
            "- Gross return: {} · net after one round trip: {}.\n",
            pct(Some(gross)),
            pct(Some(net))
        ));
        out.push_str(&format!(
            "- Cost drag: {:.1} basis points.\n\n",
            (gross - net) * 10_000.0
        ));
    }

    out.push_str("## Report 2 — the August 2024 break\n\n");
    out.push_str(&format!(
        "**Not testable with this feed.** Public index history starts {}; the pre-August-2024 sample is not exposed by the endpoint. A licensed historical feed is required. No pooled or fabricated estimate is presented.\n\n",
        first,
    ));

    out.push_str("## Report 3 — macro transmission\n\n");
    out.push_str("Macro series (BB FX/rates/remittance, BBS CPI) are point-in-time gated in `shapla-data`. Monthly-to-daily alignment and publication-date discipline are specified in `docs/FLAGSHIP_REPORTS.md`; results await a longer aligned sample.\n\n");

    out.push_str("## Cross-index structure\n\n");
    out.push_str("| Pair | Correlation | Beta |\n| --- | --- | --- |\n");
    for (label, a, b) in [
        ("DSEX / DS30", Some(dsex), ds30),
        ("DSEX / DSES", Some(dsex), dses),
    ] {
        if let (Some(a), Some(b)) = (a, b) {
            let ra = risk::returns(&a.history);
            let rb = risk::returns(&b.history);
            let cb = risk::beta_and_corr(&ra, &rb);
            out.push_str(&format!(
                "| {} | {} | {} |\n",
                label,
                f(cb.map(|x| x.1)),
                f(cb.map(|x| x.0)),
            ));
        }
    }
    out.push('\n');

    out.push_str("## Validation\n\n");
    let trials = crate::research::total_trials();
    let sr = risk::sharpe(&r, 0.0, 1.0);
    let dsr =
        sr.and_then(|s| risk::deflated_sharpe_ratio(s, trials, moments.0, moments.1, r.len()));
    out.push_str(&format!(
        "- Registered trials: {} (each addition raises the selection-bias bar).\n",
        trials
    ));
    out.push_str(&format!(
        "- Deflated Sharpe probability of positive true Sharpe: {}.\n",
        pct(dsr)
    ));
    let ci = validation::bootstrap_ci(&r, 1000, 7, 0.95);
    out.push_str(&format!(
        "- Bootstrap 95% CI of daily mean return: {}.\n",
        ci.map(|(a, b)| format!("{}..{}", pct(Some(a)), pct(Some(b))))
            .unwrap_or_else(|| "n/a".into()),
    ));
    let folds = validation::walk_forward(r.len(), r.len() * 3 / 5, r.len() / 5, r.len() / 5, 3);
    out.push_str(&format!(
        "- Walk-forward folds (60/20 with 3-bar embargo): {}.\n\n",
        folds.len()
    ));

    let passes = dsr.map(|p| p > 0.95).unwrap_or(false);
    out.push_str("## Decision\n\n");
    if passes {
        out.push_str("Preliminary evidence passes the Deflated Sharpe gate. This is still not a strategy: cross-sectional tests, capacity checks and independent reproduction are required.\n");
    } else {
        out.push_str("**Does not pass.** The Deflated Sharpe gate is not met on one year of index data, and no cross-sectional stock data is available. This negative result is published deliberately — a positive claim would be indefensible.\n");
    }
    out.push_str("\nRe-run with `cargo build --release && shapla-app --data-dir <dir>`, then press `R` and use `:report`.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idx(code: &str, base: f64) -> IndexQuote {
        let history: Vec<f64> = (0..120)
            .map(|i| base * (1.0 + (i as f64) * 0.0004 + (i % 7) as f64 * 0.001))
            .collect();
        IndexQuote {
            symbol: code.into(),
            name: code.into(),
            value: *history.last().unwrap(),
            change_pct: 0.1,
            turnover: 1e9,
            history,
            history_dates: (0..120).map(|i| format!("d{}", i)).collect(),
            source: "test".into(),
        }
    }

    #[test]
    fn report_is_deterministic_and_honest() {
        let data = vec![
            idx("DSEX", 5000.0),
            idx("DS30", 2000.0),
            idx("DSES", 3500.0),
        ];
        let a = generate(&data);
        assert!(a.contains("Bangladesh market research report"));
        assert!(a.contains("Not testable with this feed"));
        assert!(a.contains("Does not pass") || a.contains("Preliminary evidence"));
        assert!(a.contains("Deflated Sharpe"));
        // Same input, same numbers (generation timestamp is the only variance).
        let b = generate(&data);
        let strip = |s: &str| s.lines().skip(2).collect::<Vec<_>>().join("\n");
        assert_eq!(strip(&a), strip(&b));
    }

    #[test]
    fn no_data_report_is_explicit() {
        let out = generate(&[]);
        assert!(out.contains("unavailable"));
    }
}
