# ADR 0002 — No user-facing generated market data

- Status: accepted
- Context: an offline demo made the UI look complete but presented invented
  prices and fundamentals as if real.
- Decision: no demo provider in the shipped binary. Missing data renders as an
  explicit state ("requires feed", "N/A"). Mock data survives only as test
  fixtures. Derived values (headline sentiment, breadth impulse) are labelled
  as derived, never as official statistics.
- Consequences: empty panels are honest; `--licensed` is the supported path to
  fill gaps that public feeds cannot supply.
