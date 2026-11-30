# BD Quant — research blueprint

> Educational and research tooling only. Not investment advice. Past
> performance does not guarantee future results. Full capital loss is possible.

Shapla is being developed into the open Bangladesh quantitative research
platform described in the `BD Quant` blueprint. This document records what is
**implemented and testable now**, what is **blocked on external data**, and the
standards every future change must meet. The Bengali version is
[RESEARCH_BLUEPRINT_BN.md](RESEARCH_BLUEPRINT_BN.md).

## The five pillars

| Pillar | Status in this repository |
| --- | --- |
| 1. Clean open dataset with adjustments and delisted names | Partially available. DSE snapshot fields are parsed; historical/corporate-action data needs a licensed feed. No synthetic prices are shipped. |
| 2. Bangladesh-realistic backtest engine | Implemented in `shapla-core/src/backtest.rs`: dated rule regimes, commissions, AIT/CDBL, circuit breakers, participation caps, price impact, T+2 settlement, long-only and category exclusion. |
| 3. Honest evaluation | Implemented in `risk.rs` and `validation.rs`: Sharpe, Sortino, drawdown, VaR, Expected Shortfall, beta/correlation, Deflated Sharpe Ratio, walk-forward splits with embargo, bootstrap CI, cost sensitivity. Experiments are pre-registered with SHA-256 seals in `experiments/registry.yaml`. |
| 4. Multi-asset and macro | DSE equities, Bangladesh Bank FX/rates/auctions/remittance, World Bank and IMF macro series, USGS hazards and Open-Meteo weather are merged in one `DataSet`. |
| 5. Post-2024 regime analysis | A dated regime split is supported by the rule-regime loader; the statistical comparison protocol is specified in [FLAGSHIP_REPORTS.md](FLAGSHIP_REPORTS.md). It cannot be executed until daily history is available. |

## Research gaps this project addresses

Prior Bangladesh work measures price-prediction error (MSE/MAPE) with LSTM,
Prophet, ARIMA and Transformers, or studies weak-form efficiency on data ending
before August 2024. Shapla instead:

- evaluates **net P&L after costs and illiquidity**, not forecast error;
- **re-tests signals across the August 2024 break** instead of pooling eras;
- provides an **open, reproducible engine** including DSE-specific frictions;
- runs walk-forward, purged validation and Deflated Sharpe instead of
  in-sample optimisation;
- publishes negative results through the experiment registry.

## Bangladesh market structure encoded in the engine

- Daily price limits (circuit breakers) with rules as **dated regimes**, not
  hardcoded numbers. Orders locked at the limit are rejected, not filled.
- Low liquidity: each order capped at a fraction of average daily value;
  impact scales with order/volume ratio.
- Share categories A/B/N/Z/G: Z excluded by default; settlement and trading
  rules are regime parameters.
- Long-only: short selling is disabled unless a regime explicitly allows it.
- T+2: proceeds are unavailable for buying until the settlement date.

> **Verified.** Every value in `config/regimes.yaml` is sourced from BSEC/DSE/
> CDBL/NBR notices and dated — see [REGIME_SOURCES.md](REGIME_SOURCES.md).
> Research policies (15% participation cap, Z exclusion, long-only) are labelled
> as such and are not regulator values. Never overwrite history — add a new
> dated regime when a rule changes.

## ETL implementation

`crates/shapla-etl` implements the three layers as runnable code with checksums
and lineage. See [ETL_PIPELINE.md](ETL_PIPELINE.md). It is offline-reproducible
from committed fixtures and has an opt-in live mode. BB, World Bank, IMF and RSS
payloads currently stop at bronze; only DSE data is typed into silver tables.

- **Bronze** — raw provider responses, timestamped, never rewritten. The SQLite
  cache and dated snapshots serve this role.
- **Silver** — typed `DataSet` fields, corporate-action adjustment and trading
  calendar alignment (adjustment requires a licensed feed).
- **Gold** — factor tables and backtest-ready series produced by `signals.rs`,
  `quant.rs` and `validation.rs`.

**Quality gates.** `shapla-data/src/quality.rs` flags non-positive prices,
negative volume/turnover, high < low, closes outside the day range, impossible
moves versus the dated circuit limit, inverted 52-week ranges, and bad candle
sequences. Issues are reported, never silently repaired; affected data must be
discarded. The Sources page shows the live check result.

**Point-in-time rule.** Macro releases and filings must carry their publication
date; a value cannot enter a backtest before that date. Signal generated at
close `t` executes at `t+1` — using the same close for both is look-ahead bias.

## Deliverables

| # | Deliverable | Present state |
| --- | --- | --- |
| 1 | `bdq-data` adjusted Parquet dataset | Schema and cleaning rules specified; generation blocked on licensed history/corporate actions. DuckDB-ready CSV export available via `:export`. |
| 2 | `bdquant` Python library | Built and tested: `bdquant/` with a JSON Rust engine (`crates/shapla-quant`) exposing risk, validation, signals, backtest, report and ledger APIs. Eight end-to-end tests run in `make check`. |
| 3 | Three flagship reports | Report 1 generated from **239 real DSEX/DS30/DSES daily closes** via `:report` and published at [reports/2026-11-30_index_research.md](reports/2026-11-30_index_research.md). Result: **negative** — DSR gate not met; purged IC CIs included. Reports 2 and 3 need licensed pre-2024 history. |
| 4 | Live dashboard | The `R` research page exposes engine state, self-check, risk lab, validation, registry and paper-ledger status; `:site` writes a self-contained static HTML dashboard (GitHub Pages ready) at `site/index.html`. |
| 5 | Public paper-trading record | Implemented: `:paper` seals a dated, hash-chained daily signal ledger under `<data-dir>/paper/ledger.jsonl` with data-as-of provenance. One record per session; tampering breaks the chain. |
| 6 | Technical paper | Working Paper No. 1 published at [paper/2026-11-30_bangladesh_index_signals.md](paper/2026-11-30_bangladesh_index_signals.md) from the real generated report. |
| 7 | Bilingual documentation | This file plus [RESEARCH_BLUEPRINT_BN.md](RESEARCH_BLUEPRINT_BN.md); guides in Bengali and English. |

## Production-grade definition of done

- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` and the release build all pass (`make check`).
- Pure functions with unit tests; property and leakage tests where applicable.
- All parameters in YAML with dates; no hardcoded fees in strategy code.
- Deterministic seeds for bootstrap and any sampling.
- Explicit unavailable states instead of invented values.
- Structured logs and per-backtest config/result records when forward tests run.
- No secrets in the repository; dependency review before release.

## Legal and ethical boundaries

- Verify DSE/CSE data redistribution terms and BSEC rules on public signals
  before publishing. Where permission is absent, publish code only.
- No market manipulation, rumour spreading or inside information.
- Public signals restricted to sufficiently liquid names; consider delayed
  release to limit market impact.
- Obtain legal review of data rights, signal-publication rules and licence
  compatibility before any release.

## Tooling not yet installed

`cargo-audit` and `cargo-llvm-cov` are not available in this environment, so
dependency scanning and a measured 80% coverage threshold are declared targets
rather than claimed results. Add them to CI before quoting either metric.

## Priorities

1. Maintain the `:paper` ledger daily; it becomes credible evidence only after
   six months of uninterrupted dated records.
2. Keep the `:paper` ledger running daily; it becomes evidence after six months of dated records.
3. Obtain licensed pre-2024 daily history + corporate actions, then publish `bdq-data` and complete Reports 2 and 3.
4. Publish the generated report daily and archive each dated copy.
5. Add Python bindings only after the Rust engine is frozen and audited.
