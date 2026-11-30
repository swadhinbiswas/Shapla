# Bangladesh market research report

Generated: 2026-11-30T06:21:24Z

**Research only — not investment advice.** All figures are computed from the DSE public index-history endpoint. No synthetic data.

## Data provenance

- Source: `dse.com.bd/api/live/index-history?code=DSEX&range=1Y`
- Observations: 239 daily closes (30 Nov '25 to 29 Nov '26)
- Available public range: 1M, 3M or 1Y only. Per-stock history and corporate actions require a licensed feed.

## Descriptives — DSEX

| Metric | Value |
| --- | --- |
| Total return | 11.68% |
| Annualised Sharpe (rf=0) | 0.8828 |
| Annualised Sortino (MAR=0) | 1.2915 |
| Annualised volatility | 14.43% |
| Maximum drawdown | 10.83% over 93 sessions |
| Historical VaR 95% (daily) | 1.18% |
| Expected Shortfall 95% | 2.04% |
| Skew / excess kurtosis | -0.246 / 4.478 |

## Report 1 — do simple signals survive costs?

Hypotheses are **pre-registered** in `experiments/registry.yaml` with SHA-256 seals. Here they are tested at the *index level* only — cross-sectional stock signals require licensed per-stock history.

**Caveat:** the daily windows overlap, so the reported t-statistics assume independence and are optimistic. The confidence interval instead bootstraps non-overlapping forward windows grouped into 20-pair blocks; a CI spanning zero means the signal is not distinguishable from noise under purged sampling.

| Signal | IC (Spearman) | Purged IC 95% CI | Observations | t-stat |
| --- | --- | --- | --- | --- |
| 5-day short-term reversal | 0.0472 | -0.280..0.123 | 228 | 0.7101 |
| 21-day momentum (skip 5d) | 0.1502 | 0.035..0.305 | 207 | 2.1750 |
| 63-day momentum (skip 21d) | -0.3766 | -0.525..-0.418 | 149 | -4.9287 |

### Cost-adjusted buy-and-hold benchmark

- Regime `exchange-set-parameters-2026`: all-in buy 0.5901%, sell 0.5901% (source IDs: 8).
- Gross return: 11.68% · net after one round trip: 10.37%.
- Cost drag: 131.4 basis points.

## Report 2 — the August 2024 break

**Not testable with this feed.** Public index history starts 30 Nov '25; the pre-August-2024 sample is not exposed by the endpoint. A licensed historical feed is required. No pooled or fabricated estimate is presented.

## Report 3 — macro transmission

Macro series (BB FX/rates/remittance, BBS CPI) are point-in-time gated in `shapla-data`. Monthly-to-daily alignment and publication-date discipline are specified in `docs/FLAGSHIP_REPORTS.md`; results await a longer aligned sample.

## Cross-index structure

| Pair | Correlation | Beta |
| --- | --- | --- |
| DSEX / DS30 | 0.9579 | 0.9748 |
| DSEX / DSES | 0.9441 | 0.8710 |

## Validation

- Registered trials: 5 (each addition raises the selection-bias bar).
- Deflated Sharpe probability of positive true Sharpe: 36.55%.
- Bootstrap 95% CI of daily mean return: -0.07%..0.16%.
- Walk-forward folds (60/20 with 3-bar embargo): 2.

## Decision

**Does not pass.** The Deflated Sharpe gate is not met on one year of index data, and no cross-sectional stock data is available. This negative result is published deliberately — a positive claim would be indefensible.

Re-run with `cargo build --release && shapla-app --data-dir <dir>`, then press `R` and use `:report`.
