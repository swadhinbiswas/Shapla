# Shapla Terminal

<p align="center">
  <img src="assets/logo/shapla-mascot.png" alt="Shapla mascot" width="180">
</p>

A Bloomberg-style terminal for Bangladesh markets, built for research. The terminal is the main dashboard. Everything else in this repo, the Python library, the dataset, the static site, the report and the working paper, comes from the same engine and the same data. If a number appears on the website or in a report, it started right here in the TUI.

One keyboard-driven screen for capital markets, banking, macro economy, geography, news and decisions.

```
 SHAPLA | Bangladesh Intelligence | Sun 29 Nov 11:42 BST | DSE OPEN | data: REAL / OPEN DATA
 INDICES   DSEX 5,412.30 +0.42%   DS30 2,031.80 +0.31%   USD/BDT 122.50
 +--------------------------+---------------------------+----------------------+
 | DSEX intraday (braille)  | Sector heatmap (treemap)  | Top movers           |
 +--------------------------+---------------------------+----------------------+
 | Rates & FX | News | Calendar | 1-0 pages | / find | : cmd | q quit          |
 +-----------------------------------------------------------------------------+
```

## Screenshots

The whole terminal, rendered from committed real fixtures:

![Shapla demo](docs/shapla.gif)

A single image with all 15 pages is in [docs/screenshots/contact-sheet.png](docs/screenshots/contact-sheet.png). Individual page PNGs and the plain text captures live in `docs/screenshots/`. Regenerate them with `./packaging/screenshots.sh`.

## Where things live

The repo is at `git@github.com:swadhinbiswas/Shapla.git`.

The terminal is built with Rust and ratatui. There are seven workspace crates plus a Python package, an API service, an ETL binary and deployment files.

```
crates/
  shapla-core/    models, formatting, calendar, indicators, quant, risk, backtest
  shapla-data/    provider traits, live and cached providers, quality checks, cache
  shapla-geo/     HDX polygons, projection, choropleth, aliases
  shapla-ui/      nine themes, braille charts, candlesticks, treemap, map, panels
  shapla-app/     the TUI loop, key handling and 15 page renderers
  shapla-quant/   JSON engine used by the Python library
  shapla-etl/     bronze to silver to gold pipeline with lineage
bdquant/          Python bindings and end-to-end tests
services/api/     FastAPI service with Prometheus metrics and OpenAPI
orchestration/    Airflow DAG for the daily pipeline
infra/            Terraform skeleton and AWS design
bdq-data/         versioned dataset with SHA-256 manifest
paper/            working paper from real data
reports/          dated generated research reports
site/             published static HTML dashboard
assets/logo/      mascot logo
docs/screenshots/ rendered page gallery
data/seed/geo/    curated EPZ, port and power plant CSVs
docs/             architecture, data sources, methodology and decisions
assets/themes/    nine TOML themes
```

## What it does now

This is a working v0.1.0. The default provider is a combined real feed: DSE snapshot for prices, indices, movers and breadth, Bangladesh Bank rates, RSS headlines and World Bank macro. DSE data is delayed and unofficial, and its robots.txt disallows `/api`, so that provider is opt-in behind `--dse-live` and needs permission from the exchange. CSE is not reachable from a stable public API right now.

The rule parameters in `config/regimes.yaml` are verified and sourced from BSEC, DSE, CDBL and NBR notices. There are six dated regimes, with real fee rates, tiered price limits and T+2 or T+3 settlement. There are no placeholder numbers anywhere in the research path.

No synthetic market data is shown in the live app. If a feed is missing, the panel says so. Generated values appear only in clearly labelled unit test fixtures.

## Run it

```bash
cargo build --release
./target/release/shapla-app
```

Recommended terminal size is 160x45. It adapts down to 100x30 and shows a resize message below that.

Useful flags:

| Flag | What it does |
| --- | --- |
| `--offline` | Use only the cached snapshot, no network |
| `--live` | Enable providers built with the `live` feature |
| `--dse-live` | Opt into the DSE JSON provider, needs `dse-live` and permission |
| `--bb-live` | Opt into Bangladesh Bank FX, needs `bb-live` |
| `--rss` | Fetch live RSS headlines only, needs `rss` |
| `--licensed` | Use a licensed feed for fundamentals, depth and actions |
| `--config PATH` | Load a TOML config file |
| `--data-dir PATH` | Set the cache, notes and log directory |
| `--no-anim` or `--no-animation` | Turn off animation |
| `--import CSV` | Import `symbol,quantity,avg_cost` holdings |
| `--once all` | Run the dataset, report, site and paper ledger without the TUI |

For the headless pipeline:

```bash
./target/release/shapla-app --data-dir /tmp/shapla-daily --dse-live --once all
```

## Keys

| Key | Action |
| --- | --- |
| `1` to `0` | Command Center, Markets, Stock, Screener, FX/FI, Macro, GEO, News, Portfolio, Calendar |
| `A` | Signal Analysis |
| `Q` | Quant Workbench |
| `R` | BD Quant Research |
| `S` | Sources and Health |
| `Tab` | Cycle panel focus, the focused panel has a thick border |
| `h j k l` or arrows | Move selection, pan charts |
| `Enter` | Open a stock, or drill down on GEO |
| `Esc` | Back one level on GEO, otherwise Command Center |
| `/` | Fuzzy ticker search |
| `:` | Command palette, try `stock GP`, `goto geo`, `fx`, `theme dark`, `watch GP`, `paper`, `report`, `note`, `quit` |
| `[` `]` | Chart timeframe |
| `c`, `i`, `+`, `-`, `x` | Chart type, indicators, zoom, crosshair |
| `s`, `f` | Sort or filter tables |
| `e` | Export the current page to `exports/` |
| `a` | Arm or mute the selected alert on Portfolio |
| `w` | Add to watchlist |
| `Ctrl+N` | Edit a note for the selected ticker |
| `r`, `t`, `m` | Refresh, theme, number mode |
| `?` | Help and disclaimer |
| `q` | Quit |

On the GEO page, keys `1` to `9` toggle map layers instead of switching pages. `v` cycles division, district and upazila. `Enter` drills down and `Esc` goes back.

### Commands worth knowing

`:alert LABEL|condition` adds a persistent rule, for example `:alert DSEX 5500|index:DSEX > 5500`. Supported forms are `index:`, `rate:` and `price:` with `>` or `<`, plus `circuit:any` and `disclosure:any`. Alerts fire whenever data updates.

`:export brief|holdings|watchlist|instruments|news|screen` writes markdown, CSV or a text snapshot into `<data-dir>/exports/`.

`:calc SYM BDT` opens the friction calculator. `:compare S1 S2` compares two tickers. `:stress tbill|fx|bank|off` applies an explicit scenario to real holdings, not a forecast.

`:paper` seals today's signals into the hash-chained ledger. `:report` writes the Markdown study. `:dataset` exports the versioned dataset. `:site` writes the static dashboard.

AI summaries are off by default. Build with `--features ai`, pass `--ai` and set `OPENAI_API_KEY`, then run `:ai`. Only headlines are sent, and the panel labels the output as AI-generated.

## The pages

1. **Command Center**: index strip, braille curve, sector treemap, movers, rates, news tape and calendar. Derived panels are labelled.
2. **Markets**: index charts, advance and decline gauge, heatmap, most active, movers.
3. **Stock**: candlesticks with volume, SMA overlay, fundamentals, disclosures and peers.
4. **Screener**: filters for sector, category, P/E and yield, with a sortable table.
5. **Fixed Income and FX**: yield curve, auctions, policy rates, USD/BDT chart and reserves.
6. **Macro**: CPI, GDP, trade and credit series with peer comparison.
7. **GEO**: braille choropleth on real HDX polygons, drill down to district and upazila, nine layers with source and freshness, weather for all eight divisions, and alias aware headline matching.
8. **News and Filings**: RSS headlines, disclosures, sentiment and trending tags.
9. **Portfolio**: holdings, P&L, exposure, alerts and notes.
10. **Calendar and Brief**: events and a data driven morning brief.
11. **Sources and Health**: freshness, latency and errors per source.
12. **Help**: keys, themes and the disclaimer.
13. **Signal Analysis** (`A`): breadth momentum, sentiment, stress scenarios.
14. **Quant Workbench** (`Q`): microstructure, breadth impulse, concentration, alpha scores and circuit risk.
15. **BD Quant Research** (`R`): backtest engine, self check, risk lab, validation, experiment registry and paper ledger status.

## Design choices

Deep green-black background, gold and teal accents, tabular numbers, and arrows so colour is never the only signal. Nine themes live in `assets/themes/` and hot swap with `t`.

BDT is formatted in lakh and crore by default. Press `m` for international grouping. Times are Asia/Dhaka, UTC+6. Market hours live in `shapla-core/src/market.rs`.

GEO boundaries are real simplified HDX COD-AB Bangladesh polygons under CC BY-IGO, embedded as a small asset and attributed on screen. GADM was rejected because its licence does not allow redistribution.

## Research and data engineering docs

Start here depending on what you need.

- [Research blueprint](docs/RESEARCH_BLUEPRINT.md) and [বাংলা blueprint](docs/RESEARCH_BLUEPRINT_BN.md)
- [Methodology](docs/METHODOLOGY.md) for the exact formulas
- [Regime sources](docs/REGIME_SOURCES.md) for the verified rule values
- [Flagship reports](docs/FLAGSHIP_REPORTS.md) for the three registered questions
- [Generated report](reports/2026-11-30_index_research.md) for the real study and its negative result
- [Working paper No. 1](paper/2026-11-30_bangladesh_index_signals.md)
- [Data dictionary](docs/DATA_DICTIONARY.md) for field by field mapping
- [Data sources](docs/DATA_SOURCES.md) for feeds, terms and caveats
- [ETL pipeline](docs/ETL_PIPELINE.md) for bronze, silver and gold
- [AWS design](docs/AWS_DESIGN.md) for the production deployment plan
- [Data platform](docs/DATA_PLATFORM.md) for how the repo maps to a data engineering role
- [Related work](docs/RELATED_WORK.md) and [What did not work](docs/WHAT_DIDNT_WORK.md)
- [Reproducibility](docs/REPRODUCIBILITY.md) for verification steps
- [bdquant](bdquant/README.md), [bdq-data](bdq-data/README.md) and [static site](site/index.html)
- [Contributing](CONTRIBUTING.md), [Changelog](CHANGELOG.md) and [ADRs](docs/adr/)
- [Architecture](docs/ARCHITECTURE.md) and [packaging](docs/PACKAGING.md)

## Checks

```bash
make check
```

That runs formatting, clippy with warnings as errors, Rust tests, Python tests, dataset verification, ETL smoke tests and a release build. The current total is 96 Rust tests and 9 Python tests, all passing.

## Deployment

Local Docker and packaging recipes are in [docs/PACKAGING.md](docs/PACKAGING.md). The production AWS design is in [docs/AWS_DESIGN.md](docs/AWS_DESIGN.md), with the Terraform skeleton under `infra/terraform/`. The DAG in `orchestration/dags/` defines the daily schedule.

## Disclaimer

This is educational research tooling, not investment advice. Market data can be delayed, incomplete or unofficial. Rule values are sourced, but you should re-check primary notices before relying on them. Past performance does not guarantee future results, and full capital loss is possible.
