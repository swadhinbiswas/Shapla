# Data dictionary

Every field consumed by Shapla, where it comes from and where it is displayed.
Fields marked *unused* are present in the feed but intentionally not rendered
because they duplicate another field or have no decision value.

## DSE live snapshot — `GET /api/live/snapshot`

| Feed path | Meaning | `DataSet` field | UI |
| --- | --- | --- | --- |
| `index-history?code=…&range=1Y` | 239 daily closes + date labels for DSEX, DS30, DSES | `indices[].history`, `indices[].history_dates` | risk lab, validation, generated report |
| `market.indices[].value` | index level | `indices[].value` | header, Command Center |
| `market.indices[].key` | index code | `indices[].symbol` | header ticker strip |
| `market.indices[].change` / `.percent` | absolute / % change | `indices[].change_pct` | header, Markets |
| `market.indices[].prev` | previous close | *unused* (percent already provided) | — |
| `market.totals.trades` | session trade count | `total_trades` | Quant microstructure, avg ticket |
| `market.totals.volume` | session share volume | `total_volume` | Quant VWAP proxy |
| `market.totals.turnover` | turnover, million BDT | `indices[].turnover` (×1e6) | turnover, velocity, liquidity |
| `market.totals.marketCap` | market cap BDT | `market_cap_bdt` | Quant velocity |
| `market.totals.tradeTime` | last trade timestamp | `as_of` | header "as of" badge |
| `market.breadth.advanced/declined/unchanged/traded` | breadth | `breadth` | Markets gauge, Quant, brief |
| `market.session.phase` | open/closed/pre-open | `session_phase` | header status |
| `market.session.tradingDay` | trading-day flag | `trading_day` | snapshot only |
| `market.session.date` / `.sessionDate` | calendar / session date | `session_date` | Command Center badge |
| `market.session.next.*` | next session timings | `next_session` | Calendar/Brief |
| `market.movers.gainers/losers` | top 10 each (code, ltp, open, high, low, percent) | `movers` | Command Center, Markets |
| `market.topMovers.cp/ol` | second mover view (code, closep, ycp, high, low, pct) | `movers` (extra entries) | mover lists |
| `market.dailyTotals[]` | 10-day turnover, volume, trades, A/D/U | `turnover_history`, `daily_adv`, `daily_dec` | breadth impulse, z-score |
| `market.previousSession` | prior session stats | `prev_session` | Morning Brief comparison |
| `prices.rows[].code` | ticker | `instruments[].symbol` | Screener, Stock |
| `.ltp` / `.ycp` | last / previous close | `price`, `prev_close` | gap & intraday decomposition |
| `.open/.high/.low/.close` | session OHLC | `open`, `day_high`, `day_low` | day range, Quant |
| `.volume/.value/.trades` | shares, turnover, trade count | `volume`, `turnover` (×1e6), `trade_count` | liquidity, avg ticket |
| `.percent` | % change | `change_pct` | everywhere |
| `.category/.board/.assetType` | category/board/asset | `category` (MF/ETF normalised) | Screener filters |
| `.sector` | sector | `sector`, derived `sectors[]` | heatmap, exposure |

Derived sector summaries use **turnover-weighted** returns; total market cap,
trade count and volume are used for microstructure ratios.

## Other providers

| Source | Fields | UI |
| --- | --- | --- |
| Bangladesh Bank FX table | USD/BDT + 9 cross rates | Rates & FX, FX stress |
| BB treasury auctions | 91D/182D/364D/2Y-20Y cut-off yields | yield curve, `tbill_364d` |
| BB auction calendar | future auction dates | Calendar |
| BB wage-earner remittance | monthly/FY USD M and BDT Bn | Macro, Analysis |
| World Bank open API | GDP, CPI, official FX, reserves, remittance, population, exports % GDP | Macro, Analysis, peers |
| IMF DataMapper | GDP, CPI, current account, government debt | Macro (when reachable) |
| Open-Meteo | 5-city hourly temperature/precipitation | GEO markers, facts |
| USGS | regional earthquakes | Analysis, GEO risk note |
| RSS (TBS, Daily Star) | headline, link, timestamp, topical tags | News, sentiment, topic heat |
| HDX COD-AB | 8 divisions / 64 districts / 507 upazilas | GEO polygons |

## Formulas

See `docs/ARCHITECTURE.md` → Quant engine, `docs/METHODOLOGY.md` and
`crates/shapla-core/src/quant.rs`. Trading frictions and price-limit regimes
are sourced in `docs/REGIME_SOURCES.md`.
All formulas use only fields above; unavailable inputs return `None`.

## Not in any public feed

Level-2 depth, per-stock EPS/NAV/P/E, dividends and corporate actions, official
district-level statistics, and per-stock daily history. These are filled only
by the `--licensed` adapter (`docs/LICENSED_FEED.md`). `DataSet::candles` is
never synthesised — it stays empty until a real history feed supplies it
(ADR 0004). The `R` page computes risk metrics only from the real DSEX index
history feed when present.
