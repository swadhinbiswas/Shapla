# ADR 0005 — Pre-registered experiments and Deflated Sharpe

- Status: accepted
- Context: testing many variants on the same data produces impressive but
  meaningless in-sample results; prior Bangladesh studies rarely correct for
  this.
- Decision: hypotheses are written to `experiments/registry.yaml` before
  results, with a dated entry and a SHA-256 seal of the hypothesis text. Trial
  counts sum into the Deflated Sharpe Ratio. Negative results remain published.
- Consequences: changing a hypothesis after the fact is detectable on the `R`
  page; adding experiments raises the statistical bar automatically.
