# Methodology

Every metric in Shapla is a pure function in `shapla-core`, unit-tested, and
returns `None` when an input is unavailable. This document states the exact
formulas so a third party can reproduce a number from the same inputs.

## Returns and risk

Given a price/equity series `P` of length `T`:

- Simple returns `r_t = P_t / P_{t-1} - 1`.
- Sample volatility `s = sqrt( Σ(r - r̄)² / (T-1) )`.
- **Sharpe** `= r̄_excess / s × sqrt(periods_per_year)`, annualised with 252 for
  daily data.
- **Sortino** `= (r̄ - MAR) / sqrt(mean(min(r - MAR, 0)²)) × sqrt(252)`.
- **Max drawdown** `= max_t (peak_t - P_t) / peak_t`, with the longest run of
  bars below a peak reported separately.
- **Historical VaR(1-α)** `= max(0, -q_α)` where `q_α` is the α quantile of
  observed returns. **Expected Shortfall** is the mean loss beyond that
  quantile. These are empirical, not parametric.
- **Beta** `= cov(r, benchmark) / var(benchmark)`; correlation is the
  standardised covariance.
- **Cost-to-gross** `= costs / gross_profit`, undefined when gross ≤ 0.

## Deflated Sharpe Ratio

Selection bias from testing many strategies is corrected following Bailey &
López de Prado. With observed Sharpe `SR`, `N` trials, skewness `γ₃`, excess
kurtosis `γ₄` and `T` observations:

```
σ_SR = sqrt( (1 - γ₃·SR + (γ₄/4)·SR²) / (T - 1) )

E[max SR] = σ_SR · [ (1-γ)·Φ⁻¹(1 - 1/N) + γ·Φ⁻¹(1 - 1/(N·e)) ]
            (γ = Euler–Mascheroni), 0 for N = 1

DSR = Φ( (SR - E[max SR]) / σ_SR )
```

`DSR` is the probability the true Sharpe is positive. `N` is the sum of
declared trial counts in `experiments/registry.yaml`, so adding experiments
mechanically raises the bar. `Φ` and `Φ⁻¹` are deterministic approximations
(Abramowitz–Stegun 7.1.26 and Acklam).

## Validation

- **Walk-forward**: expanding train windows, fixed-size test windows, with an
  embargo that trims the end of each training set so overlapping forward labels
  cannot leak. Folds are byte-reproducible.
- **Bootstrap CI**: xorshift64+ with a fixed seed; percentile interval of the
  resampled mean.
- **Cost sensitivity**: the same returns with fee multipliers 1×, 2×, 4×. A
  strategy that breaks at 2× is rejected.
- **Purged validation**: labels spanning the train/test boundary are excluded
  by the walk-forward embargo.
- **Test set discipline**: the final test window is opened once.

## Backtest friction engine

All regulatory parameters come from dated, verified entries in `config/regimes.yaml` (see `REGIME_SOURCES.md`). The 15% participation cap, Z exclusion and long-only constraint are labelled research policies, not regulator values.

```
r_net = r_gross - commission - tax - slippage - market_impact
```

Simulation rules:

1. A signal formed at close `t` executes at the **next** trading day's price.
   Same-day close-to-close execution is forbidden.
2. Orders at the price-tiered daily circuit limit are rejected
   (`CircuitLocked`), not partially filled. The 2024-04-25 → 2024-08-28 regime
   used a flat 3% downward limit while the upper tiers were unchanged.
3. Order size is capped at `max_participation_pct` of average daily value;
   excess becomes `Partial`, never silently filled.
4. Price impact is `min(order_value / ADV, 1) × 1%` (conservative linear
   proxy), applied adversely to the execution price. This is a research
   assumption, not a regulator formula; sensitivity testing is required.
5. Buys require **settled** cash; sale proceeds settle after `T+settlement_days`
   trading days (weekends skipped).
6. Short sales are rejected unless the active regime allows them.
7. Excluded categories (Z by default) are rejected.
8. Every order logs one of `Filled`, `Partial`, `CircuitLocked`,
   `LiquidityCap`, `InsufficientSettledCash`, `ShortNotAllowed`,
   `CategoryExcluded`.

The engine is verified against a hand-computed buy-and-hold case by
`backtest::engine_self_test()`, exposed on the `R` page. It is labelled as a
unit-test fixture and is never presented as market data.

## Signals (hypotheses, not promises)

- **Momentum** — return from `t-lookback` to `t-skip` (recent month skipped).
- **Short-term reversal** — negative mean return of the last 1–5 sessions.
- **Low volatility** — inverse of 60-day annualised volatility.
- **Information Coefficient** — Spearman rank correlation between a signal and
  forward returns, with average ranks for ties.
- **Cross-sectional z-scores** — population-standardised signal values.

## Portfolio construction

Compare equal weight, inverse-volatility and risk parity, all long-only with
net exposure in [0, 1]. Apply per-name liquidity caps, sector caps and turnover
limits. Benchmark every result against DSEX and buy-and-hold.

## Strategy acceptance gates

A strategy passes only if **all** hold:

1. Net return stays positive with fees and slippage doubled.
2. Deflated Sharpe gives > 95% probability of positive true Sharpe.
3. Positive in at least two distinct market regimes.
4. Feasible at a realistic portfolio size under liquidity caps.
5. Risk-adjusted performance exceeds DSEX and buy-and-hold.
6. An independent member reproduces the result from the registered config.

Honest negative results are published, not hidden.

## Paper-trading record

`:paper` seals one long-only signal record per exchange session into
`<data-dir>/paper/ledger.jsonl`. Each record stores the generation date, the
exchange `as_of` timestamp behind it, the active regime, top-decile signals and
a SHA-256 seal that also references the previous record's seal. `paper::load`
refuses to append when the chain is broken or the date already exists. This is
a research record — no live orders are placed.
