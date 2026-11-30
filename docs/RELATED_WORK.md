# Related work and novelty claims

This project does **not** claim to be the first Bangladesh market research
tool. An open literature review is part of the deliverable, and every novelty
claim must be checked against it before publication.

## Prior academic work cited in the BD Quant blueprint

| Work | Focus | Limitation we address |
| --- | --- | --- |
| BRAC thesis and related studies — LSTM, GRU, Prophet, ARIMA on DSE prices | Price prediction measured by MSE/MAPE | We measure net P&L after frictions, not forecast error |
| Transformer-based DSE forecasting paper | Deep learning price prediction | We require a cost-beating benchmark before complexity is justified |
| Research Square weak-form efficiency studies | Patterns in historical DSE prices | Samples end before August 2024; we keep a dated regime split |
| arXiv USD/BDT forecasting with ML | Exchange-rate prediction | Bangladesh-specific macro data and point-in-time gating |
| Financial Express commentary on systematic trading | Skepticism about systematic trading in DSE | Open, reproducible backtest instead of assertion |
| arXiv work on position sizing and backtesting | General portfolio methods | DSE-specific frictions encoded as dated rules |

These works are described in the blueprint supplied for this project. We have
not independently verified their full texts; treat this as a map, not a
systematic review.

## Public tooling found during this project

- [`nifty1303/dse-data`](https://github.com/nifty1303/dse-data) — a public
  repository with daily prices for every DSE instrument, weekly fundamentals,
  a daily forward signal record (`signals.csv`) and a scored record
  (`scorecard.csv`). It runs scheduled collection and publishes a website.
  **Implication:** a public, dated DSE signal record is not unprecedented.
  The repository has no visible open-source licence, so we **do not copy or
  redistribute its data**. We acknowledge it as prior art.
- [`rochi88/bdshare`](https://github.com/rochi88/bdshare) — Python crawler for
  historical and real-time DSE quotes.
- [`faysal515/bd-stock-api`](https://github.com/faysal515/bd-stock-api) —
  community REST API exposing DSE data.
- [`TashreefMuhammad/Dhaka-Stock-Exchange-EoD-Dataset-Metadata`](https://github.com/TashreefMuhammad/Dhaka-Stock-Exchange-EoD-Dataset-Metadata)
  — coverage-aware end-of-day DSE dataset metadata.

## What distinguishes this project, if anything

Claim only what survives scrutiny:

1. **Dated, sourced rule regimes in code.** Commission, exchange/CDBL/IPF/AIT,
   capital gains tax, tiered circuits and T+2/T+3 settlement are versioned with
   primary-source IDs, not hardcoded or guessed.
2. **Selection-bias accounting.** Pre-registration with SHA-256 seals and
   Deflated Sharpe from declared trial counts.
3. **A single engine shared by the terminal, Python library and generated
   reports**, so results cannot drift between surfaces.
4. **Explicit honesty about public-data limits** — no synthetic history in
   live data, and unavailable fields stay empty.

Even these are claims of *engineering practice*, not of being first. Before any
"first" or "novel" wording is published, re-run this review and cite primary
sources.

## Licensing caution

DSE/CSE data redistribution terms must be verified with the exchanges. A
GitHub repository being public does not grant a data licence. Where permission
is absent, publish code and methodology only — this project's `bdq-data` files
contain only data fetched from the exchange's own public endpoints, with
provenance recorded in the manifest.
