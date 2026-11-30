# ADR 0003 — Squarified treemap and deterministic quant engine

- Status: accepted
- Context: sector heatmaps must encode turnover by area, and research metrics
  must be reproducible and auditable.
- Decision: `draw::treemap` uses a squarified algorithm with true weights and
  one-cell gutters; `shapla-core/src/quant.rs` implements all ratios/scores as
  pure functions with unit tests and `None` for missing inputs.
- Consequences: a bug that compressed weights was caught by a cell-count test;
  research numbers can be verified independently from the documented formulas.
