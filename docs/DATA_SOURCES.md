# Data sources and licensing notes

**Read this before enabling any live scraper.** The default build ships no
exchange scraper. Every domain sits behind `DataProvider`, and the offline mock
is the honest default.

| Domain | Source | Status in v0.1 | Notes / caveat |
| --- | --- | --- | --- |
| Prices, indices, PSI, circuit hits | Dhaka Stock Exchange — dsebd.org | **Parser + fixtures built; disabled by default** | The new site exposes `dsebd.org/api/live/{snapshot,index-intraday,index-history}`, but `robots.txt` contains **`Disallow: /api`**. Do not enable until the exchange grants permission. See below. |
| Prices, indices | Chittagong Stock Exchange — cse.com.bd | Mock only | Same caveats as DSE. |
| Regulation, IPO approvals | BSEC — bsec.gov.bd | Mock only | Notices are public documents; still verify terms and rate limits. |
| Depository statistics | CDBL | Not implemented | Confirm public access and terms. |
| FX, policy/call rates, T-bill auctions, reserves, remittance, banking stats | Bangladesh Bank — bb.org.bd | **FX parser + fixture built; disabled by default** | `robots.txt` is rejected by the site's WAF, so terms are unclear. The FX table at `/econdata/exchangerate` parses cleanly; other BB domains remain mocked. |
| CPI, GDP, census, poverty | BBS — bbs.gov.bd | Mock only | Check publication calendar and download terms. |
| Budget, debt, revenue, SROs | Ministry of Finance / ERD / NBR | Mock only | Gazette notices are public; SRO feeds may not be machine-friendly. |
| Exports / imports | EPB / NBR customs | Mock only | Verify updated URLs and release schedule. |
| FDI, economic zones | BIDA / BEZA / BEPZA | Mock only | Data is often PDF; parser needed. |
| Power, gas, fuel | BPDB / Petrobangla / BERC | Mock only | Verify endpoints. |
| Weather, flood, cyclone | BMD / FFWC | Mock only | Public bulletins; check terms before automated use. |
| Boundaries | HDX COD-AB Bangladesh (`cod-ab-bgd`) | **Embedded** | CC BY-IGO; simplified with Douglas–Peucker (8 divisions, 64 districts, 507 upazilas) and embedded as `assets/geo/bgd_admin_simplified.json`. Attribution is shown on the GEO page. GADM was rejected: its licence forbids redistribution/commercial use. Upazila statistics are indicative estimates, not published data. |
| Peer macro comparison | World Bank / IMF / ADB open APIs | **Live** with `--features live` | Stable JSON APIs; use the World Bank indicator endpoint. |
| News | RSS from The Business Standard, The Daily Star | **Live** with `--features rss --rss` (also in `--live`) | Verified feeds: `tbsnews.net/economy/rss.xml`, `thedailystar.net/frontpage/rss.xml`. Headlines only, no article bodies. TBS requests a 10s crawl delay; default refresh is 30s. Stale `/rss/business` URLs were removed. |

## DSE finding (28 Nov 2026)

The old endpoints (`latest_share_price_all.php`, `dse_index.php`) return **410 Gone**.
The current site is a Next.js app that reads from an undocumented JSON API:

- `GET /api/live/snapshot` — market indices, totals, breadth, movers and a 629-row
  price table (`code, ltp, ycp, open, high, low, close, volume, value, trades,
  percent, category, board, sector, assetType`). `value` is in million BDT.
- `GET /api/live/index-intraday?code=DSEX` — minute points `{t, value}`.
- `GET /api/live/index-history?code=DSEX&range=1M` — valid ranges are `1W`, `1M`,
  `3M`, `1Y` (not `1D`, `6M`, `5Y`).

**However**, `https://dsebd.org/robots.txt` currently says:

```
User-Agent: *
Allow: /
Disallow: /admin
Disallow: /api
```

We therefore did **not** enable live polling. The parser is implemented in
`shapla-data/src/dse.rs`, tested against saved fixtures in `tests/fixtures/`, and
gated behind both a compile feature (`dse-live`) and a runtime flag (`--dse-live`).
Obtain written permission or an official licensed feed before enabling it, and
keep the "delayed / unofficial" notice visible. CSE was unreachable from the
build environment, so no CSE parser was attempted.

## Bangladesh Bank finding (28 Nov 2026)

`https://www.bb.org.bd/en/index.php/econdata/exchangerate` is reachable and
serves two plain HTML tables: `A. USD/BDT Exchange Rate` (USD bid/ask/WAR) and
`B. Cross Rates` (EUR, GBP, AUD, JPY, CAD, SEK, SGD, CNH, INR, LKR bid/ask).
`shapla-data/src/bb.rs` parses both and is tested against a saved fixture.
`robots.txt` returns a WAF rejection page rather than rules, so automated-access
terms remain unclear; the provider is gated behind `bb-live` + `--bb-live`.

## AI summaries (opt-in)

`--features ai --ai` enables an OpenAI-compatible summariser using
`OPENAI_API_KEY` (optional `SHAPLA_AI_URL` and `SHAPLA_AI_MODEL`). Only the first
30 headline strings are sent; no notes, holdings or portfolio data leave the
machine. Results are displayed as **AI-generated** and errors as **AI ERROR**.
The feature is off by default and the plain lexicon sentiment score remains the
default signal.

## DSE `/api/live/snapshot` field audit (28 Nov 2026)

`https://www.dse.com.bd/api/live/snapshot` returns the same 66 KB payload as
`dsebd.org` and is currently a **delayed snapshot** (`tradeTime` 26 Nov while
today is 28 Nov), not a realtime tick feed. Its `robots.txt` on that exact host
says `Disallow: /api`, so the provider remains opt-in.

| Available | Not available |
| --- | --- |
| 3 indices (DSEX/DS30/DSES) with value/change/percent/prev | CASPI, CSE30 |
| `totals`: trades, volume, turnover (million BDT), marketCap, tradeTime | realtime tick stream |
| `breadth`: advanced/declined/unchanged/traded | — |
| `session`: phase, tradingDay, opening/closing, sessionDate, next session | — |
| `movers`: 10 gainers + 10 losers with O/H/L/C/% | Level-2 order book, depth, circuit lock timer |
| `topMovers` cp/ol, `dailyTotals` (10 days), `previousSession` | block trades, VWAP |
| 629 price rows × 15 cols (code, ltp, ycp, O/H/L/C, volume, value, trades, %, category, board, sector, assetType) | sponsor/govt/institute/foreign holdings, NOCFPS, EPS, P/E, NAV, dividends, record dates, AGMs |

The combined default provider merges DSE, BB, RSS and World Bank. The parser uses **all available** fields: real movers, exchange breadth,
session phase/date, market cap and totals; unavailable analytics return `None`
and render as "unavailable" rather than fabricated values.

## Analytics available in `shapla-core`

`analytics.rs` implements `true_free_float_pct`, `float_turnover_ratio`,
`net_breakeven_price` (commissions + CDBL/exchange + 0.05% AIT),
`days_to_exit` (15% participation), `smart_money_score` (40/30/15/15 weights),
`erp_spread` and `classify_regime`. Inputs the public feed does not supply are
`Option` and return `None`. Commands `:calc SYM BDT` and `:compare S1 S2` expose
these in the UI; `e` on the Screener exports CSV. DuckDB/Parquet, level-2 depth
and corporate-action backtests need feeds that do not exist here and are not
faked.

## Rules for adding a real provider

1. Inspect the live page/API and save a fixture into `tests/fixtures/`.
2. Write a parser that returns typed errors and never panics; test it against the fixture.
3. Identify the HTTP client politely (`User-Agent`), cache responses, back off and
   obey `robots.txt` and rate limits.
4. Store `source`, `fetched_at`, `as_of` and a `delayed` flag on every record.
5. Show a visible "delayed / unofficial" notice in the UI and on exports.
6. Keep the scraper replaceable by a licensed feed through the provider trait.

## Market conventions hard-coded in `shapla-core`

- Currency BDT (৳); Indian lakh/crore grouping by default, toggle to millions/billions.
- Timezone Asia/Dhaka (UTC+6); Sunday–Thursday session, about 10:00–14:30 BST.
- Holiday list in `market.rs` is illustrative — verify against the exchange
  calendar before relying on OPEN/CLOSED status in production.
- Green up / red down plus ▲/▼ glyphs; colourblind theme uses blue/orange.

## Legal

This software is research tooling and **not investment advice**. Data may be
delayed, incomplete, unofficial or redistributed without permission. Do not use
it as the sole basis for a trading or policy decision.

## IMF DataMapper note

IMF's DataMapper API returns HTTP 200 to curl without a `User-Agent` header but
403 to any client that sends one (including reqwest). The parser is implemented
and fixture-tested; the live provider marks IMF as `STALE` when the host
rejects the request. All four IMF indicators are available through the licensed
adapter if you have a reachable endpoint.

## Open-Meteo weather

Weather is fetched by default for five cities (Dhaka, Chattogram, Sylhet,
Khulna, Rajshahi) and drawn as temperature markers on the GEO map at their real
lat/lon; the facts panel shows one current reading per city. Open-Meteo is free
for **non-commercial use only** — set `SHAPLA_WEATHER=0` to disable it.

## BB wage-earner remittance

`POST /en/index.php/econdata/wageremitance` with `period=monthly|yearly`
returns a real table of USD million and BDT billion values. Shapla parses both
periods into three Macro/Analysis series (monthly USD, monthly BDT, FY USD) and
adds a `BB remittance` health row. The exact URL spells `wageremitance`
(single "t" in remittance); correcting it yields a 403 from the site's WAF.
