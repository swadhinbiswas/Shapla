# Verified Bangladesh rule regimes

`config/regimes.yaml` is **verified** (2026-11-29). Every number below is tied
to a primary or near-primary source recorded in the file's `sources:` block.
No research parameter is a placeholder. Values are dated: a rule change adds a
new regime; historical entries are never overwritten.

Last verified: **2026-11-29**.

## Fee schedule (all regimes)

| Component | Rate | Side | Source |
| --- | --- | --- | --- |
| Brokerage commission, standard retail | 0.50% | buy + sell | Member schedules (Mika Securities, Dhaka Bank Securities). Negotiable 0.25–0.50% for preferred clients. |
| DSE clearing & settlement charge ("laga") | 0.025% | buy + sell | DSE C&S *Various Rates*: regular 0.025%; 0.0125% for bulk (≥ Tk 50 lakh/day) and foreign. |
| CDBL transaction fee | 0.015% | buy + sell | CDBL Bye Laws Annexure A: Tk 0.00015 per taka, minimum Tk 5. |
| Investor Protection Fund | 0.0001% | buy + sell | DSE C&S *Various Rates*: Tk 0.10 per lakh quarterly turnover. |
| Advance income tax (AIT) | 0.03% → 0.05% | buy + sell | Income Tax Act 2023 s.137 (0.03%); substituted with 0.05% for FY2025-26 by Finance Act 2026 s.85. C&S schedule confirms 0.05% regular. |
| Capital gains tax (individual) | 30% → 15% | annual, not per trade | NBR SRO 383-Law/Income-tax-52/2024 (4 Nov 2024): 15% on listed-share gains above Tk 50 lakh regardless of holding period. Before that, slab rates up to 30% (40.5% effective with surcharge) for < 5 years. |
| Sponsor/director/placement transfer | 10% of gain | on transfer | Finance Ordinance 2025 s.135 (raised from 5%). Not part of ordinary retail backtests. |

All-in per-side cost in the 2026 regime is **0.5901%** (0.50 + 0.025 + 0.015
+ 0.05 + 0.0001). CGT is applied annually above the exemption, never as a
per-trade deduction.

## Circuit breaker regimes

The 17 June 2021 BSEC order defines price-tiered limits on both sides:

| Reference price | Limit |
| --- | --- |
| up to Tk 200 | 10.00% |
| Tk 200–500 | 8.75% |
| Tk 500–1,000 | 7.50% |
| Tk 1,000–2,000 | 6.25% |
| Tk 2,000–5,000 | 5.00% |
| above Tk 5,000 | 3.75% |

| Regime | Dates | Rule | Source |
| --- | --- | --- | --- |
| `bsec-tiered-2021` | 2021-06-17 → 2024-04-24 | Tiered both sides | BSEC order 219 (17 Jun 2021) |
| `lower-circuit-3pct-2024` | 2024-04-25 → 2024-08-28 | Upper tiered; **downward flat 3%** | BSEC order 359 (24 Apr 2024) |
| `tiered-restored-2024` | 2024-08-29 → 2024-11-03 | Tiered restored | BSEC 916th meeting (28 Aug 2024) |
| `cgt-15pct-2024` | 2024-11-04 → 2025-06-30 | Tiered; CGT 15% > Tk 50 lakh | SRO 383 (4 Nov 2024) |
| `ait-005-fy2025` | 2025-07-01 → 2026-06-30 | Tiered; AIT 0.05% | Finance Act 2026 s.85 |
| `exchange-set-parameters-2026` | 2026-07-01 → present | DSE/CSE set parameters; **existing tiered limits retained** | BSEC order 579 (1 Jul 2026), DSE MD confirmation |

A floor-price regime applied to a changing subset of securities from 28 July
2022, was reduced to 35 names in January 2024 and to two in August 2024, and
was later withdrawn. It is a per-security restriction, not a scalar rule, so
it is recorded here as history rather than encoded as a global parameter.

## Settlement and categories (DSE)

| Category | Definition | Settlement |
| --- | --- | --- |
| A | Regular AGM, ≥ 10% dividend in the last calendar year | T+2 |
| B | Regular AGM, < 10% dividend | T+2 |
| G | Green-field company listed before commercial operation | T+2 |
| N | Newly listed, non-green-field | T+2 |
| Z | Non-compliant (no dividend/AGM, losses, negative retained earnings, etc.) | **T+3** |

Z names also have no margin loan, no netting, and are excluded by research
policy. Short selling is available under the DSE Short-Sale Regulations 2006
but is not accessible to ordinary retail investors, so the engine is long-only.

## Research policies (explicitly NOT regulator values)

- `max_participation_pct: 15.0` — capacity assumption for order fills. The
  engine re-checks sensitivity under tighter caps.
- `excluded_categories: ["Z"]` — liquidity/governance filter.
- `short_allowed: false` — retail reality, not a statutory ban.

## Primary URLs

- BSEC 2021 order: https://regalert.today/document/order-on-share-price-movement-limits-for-dhaka-and-chittagong-stock-exchanges-db760ed8-86e4-499d-a7b4-5f4e615ed2c7
- BSEC 3% lower-limit order: https://regalert.today/document/directive-regarding-lower-limit-circuit-breaker-1f07e4e0-1ae9-4163-8fe3-301d0986ec5f
- Restoration (Aug 2024): https://www.thedailystar.net/business/news/bsec-resets-stock-circuit-breakers-lower-limit-10-3689196
- BSEC 2026 order: https://www.tbsnews.net/economy/stocks/bsec-restores-bourses-authority-set-circuit-breakers-trading-rules-1477436
- DSE clearing & settlement: https://www.dse.com.bd/about/clearing-settlement
- Income Tax Act 2023 s.137: https://bdlaws.minlaw.gov.bd/act-1429/section-51967.html
- DSE C&S rates PDF: http://cns.bangladeshstockmarket.com/cnsweb/App_Data/Files/C&S%20Rates.pdf
- CDBL Bye Laws: https://www.cdbl.bd/pdf/Bye_Laws.pdf
- Brokerage schedule: https://www.mikasecurities.net/pricing/
- Capital-gains reform: https://www.tbsnews.net/economy/stocks/tax-rate-capital-gains-over-tk50-lakh-now-15-irrespective-time-frame-984036

Re-verify each source before publishing a result. Rules change; the dated
regime file is the mechanism for recording that change.
