# Changelog

All notable changes follow semantic versioning. Research results are versioned
with the data snapshot and rule regime that produced them.

## [Unreleased]

## [0.1.0] — 2026-11-30

### Added

- Verified, dated market rule regimes with 11 primary sources: brokerage,
  exchange/CDBL/IPF/AIT fees, capital gains tax, tiered circuit breakers and
  T+2/T+3 settlement.
- Bangladesh-specific backtest engine with circuit rejection, liquidity caps,
  price impact, settled cash and per-category settlement.
- Risk, validation, signal, quant and research engines with unit tests.
- SHA-256-sealed pre-registration registry and tamper-evident paper ledger.
- One year of real DSEX/DS30/DSES daily history and a generated Markdown
  research report with purged IC confidence intervals and Deflated Sharpe.
- `bdq-data/v1`: 717 index rows, 383 cross-section rows, 156 macro rows,
  SHA-256 manifest and DuckDB→Parquet conversion.
- `shapla-quant` JSON engine and `bdquant` Python library with 9 end-to-end
  tests.
- Unattended `--once` pipeline, bilingual blueprint, working paper, related
  work, negative-results log and six architecture decision records.

### Changed

- Cache schema 2: index history now carries the exchange date labels.
- Synthetic candles removed from live data; charts show "requires feed".
- Sector returns are turnover-weighted; participation uses the full listed
  universe; alpha liquidity uses cross-sectional percentiles.

### Removed

- User-facing mock/demo provider from the shipped binary.

[0.1.0]: https://github.com/swadhinbiswas/shapla/releases/tag/v0.1.0
