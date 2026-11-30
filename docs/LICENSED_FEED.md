# Licensed feed adapter

Public DSE pages expose prices but **not** per-stock fundamentals, level-2
depth, dividends or district statistics. Shapla cannot invent those values.
Instead it supports a small JSON adapter that an operator with a licensed feed
can point at.

## Enable

Build with the `licensed` feature (included in the default build) and add to
`config.toml`:

```toml
licensed_url = "https://your-feed.example/shapla/snapshot"
licensed_key_env = "SHAPLA_FEED_KEY"   # env var holding the bearer token
```

Then run:

```bash
export SHAPLA_FEED_KEY="..."
./target/release/shapla-app --licensed
```

If the fetch or parse fails, the app keeps the combined public data and shows a
`Licensed feed` health row with the error. No fake values are substituted.

## Expected JSON

Every section is optional; only supplied fields are applied.

```json
{
  "quotes": [
    {
      "symbol": "GP", "name": "Grameenphone", "price": 250.1,
      "change_pct": 1.2, "volume": 1200000, "turnover": 300000000,
      "sector": "Telecom", "category": "A",
      "week52_high": 300, "week52_low": 180,
      "pe": 18.4, "pb": 4.2, "eps": 13.6, "nav": 0,
      "yield_pct": 3.2, "market_cap": 330000000000
    }
  ],
  "depth": [
    { "symbol": "GP", "bids": [[249.9, 1000], [249.8, 2000]],
      "asks": [[250.1, 500], [250.2, 800]] }
  ],
  "corporate_actions": [
    { "symbol": "GP", "date": "2026-12-10", "kind": "DIVIDEND", "value": "12%" }
  ],
  "districts": [
    { "name": "Dhaka", "division": "Dhaka", "population_m": 14.0,
      "literacy": 82.0, "poverty": 12.0, "remittance_pc": 61000,
      "branches": 900, "power_plants": 5 }
  ],
  "ds30_earnings_yield": 7.5
}
```

## What each section fills

| Section | UI location |
| --- | --- |
| `quotes` | Fundamentals panel, screener P/E & yield columns |
| `depth` | Stock → Disclosures panel becomes a Level-2 ladder with imbalance |
| `corporate_actions` | Stock → Dividend & bonus panel |
| `districts` | GEO facts panels |
| `ds30_earnings_yield` | ERP/regime header (combined with the BB 364-day T-bill) |

The adapter is a transport layer only — Shapla does not scrape or redistribute
licensed content on its own.
