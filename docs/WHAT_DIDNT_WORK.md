# What did not work

A mature research repo publishes its failures. This page records dead ends,
negative results and honest constraints. None of these are hidden or quietly
removed from the history.

## Research results

### 5-day reversal — no signal

Spearman IC **+0.0472**, purged 95% CI **−0.280 to +0.123** on 228 overlapping
pairs. The interval spans zero: on one year of DSEX data the short-term
reversal hypothesis is indistinguishable from noise. The strategy is retained
as a pre-registered experiment, not promoted.

### 63-day momentum — large IC, still rejected

IC **−0.3766**, purged CI **−0.525 to −0.418**. This looks like strong
long-horizon mean reversion, but the Deflated Sharpe probability is **36.55%**,
below the 95% gate, and the sample is one year of index closes with no
cross-sectional stock data. We do not claim a tradeable effect from it.

### Deflated Sharpe gate — failed

The pre-registered 95% gate is not met. This is the central negative result of
Working Paper No. 1. Adding more parameter searches would raise `N` and make
the gate harder, not easier.

### August 2024 regime break — unanswerable

The public index-history endpoint accepts only `1M`, `3M` and `1Y`; `2Y`, `5Y`
and `ALL` return `invalid range`, and extra `from`/`to`/`page`/`offset`
parameters are ignored. No pre-2024 sample exists in any feed we can reach
without a licence. We did **not** proxy it with older literature or fabricated
values.

### Macro transmission — not yet testable

BB remittance and CPI are monthly, daily prices are ~240 sessions per year, and
publication dates must be respected to avoid look-ahead bias. One year of index
data is too short for a credible lag study. The protocol is written; the result
is pending longer data.

## Engineering dead ends

### Synthetic candlesticks

The live DSE provider previously injected generated candles for one ticker, and
stock navigation regenerated them. This made a chart look real when it was not.
Removed in ADR 0004 — history panels now say "requires feed". This reduced the
visual completeness of the Stock page and was the right trade.

### Placeholder rule values

The first version of `config/regimes.yaml` used guessed fees and a flat 9.5%
circuit. It was replaced with six dated, sourced regimes after researching
BSEC/DSE/CDBL/NBR notices. Until that change, every backtest result was
unpublishable.

### Placeholder securities

Mock providers were removed from the shipped binary. An offline demo made the
UI look complete but presented invented prices as real. Tests now use fixtures
only (ADR 0002).

### IMF DataMapper

Returns HTTP 403 to reqwest with a normal user agent (WAF). A parser exists and
is tested against a fixture, but live values are stale. IMF macro series are
therefore not treated as current research inputs.

### Index history for individual stocks

`index-history?code=GP` returns `invalid code`; `stock-history`, `price-history`
and `history` routes do not exist. There is no public per-stock daily history,
so cross-sectional tests, survivorship control and corporate-action adjustment
cannot be done with the current feeds.

### Third-party GitHub datasets

Public repositories exist with longer DSE histories and forward records, but
they have no visible data licence. We did not copy them. Code and methodology
can be open; other people's data cannot be assumed reusable.

## Ongoing costs of the current design

- The paper ledger only becomes evidence after six months of uninterrupted
  dated records. Early records prove the mechanism, not the strategy.
- One-year samples make Deflated Sharpe conservative by design. That is
  intentional: a small sample should not produce a confident claim.
- The public snapshot is delayed and `/api` is disallowed by `robots.txt`.
  Live use requires the exchange's permission; `--dse-live` is opt-in.

## Rule for contributors

If an experiment fails, add a row here with the hypothesis, the numbers and
the reason. Do not delete the experiment directory or silently change the
registered hypothesis — the SHA-256 seal exists to make that visible.
