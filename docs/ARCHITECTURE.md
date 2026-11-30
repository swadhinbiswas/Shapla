# Architecture

## The Elm Architecture (TEA)

`shapla-app` owns one `AppState`. Everything the user sees is a pure function of
that state (`view::render`), and every change goes through a small set of
handlers (`update::handle_key`, `update::apply_data`). The UI thread never does
network I/O.

```text
 keyboard ──▶ handle_key ──┐
                           ▼
                        AppState ──▶ view::render ──▶ Frame
                           ▲
 worker ── Msg::Data ──────┘
```

- **Model** — `AppState` in `crates/shapla-app/src/model.rs`. Pages, focus,
  selections, filters, notes, alerts, theme and the immutable `DataSet`.
- **Msg** — `Msg::Data(Box<DataSet>)` and `Msg::Refresh` on two tokio mpsc
  channels (worker→UI and UI→worker).
- **update** — `crates/shapla-app/src/update.rs`: key dispatch, command palette,
  search, drill-down, note editing, data application.
- **view** — `crates/shapla-app/src/view.rs` + `pages/*`: header, page dispatch,
  status bar and overlays. No mutation.

## Workers and providers

`run_worker` is generic over `P: DataProvider + Send + Sync + 'static`. It polls
on an interval, writes each snapshot to SQLite, and sends `Msg::Data` to the UI.
`r` sends `Msg::Refresh` for an immediate poll.

```rust
#[allow(async_fn_in_trait)]
pub trait DataProvider {
    fn name(&self) -> &'static str;
    async fn snapshot(&self) -> anyhow::Result<DataSet>;
}
```

- `OpenDataProvider` (default) — real RSS headlines + World Bank macro; no
  permission needed. Everything else is empty with an explicit health note.
- `MockProvider` — test fixtures only, never used by the shipped binary.
- `LiveProvider` (feature `live`) — overlays World Bank GDP and RSS headlines on
  the mock snapshot; failures silently fall back to mock values.
- `DseJsonProvider` (feature `dse-live`, flag `--dse-live`) — parses the DSE
  site's live JSON into real indices/instruments; every other domain stays mocked.
  Disabled by default because DSE's `robots.txt` disallows `/api`. The parser is
  tested against saved fixtures in `tests/fixtures/`, so no network is needed to
  verify it. `DataSet.live_prices` makes the UI label indicative values honestly.
- `BbProvider` (feature `bb-live`, flag `--bb-live`) — parses BB's USD/BDT and
  cross-rate tables into real FX rates; all other domains stay mocked. Gated
  because BB's `robots.txt` could not be retrieved.

Adding a real DSE scraper means implementing `DataProvider`, saving HTML/JSON
fixtures and parser tests, then selecting it in `main.rs`. The UI does not change.

## Cache and staleness

`shapla-data/src/cache.rs` stores the last good snapshot and notes in SQLite
(`~/.local/share/shapla/shapla.sqlite`). Startup renders from cache in well under
a second; refresh happens in the background. Every datum carries provenance
(`source`, `fetched_at`, `as_of`, `delayed`, `failed`) and panels derive a
freshness dot (green/amber/red).

`rusqlite::Connection` is `Send` but not `Sync`, so the worker opens the cache
*after* each `.await` and never holds it across an await point.

## Widgets (`shapla-ui`)

Everything is rasterised directly into the ratatui `Buffer`:

- **braille line chart** — Bresenham in a 2×4 subpixel grid per cell.
- **candlestick** — half-block/vertical-line bodies with a volume strip.
- **treemap** — recursive weight split along the longer axis; colour = change,
  area = turnover.
- **district map** — point-in-polygon over simplified district hexagons in the
  same braille subpixel grid, coloured by a teal→gold→red ramp.
- **panels** — rounded borders, thick border for focus, double border for modals.

Themes are TOML files embedded with `include_str!` and hot-swapped with `t`.

## Geometry (`shapla-geo`)

Real admin polygons from HDX COD-AB Bangladesh (CC BY-IGO) are simplified with
Douglas–Peucker, normalised into map space and embedded as
`assets/geo/bgd_admin_simplified.json` (~83 KB, 8 divisions + 64 districts).
`shapla-geo` lazily parses it once with `OnceLock`, canonicalises three spelling
differences (`Jashore`→`Jessore`, etc.), exposes division/district features and
layer-value helpers, and provides point-in-polygon hit testing. The UI widget
rasterises the real rings into the braille grid. GADM was rejected as a source
because its licence forbids redistribution.

GEO has three levels: divisions (mean of member districts), districts and
upazilas (507 admin-3 polygons). `v` cycles, `Enter` drills in and `Esc` steps
back. Upazila layer values and facts are deterministic indicative estimates
derived from the parent district, and the UI labels them as such. When no
district statistics feed exists, the choropleth uses real derived signals:
headline mention intensity per division/district, USGS quake count and
optional Open-Meteo station temperature. Division labels are drawn on the map
and the facts panel shows the selected division's real derived signals.

## Decision support (`shapla-core` + `shapla-app`)

- `sentiment::score` is a transparent lexicon scorer with phrase overrides
  ("inflation eases" positive, "circuit breaker" negative); no model is called.
- `brief::generate` derives the morning brief and exports from the same
  `DataSet` the UI renders, so the two cannot disagree.
- `alerts::parse/evaluate/check_all` handles `index:`, `rate:`, `price:`,
  `circuit:any` and `disclosure:any` rules. Firing is idempotent; alerts persist in SQLite.
- Screener filters, the watchlist and manual holdings persist in SQLite settings
  and holdings tables. `:filter`, `:sort`, `:buy` and `:sell` validate input
  (finite numbers, known tickers, non-negative positions) before saving.
- `shapla-app` is both a binary and a library; `examples/snapshot.rs` reuses the
  real renderer to generate the checked-in preview and CI smoke check.
- `shapla-app/src/export.rs` writes markdown, CSV and a text snapshot rendered
  through a `TestBackend` (no second layout implementation).
- AI summaries (`shapla-data/src/ai.rs`, feature `ai`) are opt-in via `--ai`
  and `OPENAI_API_KEY`, send headlines only, and are labelled in the UI.
- `RssProvider` (feature `rss`, flag `--rss`) fetches two verified English feeds
  and stores headlines only; fixtures cover both. Stale feed URLs in the
  generic `LiveProvider` were replaced with the same working endpoints.
- Index/FX line charts honour `[`/`]` and `+`/`-` by slicing the series;
  market holidays are loaded from `assets/holidays.toml`.
- Mouse support uses panel rectangles recorded by `view::render` into
  `AppState.panel_areas`. Clicks set focus from real hit-testing, the wheel
  moves selection and dragging a stock chart moves the crosshair. A test asserts
  recorded panel counts match each page's declared focus count.

## Quality

- No panics on bad data: parsers/indicators return empty values or typed errors.
- Responsive layouts: full ≥160×45, standard ≥120×35, compact ≥100×30, message below.
- Tests: unit tests per crate plus structural render tests of every page at
  three sizes and all overlays (`view::tests`).
- Refresh never replaces user-owned state: manual holdings and AI summaries are
  carried across provider snapshots, and sold-out positions are removed from
  SQLite rather than upserted. Demo prices advance on every snapshot so the
  terminal visibly moves. CSV import validates numbers and detects its header;
  malformed rows are skipped and counted.
- Robustness tests cover truncated/garbage parser fixtures, malformed alert
  conditions, non-finite thresholds and decimal rounding carry.
- Logs go to a rolling file in the data directory, never to the terminal.

## Decision workbench

- `analytics.rs` provides free-float, float-turnover, smart-money score, exit
  liquidity and net breakeven (brokerage + CDBL/exchange + AIT), ERP and regime
  classification. Missing feed inputs are `Option::None` and render as
  "unavailable" — no synthetic fundamentals.
- `:calc` / `:compare` open modal overlays; `:stress` applies explicit,
  auditable sector factors to real holdings, labelled as a scenario.
- `e` exports the current page through `export::kind_for_page` (brief, CSV,
  news markdown or screen text) into `<data-dir>/exports`.

## Configurable sources

`config.toml` can override `[[rss_feeds]]`, `worldbank_gdp_url`,
`worldbank_cpi_url` and `refresh_secs`. Providers accept these overrides via
`OpenDataProvider::with_sources` and `RssProvider::with_feeds`.

## GEO rasterisation

`point_in_rings` is allocation-free and upazila rendering is limited to the
selected district, keeping the 507-polygon map responsive.

## Testing

The `A` (Signal Analysis) page derives sentiment distribution, a sentiment
braille tape, topic heat and macro sparklines from real RSS headlines and World
Bank series. Command Center panels fall back to these derived views when an
exchange feed is unavailable, always labelled "derived" or "from headlines".

Beyond unit/structural tests: CLI flag-conflict tests, property-style tests for
formatters and indicators, and an `insta` snapshot of the stable Command Center
frame (the live clock line is excluded).

## Source catalog research

`crates/bdterm/` is a separate harvesting service with a source catalog
covering World Bank (7 indicators), IMF DataMapper, FRED, USGS earthquakes,
Open-Meteo weather, BB economic data, EPB/NBR/BSEC, HDX boundaries and more.
Shapla's combined provider currently consumes the open, verified subset
(DSE snapshot, BB FX/auctions/calendar, RSS, World Bank GDP/CPI/reserves/
remittance/FX/population/exports). The licensed adapter can carry any of the
remaining catalog sources when an operator supplies a feed URL.

## Freshness and alert lifecycle

`DataSet.as_of` carries the exchange-reported last trade time and is shown in
the header. Alerts auto-clear when their condition becomes false, so a later
crossing fires again; `:alerts reset` re-arms all rules manually.
`:unwatch SYM` removes a watchlist symbol and persists the change.

The sentiment tape is suppressed with an explicit "unavailable" message when
fewer than three headlines carry a lexical signal, so a flat zero series is
never presented as an analysis chart. The Decision Read panel uses compact
labels ("Feeds unavailable", "needs DS30 yield") to avoid overflow on narrow
terminals.

## Architecture diagram

```mermaid
flowchart TD
    SRC[Public feeds<br/>DSE · Bangladesh Bank · World Bank · IMF · RSS<br/>USGS · Open-Meteo] --> P[Provider traits + SQLite cache]
    SRC --> ETL[shapla-etl<br/>bronze → silver → gold<br/>lineage + quality gates]
    ETL --> CORE
    LIC[Licensed feed<br/>--licensed] --> P
    P --> DS[DataSet<br/>verified schema v2]
    DS --> CORE[shapla-core<br/>quant · risk · validation · signals<br/>backtest · research · dataset]
    CORE --> TUI[shapla-app TUI<br/>12 pages + Q + R]
    CORE --> JSON[shapla-quant JSON engine]
    JSON --> PY[bdquant Python library]
    CORE --> DATA[bdq-data v1<br/>CSV + SHA-256 manifest<br/>DuckDB to Parquet]
    CORE --> REPORT[Generated report + working paper]
    TUI --> PAPER[Hash-chained paper ledger]
```

Data flows one way: providers produce an immutable `DataSet`, pure functions
compute research from it, and three surfaces (TUI, Python, published artifacts)
render those results. No surface can invent a value the providers did not supply.

## Quant engine

`shapla-core/src/quant.rs` computes microstructure (participation, turnover
velocity, average ticket, VWAP proxy, breadth ratio/thrust), 10-day breadth
impulse (McClellan-style EMA), turnover z-scores, HHI liquidity concentration,
turnover-weighted sector analytics, per-symbol gap/intraday/range/close-position
decomposition, a composite cross-sectional score and circuit/floor candidates.
The `Q` page renders these as panels and charts. All inputs come from the DSE
snapshot; unavailable feeds yield `None` rather than estimates.

Research correctness details: participation uses the full listed universe
(`listed_count`, including halted/untraded symbols), sector returns are
turnover-weighted rather than simple averages, and the alpha liquidity input is
a true cross-sectional percentile of turnover. `:licensed` without a configured
URL now reports an explicit error instead of silently falling back.

## Research engine (BD Quant)

`shapla-core` now contains a full research stack alongside the live terminal:

- `backtest.rs` — dated, verified rule regimes from `config/regimes.yaml` with source IDs (see `REGIME_SOURCES.md`): tiered price-limit circuits, the temporary 3% lower band of 2024, brokerage/exchange/CDBL/IPF/AIT costs, capital-gains tax, commissions,
  AIT/CDBL fees, circuit-limit rejection, participation caps, linear price
  impact, long-only/T+2 settlement, category exclusion and a fill-reason log.
  `engine_self_test()` checks the engine against hand arithmetic.
- `risk.rs` — returns, Sharpe, Sortino, max drawdown with duration, historical
  VaR/ES, beta/correlation, higher moments, normal CDF/inverse and the Deflated
  Sharpe Ratio.
- `validation.rs` — walk-forward folds with an embargo, deterministic bootstrap
  confidence intervals and fee-sensitivity curves.
- `signals.rs` — momentum, short-term reversal, low volatility, rank-based
  Information Coefficient and cross-sectional z-scores.
- `shapla-data/src/quality.rs` — pure checks for impossible prices, volumes,
  ranges, circuit violations and malformed candle sequences; surfaced on the
  Sources & Health page.
- `research.rs` — loads SHA-256-sealed pre-registrations from
  `experiments/registry.yaml` and detects post-registration edits.

The `R` page renders the engine regime, the self-check, a risk lab driven only
by real index history, an adaptive walk-forward/DSR/bootstrap panel and the
experiment registry. Synthetic candles were removed from live data (ADR 0004);
history panels say "requires feed" instead of plotting generated prices.

See [RESEARCH_BLUEPRINT.md](RESEARCH_BLUEPRINT.md) for the programme,
[METHODOLOGY.md](METHODOLOGY.md) for formulas and
[FLAGSHIP_REPORTS.md](FLAGSHIP_REPORTS.md) for the three sealed questions.

## Verified rule values

`config/regimes.yaml` is verified as of 2026-11-29 and contains six dated
regimes spanning the 2021 tiered-circuit order, the April–August 2024 3%
downward limit, the CGT reform, the FY2025-26 AIT change and the July 2026
transfer of parameter-setting to the exchanges. Every regime lists the source
IDs supporting it; `docs/REGIME_SOURCES.md` maps each value to its primary URL.
The `R` page shows a `VERIFIED` badge and the full fee/circuit/settlement
schedule. No placeholder values remain.
