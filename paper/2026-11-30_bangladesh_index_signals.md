# Do Simple Signals Survive Costs? Evidence from One Year of Dhaka Stock Exchange Index Data

**BD Quant Working Paper No. 1** · 30 November 2026 · @swadhinbiswas

> Educational research, not investment advice. Past performance does not
> guarantee future results. Full capital loss is possible.

## Abstract

We test three pre-registered, explainable signals on the only daily price
history the Dhaka Stock Exchange exposes without a licensed feed: one year of
closes for the DSEX, DS30 and DSES indices (239 observations, 30 November 2025
to 29 November 2026). All trading frictions are taken from dated BSEC, DSE,
CDBL and NBR notices rather than assumed. Across the sample, DSEX returned
11.68% gross and 10.37% net of one round trip — a 131 basis point cost drag.
Spearman Information Coefficients are +0.047 for 5-day reversal, +0.150 for
21-day momentum and −0.377 for 63-day momentum; the last is large but is
computed on overlapping windows and cannot be treated as significant. The
Deflated Sharpe probability of a positive true Sharpe is 36.55%, well below the
pre-registered 95% gate. We therefore report a negative result: on the public
data available, no simple index-level signal survives our honesty criteria.
The study is fully reproducible from the checked-in engine and fixtures.

## 1. Introduction

Existing Bangladesh market research largely evaluates price *forecasts* with
MSE or MAPE using LSTM, ARIMA, Prophet or Transformer models, or studies
weak-form efficiency on samples ending before August 2024. Both approaches
stop short of the question a practitioner must answer: after brokerage,
exchange fees, depository charges, taxes, price limits and illiquidity, is
there anything left?

BD Quant is an open research platform built to answer that question using
only verifiable data. This working paper reports the first result. It is
deliberately about a *market-level* benchmark, because the public feed does not
expose per-stock history. Cross-sectional stock signals are pre-registered but
cannot yet be run.

## 2. Data

- **Source**: `https://www.dse.com.bd/api/live/index-history?code={DSEX,DS30,DSES}&range=1Y`
- **Observations**: 239 daily closes per index; 30 November 2025 to 29 November 2026.
- **Public limits**: the endpoint accepts `1M`, `3M` and `1Y` only. `5Y`, `2Y`
  and `ALL` return `invalid range`. Per-stock codes are rejected (`invalid
  code`). Corporate actions and delisted series are not available.
- **Integrity**: no values are synthesised. Historical candles in the terminal
  remain empty until a licensed feed supplies them; the chart states
  "requires feed".

Because the sample begins in November 2025, the pre/post-August-2024 question
is **not testable** with this data. We do not proxy or extrapolate it.

## 3. Trading frictions

Every parameter is dated in `config/regimes.yaml` and sourced in
`docs/REGIME_SOURCES.md`. The active 2026 regime is used for the cost
calculation:

| Component | Rate | Source |
| --- | --- | --- |
| Brokerage commission | 0.50% per side | Member broker schedules (0.25–0.50% negotiable) |
| DSE clearing & settlement | 0.025% per side | DSE C&S rate schedule |
| CDBL transaction fee | 0.015% per side | CDBL Bye Laws Annexure A |
| IPF contribution | 0.0001% per side | DSE C&S rate schedule |
| Advance income tax | 0.05% per side | Income Tax Act s.137 as amended by Finance Act 2026 s.85 |
| Capital gains tax | 15% above Tk 50 lakh | NBR SRO 383, 4 November 2024 |

**All-in cost: 0.5901% per side.** Capital gains tax is assessed annually above
the exemption, not deducted per trade. The engine also enforces the BSEC tiered
circuit (10% up to Tk 200, falling to 3.75% above Tk 5,000), the temporary 3%
downward band of 25 April–28 August 2024, a 15% daily participation cap
(research capacity assumption), long-only trading and T+2 settlement (T+3 for
Z-category names).

## 4. Methods

Simple returns `r_t = P_t / P_{t-1} − 1`. We report annualised Sharpe and
Sortino (252 sessions), annualised volatility, maximum drawdown and its
duration, historical VaR and Expected Shortfall at 95%, and skewness/excess
kurtosis.

Signal tests use Spearman rank correlation (average ranks for ties) between a
lagged signal and forward returns:

- 5-day reversal: signal `−mean(r_{t−5..t})`, forward `mean(r_{t..t+5})`;
- 21-day momentum: signal `mean(r_{t−26..t−5})`, forward 5 days;
- 63-day momentum: signal `mean(r_{t−84..t−21})`, forward 5 days.

Selection bias is corrected with the Deflated Sharpe Ratio of Bailey and López
de Prado: `σ_SR = sqrt((1 − γ₃·SR + (γ₄/4)·SR²)/(T−1))`, expected maximum
Sharpe across `N` registered trials, and `DSR = Φ((SR − E[max]) / σ_SR)`. `N`
is the sum of trial counts in `experiments/registry.yaml`; hypotheses are
SHA-256 sealed before results are seen. Bootstrap confidence intervals use a
fixed xorshift64+ seed. Walk-forward folds use an embargo so overlapping
forward labels cannot leak into training. The final test window is opened once.

## 5. Results

### 5.1 Descriptives — DSEX

| Metric | Value |
| --- | --- |
| Total return | 11.68% |
| Annualised Sharpe (rf = 0) | 0.8828 |
| Annualised Sortino (MAR = 0) | 1.2915 |
| Annualised volatility | 14.43% |
| Maximum drawdown | 10.83% over 93 sessions |
| Historical VaR 95% (daily) | 1.18% |
| Expected Shortfall 95% | 2.04% |
| Skew / excess kurtosis | −0.246 / 4.478 |

The excess kurtosis of 4.48 is economically important: a Gaussian risk model
would materially understate tail loss. This is why the report uses historical
VaR and Expected Shortfall rather than parametric estimates.

### 5.2 Signals

| Signal | IC | Purged IC 95% CI | Observations | Naive t-stat |
| --- | --- | --- | --- | --- |
| 5-day short-term reversal | +0.0472 | −0.280 to +0.123 | 228 | 0.71 |
| 21-day momentum (skip 5d) | +0.1502 | +0.035 to +0.305 | 207 | 2.18 |
| 63-day momentum (skip 21d) | −0.3766 | −0.525 to −0.418 | 149 | −4.93 |

The negative long-horizon IC is the most striking result: index-level
behaviour over this year looks more like mean reversion than continuation at
the 63-day horizon. We do **not** rely on the t-statistic: the daily windows
overlap heavily, violating independence. Instead we bootstrap ICs computed on
non-overlapping forward windows in 20-pair blocks. The short-term reversal CI
spans zero (not distinguishable from noise); the 21-day momentum CI is
positive and the 63-day CI is negative, but both are exploratory and the
Deflated Sharpe gate below still fails.

### 5.3 Costs

Gross buy-and-hold return was 11.68%; after one entry and one exit at 0.5901%
per side, net return was 10.37% — a cost drag of **131.4 basis points**. On a
market with 14.43% annualised volatility, costs alone consume roughly eleven
percent of the gross return. Any high-turnover strategy must clear a much
larger hurdle.

### 5.4 Cross-index structure

| Pair | Correlation | Beta |
| --- | --- | --- |
| DSEX / DS30 | 0.9579 | 0.9748 |
| DSEX / DSES | 0.9441 | 0.8710 |

The three indices are nearly redundant for market-level risk; a cross-index
diversification claim would be weak.

### 5.5 Validation and decision

- Registered trials: **5** (three flagship reports and two supporting strategies).
- Deflated Sharpe probability of positive true Sharpe: **36.55%**.
- Bootstrap 95% CI of daily mean return: −0.07% to +0.16%.
- Walk-forward folds: 2 (60/20 split with a 3-bar embargo).

**Decision: does not pass.** The pre-registered 95% Deflated Sharpe gate is not
met. We publish this negative result rather than selecting a favourable window
or parameter set after seeing the data.

## 6. Limitations

1. No per-stock history, so no true cross-sectional test, no survivorship-bias
   control and no corporate-action adjustment.
2. No pre-August-2024 sample, so the regime-break question is unanswered.
3. Overlapping signal windows inflate naive t-statistics.
4. A single retail fee schedule is used; preferred clients pay less.
5. Short selling is excluded, matching retail reality in Bangladesh.
6. One year is short relative to the 240-sessions-per-year convention; the
   Deflated Sharpe explicitly penalises this.

These are constraints of publicly available data, not modelling choices made
to obtain a preferred answer.

## 7. Reproducibility

```bash
make check                         # fmt, clippy -D warnings, tests, release build
python3 -m unittest discover -s bdquant/tests -v
cargo build --release -p shapla-quant
./target/release/shapla-app --data-dir /tmp/shapla-paper
# press R, then :report
# or fully unattended with fresh data:
./target/release/shapla-app --data-dir /tmp/shapla-paper \
  --dse-live --once all
```

The generated study is checked in at
`reports/2026-11-30_index_research.md`. The engine, pre-registration seals,
verified rule file and fixture are all in this repository. A different member
should reproduce every number above from the same commit.

## Related work

We make no "first" claim. Public prior art includes
[`nifty1303/dse-data`](https://github.com/nifty1303/dse-data), which publishes
daily DSE prices, weekly fundamentals and a dated forward signal record with a
scorecard. Its repository has no visible data licence, so we acknowledge it as
prior art without reusing its data. Additional community tools include
[`bdshare`](https://github.com/rochi88/bdshare), the
[`bd-stock-api`](https://github.com/faysal515/bd-stock-api) and the
[DSE EoD dataset metadata](https://github.com/TashreefMuhammad/Dhaka-Stock-Exchange-EoD-Dataset-Metadata).
The full map, including the academic works listed in the BD Quant blueprint,
is in [`docs/RELATED_WORK.md`](../docs/RELATED_WORK.md). Our contribution is a
dated, sourced rule engine with pre-registration and selection-bias correction
shared across a terminal, a Python library and generated reports — not
priority of idea.

Negative results and dead ends are recorded separately in
[`docs/WHAT_DIDNT_WORK.md`](../docs/WHAT_DIDNT_WORK.md).

## References

1. BSEC Order 219, 17 June 2021 — tiered circuit limits. [regalert.today](https://regalert.today/document/order-on-share-price-movement-limits-for-dhaka-and-chittagong-stock-exchanges-db760ed8-86e4-499d-a7b4-5f4e615ed2c7)
2. BSEC Order 359, 24 April 2024 — 3% lower circuit. [regalert.today](https://regalert.today/document/directive-regarding-lower-limit-circuit-breaker-1f07e4e0-1ae9-4163-8fe3-301d0986ec5f)
3. BSEC Order 579, 1 July 2026 — exchange-set parameters. [The Business Standard](https://www.tbsnews.net/economy/stocks/bsec-restores-bourses-authority-set-circuit-breakers-trading-rules-1477436)
4. Income Tax Act 2023 s.137; Finance Act 2026 s.85. [Bangladesh Laws](https://bdlaws.minlaw.gov.bd/act-1429/section-51967.html)
5. DSE Clearing & Settlement rate schedule. [PDF](http://cns.bangladeshstockmarket.com/cnsweb/App_Data/Files/C&S%20Rates.pdf)
6. CDBL Bye Laws, Annexure A. [PDF](https://www.cdbl.bd/pdf/Bye_Laws.pdf)
7. NBR SRO 383, 4 November 2024 — 15% capital gains tax. [The Business Standard](https://www.tbsnews.net/economy/stocks/tax-rate-capital-gains-over-tk50-lakh-now-15-irrespective-time-frame-984036)
8. Bailey, D. H. and López de Prado, M. — The Deflated Sharpe Ratio.
9. Automated leakage tests in `crates/shapla-core/src/signals.rs` verify that
   altering skipped or future observations cannot change a past signal.

## Disclaimer

This paper is educational research. It is not investment advice, not a
recommendation to buy or sell any security, and not a promise of returns.
Verify all data and rules against primary sources before relying on them.
