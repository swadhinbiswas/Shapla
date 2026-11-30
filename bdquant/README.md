# bdquant

Python bindings for the Bangladesh quant research engine behind
[Shapla](../README.md). Every number is computed by the tested Rust engine in
`shapla-core`; Python is a thin, typed wrapper. Missing data is `None`, never
invented.

## Install

```bash
# Build the engine once
cargo build --release -p shapla-quant

# Install the Python package
pip install -e bdquant
```

The loader looks for the binary in `BDQUANT_BIN`, then on `PATH`, then at
`target/release/shapla-quant` relative to the repository.

## Quickstart

```python
import bdquant as bq

print(bq.version())                      # engine build + verified flag
print(bq.frictions("2026-11-30"))        # dated, sourced fee schedule

returns = [0.01, -0.02, 0.03, 0.005]
print(bq.risk_metrics(returns)["sharpe"])
print(bq.validate(returns, trials=5)["deflated_sharpe"])

# A Bangladesh-realistic order sequence: signal at t, execute at t+1.
orders = [
    bq.backtest.order("2026-11-30", "GP", "buy", 100, 100.0),
    bq.backtest.order("2026-12-01", "GP", "sell", 100, 110.0),
]
print(bq.run_backtest(orders)["fills"])

# Generate the research report from real DSE index history.
idx = bq.load_index_history("tests/fixtures/dse_index_history.json", "DSEX")
markdown = bq.generate_report([idx])
```

## API

| Function | Purpose |
| --- | --- |
| `version()` | Engine build, schema, verified-regime flag |
| `frictions(date=None)` | Dated brokerage/exchange/CDBL/IPF/AIT, tiered circuits, settlement, CGT |
| `risk_metrics(returns, benchmark=None)` | Sharpe, Sortino, volatility, drawdown, VaR, ES, skew/kurtosis, beta/corr |
| `validate(returns, trials=…)` | Walk-forward folds, bootstrap CI, Deflated Sharpe, cost sensitivity |
| `signal_metrics(...)` | Momentum, reversal, low-vol, Spearman IC, ranks, z-scores |
| `run_backtest(orders, initial_cash=…)` | Frictions, circuit rejection, liquidity caps, price impact, T+2/T+3 |
| `seal_signal_day(...)` / `verify_ledger(...)` | SHA-256-chained paper-trading record |
| `load_index_history(path)` / `index_from_fixture(...)` | Real index-history loaders |
| `generate_report(indices)` | Dated Markdown research report |

## Tests

```bash
python3 -m unittest discover -s bdquant/tests -v
```

Eight end-to-end tests exercise the Python-to-Rust JSON boundary, verified
fees, risk math, deterministic bootstrap, Deflated Sharpe deflation, backtest
rejections, report generation and hash-chain tamper detection.

## Scope

Research and paper trading only. No live orders are placed. No synthetic
market data is generated. Verified rule values are documented in
[`docs/REGIME_SOURCES.md`](../docs/REGIME_SOURCES.md); the generated report and
its honest negative conclusion are in
[`reports/2026-11-30_index_research.md`](../reports/2026-11-30_index_research.md).

MIT licensed, like the rest of the project.
