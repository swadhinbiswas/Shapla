Shapla Terminal: Bangladesh Intelligence TUI
Analysis, product design and a ready-to-paste build prompt for an AI coding agent (Rust + Ratatui)
1. Product vision
One-line pitch: A Bloomberg-style terminal for Bangladesh. One keyboard-driven screen where an elite group (fund managers, brokerage heads, bank treasurers, policy analysts, family offices) can see the market, the economy, the geography and the news, and make decisions fast.
Why a TUI works here:
• Fast, keyboard-first, runs over SSH, works on a cheap server or a laptop.
• Dense information with no browser tabs, no ads, no distraction.
• Feels like a professional trading terminal, which is the right brand for an elite audience.
Design principles
1.  Decision first. Every screen answers a question (What moved? Why? What is the risk? Where?).
2.  Density with calm. Many numbers, but strict alignment, a restrained palette and clear hierarchy.
3.  Keyboard only. Command palette, vim keys, number keys for pages. Mouse optional.
4.  Offline-tolerant. Local cache, so the last known data always renders, with a visible staleness badge.
5.  Honest data. Every panel shows its source, timestamp and delay status.
2. Users and the decisions they make
Persona
Core decisions
What they need on screen
Fund / portfolio manager
Buy, hold or sell; sector rotation
Index, sector heatmap, movers, valuation (P/E, NAV, EPS), dividend history, foreign flows
Brokerage head / dealer
Intraday risk, margin exposure, client flow
Live-ish prices, depth, turnover, circuit-breaker hits, block trades, halted scripts
Bank treasurer
Funding, FX and rate exposure
USD/BDT, T-bill/T-bond yields, call money rate, policy rate, reserves, remittance
Policy / macro analyst
Growth and inflation view
CPI, GDP, exports, imports, budget, credit growth, NPL ratio
Corporate / family office
Where to invest or expand
District-level maps, sector trends, regulatory news, IPO pipeline
3. Feature map (what the app must contain)
3.1 Capital markets
• DSE and CSE indices: DSEX, DSES, DS30, CASPI, CSE30; turnover, volume, trade count, advance/decline.
• Full instrument list: price, change, volume, value, 52-week range, category (A, B, N, Z), sector.
• Stock detail: candlestick chart, volume, SMA/EMA/RSI/MACD/Bollinger, fundamentals, dividend and bonus history, shareholding pattern, price-sensitive news, upcoming record dates and AGMs.
• Sector heatmap (treemap), top gainers/losers, most active by value, new 52-week highs/lows.
• Circuit-breaker and floor-price watch, Z-category and trading-halt list.
• IPO / rights / right-share calendar, BSEC approvals and enforcement orders.
• Mutual funds and ETFs: NAV vs market price, discount/premium.
• Screener: filter by P/E, P/B, dividend yield, sector, category, momentum.
• Watchlists, portfolio tracker (manual entry + CSV import), P&L, sector exposure, alerts.
3.2 Fixed income, banking and FX
• Treasury bill and bond auction results and yield curve.
• Policy rate, call money rate, SMART/lending rate, deposit rate, repo/reverse repo.
• USD/BDT and other major pairs (official and curb/kerb if a legitimate public source is found), forex reserves, remittance inflow, import/export data.
• Bank health: NPL ratio, capital adequacy, ADR, liquidity, bank-wise comparison.
• Savings certificates (Sanchayapatra) rates.
3.3 Macro and sector economy
• CPI inflation (general, food, non-food), GDP growth, balance of payments, budget (revenue, deficit), debt, credit growth.
• Garment (RMG) exports, remittance, power generation and gas supply, fuel price, key commodity prices (rice, sugar, edible oil, cement, steel).
• Compare Bangladesh against peers (India, Pakistan, Sri Lanka, Vietnam) using World Bank / IMF open data.
3.4 Geo intelligence (GEO)
• Bangladesh map with division, district and upazila drill-down.
• Choropleth layers: population, poverty, literacy, remittance by district, industrial zones, EPZ/SEZ, power plants, ports, bank branches, flood and cyclone risk, weather.
• Pins for company HQs, factories, plants, ports (Chattogram, Mongla, Payra), land ports, economic zones.
• Layer toggles and a side panel with district facts.
3.5 News, disclosures and regulation
• Aggregated English (and optional Bangla) business news via RSS, with ticker tagging and simple sentiment.
• DSE price-sensitive disclosures, BSEC notices, Bangladesh Bank circulars, NBR SROs (tax and duty changes), gazette notices.
• Event calendar: record dates, AGMs, board meetings, MPC meetings, budget dates, holidays, auction dates.
3.6 Decision tools
• Brief page: auto-generated morning brief (what changed overnight, today's calendar, top risks).
• Alerts: price, volume, circuit hit, new disclosure, yield or FX threshold.
• Notes: private markdown notes attached to a ticker, date or page.
• Export: CSV, PNG-style text snapshot, markdown brief.
• Optional: local-LLM or API-based summarizer for news and disclosures (behind a feature flag, clearly labelled as AI-generated).
4. Data source map
All sources below are public. Before building, verify each one's current URL, structure, terms of use and rate limits. Websites change often, and some exchanges restrict redistribution of data. Build every source behind a trait so it can be swapped for a licensed feed.
Domain
Source
Notes
Prices, indices, disclosures
Dhaka Stock Exchange (dsebd.org)
Latest share price, company pages, news, circuit breaker data. Free data is delayed; real-time is a paid feed.
Prices
Chittagong Stock Exchange (cse.com.bd)
Same categories as DSE.
Regulation
BSEC (bsec.gov.bd)
Notices, IPO approvals, enforcement.
Depository
CDBL
Investor accounts, settlement statistics.
Monetary, FX, banking
Bangladesh Bank (bb.org.bd)
Exchange rates, policy rate, reserves, remittance, T-bill auction, banking statistics, circulars.
Macro statistics
Bangladesh Bureau of Statistics (bbs.gov.bd)
CPI, GDP, census, labour, poverty.
Fiscal
Ministry of Finance, ERD, NBR
Budget, debt, revenue, SROs.
Trade
Export Promotion Bureau, NBR customs
Exports, imports by product and country.
Investment
BIDA, BEZA, BEPZA
FDI, economic zones, EPZ data.
Energy
BPDB, Petrobangla, BERC
Generation, gas, fuel price.
Weather and disaster
Bangladesh Meteorological Department, FFWC
Forecasts, flood and cyclone warnings.
Boundaries
HDX / GADM / BBS admin shapefiles
Division, district, upazila GeoJSON. Simplify before embedding.
International comparison
World Bank, IMF, ADB open data APIs
Stable JSON APIs, good for macro charts.
News
RSS from The Daily Star, The Business Standard, The Financial Express, Prothom Alo, others
Store headline, link and short snippet only; respect copyright.
Market conventions to hard-code:
• Currency BDT (৳). Display large numbers in lakh / crore (1,00,000 / 1,00,00,000) with a toggle for millions / billions.
• Timezone Asia/Dhaka (UTC+6). DSE and CSE trade Sunday to Thursday, roughly 10:00 to 14:30; Friday and Saturday are the weekend. Load holidays from a calendar file. Verify hours at build time.
• Price colours: green up, red down, neutral grey. Offer a colour-blind-safe alternative (blue / orange).
5. Information architecture (pages)
Number keys switch pages; : or Ctrl+P opens the command palette (for example :stock GP, :goto geo, :fx).
Key
Page
Purpose
1
Command Center
Single-screen overview: indices, movers, FX, rates, news, calendar
2
Markets
Index charts, advance/decline, heatmap, movers, active list
3
Stock
Deep dive on one ticker: chart, fundamentals, disclosures, peers
4
Screener
Filters and sortable result table
5
Fixed Income and FX
Yield curve, auctions, rates, USD/BDT, reserves
6
Macro
CPI, GDP, trade, budget, remittance, peer comparison
7
GEO
Map with layers and drill-down
8
News and Filings
News stream, disclosures, regulatory feed
9
Portfolio
Holdings, P&L, exposure, alerts
0
Calendar and Brief
Events, morning brief, notes
?
Help
Key bindings
S
Sources and Health
Each data source: last fetch, latency, errors
6. Visual design
6.1 Look and feel
• Style: dark terminal, deep green-black background (a nod to the national flag), with gold and teal accents. Think "Bloomberg meets Tokyo Night".
• Theme tokens (24-bit truecolor, with a 256-colour fallback):
    ◦ Background #0B1210, panel #101A17, border #1F2E29, focused border #2FBF8F
    ◦ Text #D7E3DE, muted #7E918A, accent gold #E5B94B, accent teal #2FBF8F
    ◦ Up #3DDC84, down #FF5C6C, neutral #8A9A94, warning #F2A93B, info #5BA8FF
• Themes: shapla-dark (default), paper-light, high-contrast, colorblind. All themes live in TOML files.
• Typography rules: right-align numbers, use tabular alignment, bold only for tickers and headers, dim for secondary info.
• Borders: rounded for panels, thick for the focused panel, double only for modal dialogs.
• Motion (subtle): price cells flash briefly on change; smooth sparkline scroll; fade-in for page transitions (use tachyonfx or a custom tween). Provide --no-animation.
6.2 Chart rendering techniques
• Line / area / sparklines: Ratatui Chart, Sparkline, and braille dots for smooth curves.
• Candlesticks: custom widget using half-block characters (▀ ▄ █) and thin vertical lines; volume bars underneath.
• Heatmap treemap: custom squarified-treemap widget, cell colour by % change, cell area by market cap or turnover.
• Yield curve and bar charts: BarChart plus custom braille lines.
• Map: Ratatui Canvas with braille markers; polygons drawn from embedded simplified GeoJSON; choropleth fill via half-block raster for district shading.
• Optional graphics: if the terminal supports Kitty / Sixel / iTerm2 images, use ratatui-image for crisp charts and the map, with automatic fallback to character rendering.
6.3 Layout mockups
Page 1: Command Center
┌ SHAPLA ─ Bangladesh Intelligence ─ Sun 29 Nov 2026 11:42 BST ─ DSE ● OPEN ─ data: 15m delay ──────┐
│ DSEX 5,412.30 ▲0.42%  DS30 2,031.8 ▲0.31%  CASPI 14,980 ▲0.27%  USD/BDT 122.50  Policy 10.00%   │
├──────────────────────────────────┬──────────────────────────────┬────────────────────────────────┤
│ DSEX  intraday (braille chart)   │ Sector heatmap (treemap)      │ Top movers                      │
│  ╭──╮    ╭─╮                     │ ┌Bank──────┬Pharma──┐         │ ▲ BRACBANK  +9.8%  ৳ 52.1      │
│ ─╯  ╰────╯ ╰──╮                  │ │ +0.6%    │ −0.2%  │         │ ▲ SQURPHARMA +6.2% ৳ 214.0     │
│               ╰─                 │ ├──────┬───┴──┬─────┤         │ ▼ XYZ        −7.1% ৳ 18.4      │
│ Vol ▁▂▃▅▇▆▃▂                     │ │Telco │Power │Cem. │         │ ...                             │
├──────────────────────────────────┼──────────────────────────────┼────────────────────────────────┤
│ Rates and FX (sparklines)        │ News and Filings (live)       │ Calendar (next 7 days)          │
│ T-bill 91d  9.4% ▁▂▃▃▄           │ 11:30 BSEC approves IPO of …  │ Mon  MPC meeting                │
│ Call money  9.9% ▃▃▃▄▄           │ 11:12 [PSI] GP: board meeting │ Tue  Record date: SQURPHARMA   │
│ Reserves  $26.1B ▇▆▆▅▅           │ 10:55 CPI Oct: 8.9% (prev …)  │ Thu  T-bill auction             │
├──────────────────────────────────┴──────────────────────────────┴────────────────────────────────┤
│ 1 Home 2 Mkts 3 Stock 4 Scr 5 FI/FX 6 Macro 7 Geo 8 News 9 Port 0 Cal   : cmd  / search  ? help   │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
Page 7: GEO
┌ GEO ─ Layer: Remittance per capita ─ Level: District ───────────────────────────────────────────┐
│                                          │ Sylhet District                                       │
│         (braille map of Bangladesh        │ Population   3.7M       Remittance  ৳ 61,000 pc       │
│          with choropleth shading,         │ Bank branches  412       Power plants  3               │
│          cursor on a district)            │ Key sectors: tea, gas, remittance                     │
│                                          │ Linked stocks: tea companies, banks HQ there          │
│                                          │ ───────────────────────────────────────────────────── │
│  Layers: [x] Remit [ ] Pop [ ] EPZ/SEZ   │ Mini chart: remittance trend 2018–2026 ▁▂▃▅▆▇        │
│  [ ] Ports [ ] Power [ ] Flood risk      │ Weather: 29°C, partly cloudy, rain 20%                │
└──────────────────────────────────────────┴───────────────────────────────────────────────────────┘
6.4 Interaction model
• Global: 1–0 pages, Tab / Shift+Tab cycle panels, h j k l or arrows move, Enter drill in, Esc back, / fuzzy search tickers and pages, : command palette, r refresh, t cycle theme, q quit.
• Charts: [ ] change timeframe (1D, 5D, 1M, 6M, 1Y, 5Y), c toggle chart type, i indicators menu, + - zoom, ← → pan, crosshair on x.
• Tables: s sort, f filter, Space select, w add to watchlist, Enter open stock.
• Mouse (optional): click panels, scroll lists, drag chart.
• Accessibility: every colour signal also carries a symbol (▲ ▼); all themes meet contrast targets.
7. Technical architecture (Rust)
7.1 Crate stack
Need
Crates
TUI
ratatui, crossterm, tachyonfx (effects), ratatui-image (optional), tui-textarea, tui-input
Async runtime
tokio, tokio-util, futures
HTTP and parsing
reqwest (rustls), scraper, serde, serde_json, csv, quick-xml / feed-rs for RSS
Storage
rusqlite or sqlx (SQLite) for cache and portfolio; duckdb optional for analytics
Time and money
chrono, chrono-tz, rust_decimal
Indicators
ta or custom SMA/EMA/RSI/MACD/Bollinger
Geo
geojson, geo, geo-types, rstar (hit testing)
App plumbing
clap, serde + toml config, directories, color-eyre, tracing + tracing-appender, nucleo (fuzzy search)
Testing
insta (snapshot UI tests), wiremock, proptest
7.2 Architecture pattern
• The Elm Architecture (TEA): Model (all state), Msg (events), update() (pure), view() (render). One central message bus (tokio::mpsc).
• Actors / workers: one async task per data domain (market, fx, macro, news, geo, weather). Each polls on its own schedule, writes to SQLite, and sends Msg::DataUpdated(domain) to the UI. The UI thread never blocks on network.
• Provider traits: MarketDataProvider, FxProvider, MacroProvider, NewsProvider, GeoProvider. Implementations: DseWebProvider, CseWebProvider, BbProvider, WorldBankProvider, plus MockProvider for offline demo and tests.
• Cache and staleness: every record stores source, fetched_at, as_of. Panels show a coloured freshness dot: green fresh, amber stale, red failed.
• Rendering: 30 FPS cap, redraw only on state change or animation tick; reusable Widget components in a ui/widgets module.
7.3 Workspace layout
shapla/
├─ Cargo.toml                (workspace)
├─ crates/
│  ├─ shapla-core/           domain models, indicators, formatting (lakh/crore), calendar
│  ├─ shapla-data/           providers, scrapers, parsers, scheduler, SQLite cache
│  ├─ shapla-geo/            GeoJSON loading, simplification, layers, hit testing
│  ├─ shapla-ui/             theme, widgets (candlestick, treemap, map, heatmap, tables)
│  └─ shapla-app/            TEA loop, pages, keymap, command palette, config
├─ assets/                   simplified GeoJSON, holiday calendar, ticker–sector map, themes/*.toml
├─ tests/                    snapshot tests, parser fixtures (saved HTML/JSON)
└─ docs/                     data-source notes, licensing notes, architecture
7.4 Quality bar
• No panics on bad data; parsers return typed errors; every scraper has saved fixtures and tests.
• Graceful terminal resize and a minimum-size message (suggest 160×45; adapt down to 100×30 with a compact layout).
• Startup under one second using cached data; background refresh after.
• --demo mode with mock data, so the app can be shown without internet.
8. Roadmap
Phase
Scope
Result
0
Workspace, theme, TEA loop, mock data, Command Center layout
Beautiful shell that runs offline
1
DSE/CSE market provider, Markets and Stock pages, charts, watchlist
Usable market terminal
2
FX, rates, Bangladesh Bank, Macro page, World Bank charts
Economy view
3
GEO page with district map, layers, drill-down
Signature feature
4
News and Filings, calendar, alerts, notes, morning brief
Decision support
5
Portfolio, screener, export, optional AI summaries, plugin API
Elite workflow
6
Hardening: tests, packaging (single binary, Homebrew/apt/Docker), docs
Release
9. Risks and how to handle them
• Data licensing and terms of use. Exchange and government websites may restrict automated access or redistribution. Read each site's terms; use polite polling (cache, back-off, identify the client); keep provider traits so a licensed feed can replace scrapers. Display a clear "data delayed / unofficial" notice.
• Fragile scrapers. Pages change. Keep fixtures, CI parser tests, and a Sources and Health page that exposes breakage immediately.
• Not investment advice. Add a persistent disclaimer in Help and on exports.
• Bangla text. Most terminals do not shape Bangla conjuncts reliably. Ship English as the default, store Bangla names as data, and offer a Bangla toggle flagged as experimental.
• Security. The portfolio file and notes are local and optionally encrypted; no telemetry by default; API keys are read from environment or an OS keychain.
10. Master build prompt (paste into your AI coding agent)
ROLE
You are a senior Rust engineer and TUI designer. Build "Shapla", a production-quality, visually stunning terminal application: a Bloomberg-style intelligence hub for Bangladesh's capital markets, banking, macro economy, news and geography. Target users are elite decision makers (fund managers, brokers, bank treasurers, policy analysts).

TECH CONSTRAINTS
- Rust (stable, edition 2021 or later), Cargo workspace with crates: shapla-core, shapla-data, shapla-geo, shapla-ui, shapla-app.
- ratatui + crossterm for the UI; tokio for async; reqwest (rustls) + scraper + serde for data; rusqlite or sqlx (SQLite) for cache and portfolio; chrono + chrono-tz (Asia/Dhaka); rust_decimal for money; geojson + geo + rstar for maps; nucleo for fuzzy search; clap for CLI; toml config; color-eyre + tracing for errors and logs; insta for UI snapshot tests; optional tachyonfx for animation and ratatui-image for Kitty/Sixel graphics with automatic fallback.
- Architecture: The Elm Architecture (Model / Msg / update / view) with a tokio mpsc message bus. One async worker per data domain (market, fx, macro, news, geo, weather) that polls on its own schedule, writes to the SQLite cache, and emits Msg::DataUpdated. The UI never blocks on network. All data access goes through provider traits (MarketDataProvider, FxProvider, MacroProvider, NewsProvider, GeoProvider) with real implementations plus a MockProvider used by `--demo`.

DATA (public sources only; verify each source's current structure and terms before coding the parser; respect robots.txt, rate-limit, cache, and identify the client)
- Markets: Dhaka Stock Exchange (dsebd.org) and Chittagong Stock Exchange (cse.com.bd): indices DSEX, DSES, DS30, CASPI, CSE30; latest prices; company fundamentals; dividends; price-sensitive news; circuit breakers.
- Regulation: BSEC notices, IPO approvals.
- Bangladesh Bank: exchange rates, policy rate, call money, T-bill/T-bond auctions, reserves, remittance, banking statistics, circulars.
- BBS: CPI, GDP, labour, census. NBR/Finance Ministry: budget, SROs. EPB: exports.
- World Bank / IMF / ADB open APIs for peer comparisons.
- BMD and FFWC for weather and flood warnings.
- News via RSS from major Bangladeshi business outlets (store headline, link, short snippet only).
- Boundaries: simplified GeoJSON for divisions, districts and upazilas, embedded with include_bytes!.
Every record stores source, fetched_at and as_of. Every panel shows source and a freshness dot (green fresh, amber stale, red failed).

LOCALE RULES
- Currency BDT (৳). Format numbers in lakh/crore (1,00,000 / 1,00,00,000) with a toggle for million/billion.
- Timezone Asia/Dhaka. Market week is Sunday to Thursday, about 10:00 to 14:30 (make hours and holidays configurable). Show market status OPEN / CLOSED / PRE-OPEN in the header.

PAGES (switch with keys 1-9, 0; S for sources)
1 Command Center: header ticker strip (indices, USD/BDT, policy rate), intraday index chart, sector treemap heatmap, top movers, rates and FX sparklines, live news and filings, 7-day calendar.
2 Markets: index charts with timeframes, advance/decline gauge, heatmap, gainers, losers, most active by value, 52-week highs/lows, circuit-breaker watch.
3 Stock: candlestick + volume chart, SMA/EMA/RSI/MACD/Bollinger toggles, fundamentals (EPS, NAV, P/E, P/B, yield), dividend and bonus history, shareholding, disclosures, peer comparison.
4 Screener: filter builder (sector, category, P/E, P/B, yield, momentum) with sortable results.
5 Fixed Income and FX: yield curve, auction results, policy and call rates, USD/BDT history, reserves, remittance.
6 Macro: CPI (general/food/non-food), GDP, trade balance, budget, credit growth, NPL; peer-country comparison.
7 GEO: braille Canvas map of Bangladesh with division/district/upazila drill-down, choropleth layers (population, poverty, remittance, EPZ/SEZ, ports, power plants, bank branches, flood risk, weather), cursor selection with a side panel of district facts and linked listed companies.
8 News and Filings: merged stream with ticker tags, filters, simple sentiment, and an optional feature-flagged AI summary clearly labelled AI-generated.
9 Portfolio: holdings, P&L, sector exposure, alerts (price, volume, disclosure, FX/yield threshold); CSV import/export.
0 Calendar and Brief: record dates, AGMs, MPC, auctions, holidays, a generated morning brief, and markdown notes attached to tickers.
S Sources and Health: per-source last fetch, latency, error count, retry.

DESIGN SYSTEM
- Default theme "shapla-dark": background #0B1210, panel #101A17, border #1F2E29, focus border #2FBF8F, text #D7E3DE, muted #7E918A, gold accent #E5B94B, teal accent #2FBF8F, up #3DDC84, down #FF5C6C, warning #F2A93B, info #5BA8FF. Additional themes: paper-light, high-contrast, colorblind (blue/orange). Themes are TOML files, hot-swappable with `t`. Provide a 256-colour fallback.
- Rounded borders for panels, thick for the focused panel, double only for modals. Right-align and tabular-align numbers; every colour signal also uses a symbol (▲ ▼).
- Custom widgets in shapla-ui: CandlestickChart (half-block characters), Treemap (squarified, colour = % change, area = value), BrailleMap (Canvas + polygon fill), Sparkline row, YieldCurve, Gauge, FreshnessDot, StatusBar, CommandPalette, Toast, Modal. Subtle animations: price flash on change, smooth sparkline scroll, page fade; disable with --no-animation.
- Responsive layouts: full (>=160x45), standard (>=120x35), compact (>=100x30); below that, show a friendly resize message.

INTERACTION
- Keys: 1-0 pages; Tab/Shift+Tab panel focus; hjkl/arrows move; Enter drill-in; Esc back; / fuzzy search tickers and pages; : command palette (e.g. :stock GP, :goto geo, :fx, :theme); r refresh; t theme; ? help; q quit.
- Charts: [ ] timeframe (1D 5D 1M 6M 1Y 5Y), c chart type, i indicators, +/- zoom, arrows pan, x crosshair.
- Tables: s sort, f filter, Space select, w watchlist, Enter open.
- Mouse support is optional but implemented for focus, scroll and chart drag.

QUALITY REQUIREMENTS
- No panics on bad data; typed errors; graceful terminal resize; startup under 1 second from cache; redraw only on change or animation tick, capped at 30 FPS.
- Every scraper has saved HTML/JSON fixtures and unit tests. UI has insta snapshot tests for each page at three sizes.
- `--demo` runs fully offline with realistic mock data. `--config` path option. Logs to a file, never to the terminal.
- Persistent disclaimer in Help and exports: data may be delayed or unofficial; not investment advice.
- Clean docs: README with screenshots (asciinema/VHS tape), data-source notes with licensing caveats, architecture overview.

PROCESS
1. Start with Phase 0: scaffold the workspace, theme system, TEA loop, MockProvider, and the full Command Center page with all widgets rendering demo data. Show me the result before continuing.
2. Then proceed phase by phase: Phase 1 market data (DSE/CSE) + Markets + Stock pages; Phase 2 FX/rates/macro; Phase 3 GEO; Phase 4 news/filings/calendar/alerts/brief; Phase 5 portfolio/screener/export; Phase 6 hardening and packaging.
3. After each phase: run cargo fmt, cargo clippy -D warnings, cargo test; summarise what changed, what is mocked versus real, and known gaps.
4. When a data source's structure or terms are unclear, say so, build behind the provider trait with a mock, and flag it instead of guessing.
11. How to use this with an AI agent
1.  Paste the master prompt into a coding agent (Claude Code works well for multi-crate Rust projects) and let it do Phase 0 only.
2.  Review the demo screens, then give feedback on layout and colours before moving on.
3.  Add real data one provider at a time. For each, ask the agent to first inspect the live page, save fixtures, then write the parser.
4.  Keep the licensing and terms-of-use check as a standing task. For a commercial or elite-client product, plan to move from scraping to licensed exchange feeds.
If you want, I can also write a separate prompt for just the GEO page, the treemap and candlestick widgets, or a detailed database schema.
