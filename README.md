<p align="center">
  <img src="assets/logo/shapla-bd-quant-mascot.png" alt="Shapla BD Quant mascot" width="260">
</p>

<h1 align="center">Shapla BD Quant</h1>

<p align="center">
  <a href="https://github.com/swadhinbiswas/Shapla/releases/tag/v0.1.0"><img src="https://img.shields.io/badge/release-v0.1.0-2ea44f?style=flat-square" alt="Release"></a>
  <img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="License">
  <img src="https://img.shields.io/badge/Rust-1.100%2B-orange?style=flat-square" alt="Rust">
  <img src="https://img.shields.io/badge/Python-3.10%2B-yellow?style=flat-square" alt="Python">
  <img src="https://img.shields.io/badge/tests-96%20Rust%20%2B%209%20Python-brightgreen?style=flat-square" alt="Tests">
  <img src="https://img.shields.io/badge/CI-passing-2ea44f?style=flat-square" alt="CI">
</p>

<p align="center">
  A keyboard-driven research terminal for Bangladesh markets, built on real public data.
</p>

```
 SHAPLA | Bangladesh Intelligence | DSE OPEN | data: REAL / OPEN DATA
 INDICES   DSEX 5,526.38 -0.13%   DS30 2,090.77 -0.26%   USD/BDT 124.75
 +--------------------------+---------------------------+----------------------+
 | DSEX intraday (braille)  | Sector heatmap (treemap)  | Top movers           |
 +--------------------------+---------------------------+----------------------+
 | Rates & FX | News | Calendar | 1-0 pages | / find | : cmd | q quit          |
 +-----------------------------------------------------------------------------+
```

## About

Shapla is a terminal application for studying the Bangladesh economy and stock market. It runs in the console, responds to keystrokes, and works offline from a cached snapshot. The numbers on screen come from public feeds such as the Dhaka Stock Exchange snapshot, Bangladesh Bank rates, World Bank indicators, RSS headlines, USGS earthquakes and Open-Meteo weather.

The terminal is the main dashboard. Everything else in the repository is built from the same engine and the same data. The Python library, the FastAPI service, the versioned dataset, the static website, the generated report and the working paper all call the same Rust functions. A number in a report can be traced back to the exact raw payload that produced it.

This is research tooling. It is not investment advice and it never places real orders. When a value is not available, the interface says so instead of guessing.

## Why this exists

Most Bangladesh market research stops at price prediction and reports forecast error. Shapla asks a different question: after brokerage, exchange fees, depository charges, taxes, price limits and thin liquidity, is there anything left? The answer published in working paper No. 1 is no, on the public data available. That negative result is kept on purpose.

The rule parameters are sourced and dated. Commission, exchange and CDBL fees, advance income tax, capital gains tax, price bands and settlement cycles live in `config/regimes.yaml` with eleven primary source references. Nothing in the research path is a placeholder.

## Tech stack and tags

`Rust` `ratatui` `Tokio` `SQLite` `Python` `FastAPI` `Pydantic` `Apache Airflow` `PostgreSQL` `DuckDB` `Parquet` `Prometheus` `Docker` `Terraform` `AWS` `GitHub Actions`

| Layer | Tools |
| --- | --- |
| Terminal | Rust, ratatui, crossterm, Tokio, nine themes |
| Research core | Rust, serde, chrono, sha2, statistical functions written in crate |
| Data ingestion | Rust provider traits, reqwest, SQLite cache, CSV and Parquet interchange |
| ETL and orchestration | Rust ETL binary, Airflow DAG, date partitions, lineage manifests |
| Python and API | Python 3.10+, FastAPI, Pydantic, uvicorn, Prometheus client |
| Analytics | DuckDB, Parquet, hand written quant and risk math |
| Deployment | Docker Compose, Terraform, ECS, RDS, S3, MWAA, CloudFront |

## Features

- Fifteen keyboard driven pages, including a quant workbench and a research page.
- Real DSE snapshot parsing with indices, breadth, movers, turnover history and previous session data.
- One year of daily closes for DSEX, DS30 and DSES from the exchange history endpoint.
- Bangladesh Bank FX, treasury curve, auction calendar and wage remittance tables.
- World Bank and IMF macro series, RSS headlines with sentiment, USGS quakes, Open-Meteo weather for all eight divisions.
- HDX COD-AB Bangladesh boundaries with division, district and upazila drill down.
- A backtest engine with tiered circuit breakers, transaction costs, price impact, liquidity caps and T+2 or T+3 settlement.
- Walk forward validation, bootstrap confidence intervals and Deflated Sharpe Ratio.
- Pre registered experiments sealed with SHA-256, and a hash chained paper trading ledger.
- A versioned dataset with checksums and a verifier that runs in CI.
- Twenty frames per second selection animation with reduced motion support.

## Quick start

```bash
git clone git@github.com:swadhinbiswas/Shapla.git
cd Shapla
cargo build --release
./target/release/shapla-app
```

Recommended terminal size is 160 by 45. The layout adapts down to 100 by 30.

Common flags:

| Flag | Meaning |
| --- | --- |
| `--offline` | Use only the cached snapshot |
| `--live` | Enable providers built with the live feature |
| `--dse-live` | Opt into the DSE JSON provider, needs permission |
| `--config PATH` | Load a TOML config file |
| `--data-dir PATH` | Set the cache and export directory |
| `--no-anim` | Disable animation |
| `--once all` | Run dataset, report, site and paper ledger without the UI |

Full key bindings are on the Help page and in the earlier documentation links. Press `?` inside the app.

## Screenshots

The whole terminal, rendered from committed real fixtures:

![Shapla demo](docs/shapla.gif)

A single image with all fifteen pages is at [docs/screenshots/contact-sheet.png](docs/screenshots/contact-sheet.png). Individual page images and text captures are in `docs/screenshots/`. Regenerate them with `./packaging/screenshots.sh`.

## Repository layout

```
crates/
  shapla-core/    models, formatting, calendar, quant, risk, backtest, research
  shapla-data/    providers, parsers, quality checks, SQLite cache
  shapla-geo/     HDX polygons, projection, choropleth, aliases
  shapla-ui/      themes, braille charts, candlesticks, treemap, map
  shapla-app/     TUI loop, key handling, fifteen page renderers
  shapla-quant/   JSON engine for Python
  shapla-etl/     bronze to silver to gold pipeline with lineage
bdquant/          Python bindings and end-to-end tests
services/api/     FastAPI service with metrics and OpenAPI
orchestration/    Airflow DAG for the daily pipeline
infra/            Terraform skeleton and AWS design
bdq-data/         versioned dataset with SHA-256 manifest
data/seed/geo/    curated EPZ, port and power plant CSVs
paper/            technical working paper
reports/          dated generated research report
site/             static HTML dashboard
docs/             architecture, sources, methodology and decisions
assets/logo/      the mascot logo
```

## Documentation

Start with the area you need.

- [Research blueprint](docs/RESEARCH_BLUEPRINT.md) and [বাংলা blueprint](docs/RESEARCH_BLUEPRINT_BN.md)
- [Methodology](docs/METHODOLOGY.md) and [Data dictionary](docs/DATA_DICTIONARY.md)
- [Data sources](docs/DATA_SOURCES.md) and [Regime sources](docs/REGIME_SOURCES.md)
- [ETL pipeline](docs/ETL_PIPELINE.md) and [AWS design](docs/AWS_DESIGN.md)
- [Data platform](docs/DATA_PLATFORM.md) and [Reproducibility](docs/REPRODUCIBILITY.md)
- [Generated report](reports/2026-11-30_index_research.md) and [Working paper](paper/2026-11-30_bangladesh_index_signals.md)
- [Related work](docs/RELATED_WORK.md) and [What did not work](docs/WHAT_DIDNT_WORK.md)
- [bdquant](bdquant/README.md), [bdq-data](bdq-data/README.md) and [static site](site/index.html)
- [Contributing](CONTRIBUTING.md), [Changelog](CHANGELOG.md) and [ADRs](docs/adr/)

## Release

The current release is [v0.1.0](https://github.com/swadhinbiswas/Shapla/releases/tag/v0.1.0). It contains the full terminal, the research engine, the ETL pipeline, the dataset, the Python library, the service, the working paper and the page gallery. Check the [changelog](CHANGELOG.md) for what is in it.

```bash
git clone --branch v0.1.0 git@github.com:swadhinbiswas/Shapla.git
```

## Checks

```bash
make check
```

That runs formatting, clippy with warnings as errors, all Rust tests, Python tests, dataset verification, ETL smoke tests and a release build. The current total is 96 Rust tests and 9 Python tests, all passing.

## Disclaimer

This project is educational research tooling. It is not investment advice. Market data can be delayed, incomplete or unofficial. Rule values are sourced, but recheck primary notices before relying on them. Past performance does not guarantee future results, and full capital loss is possible.
