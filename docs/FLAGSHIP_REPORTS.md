# Three flagship research reports

Each report answers one pre-registered question. Hypotheses, parameters and
SHA-256 seals live in `experiments/registry.yaml`; changing a hypothesis after
registration invalidates its seal. A report may conclude "does not work" — that
is an acceptable, valuable result.

## Report 1 — Does anything survive costs?

**ID** `R1` · **Question** Do momentum, short-term reversal and volume signals
remain profitable after Bangladesh trading frictions?

**Hypothesis (sealed)** Cross-sectional 3–12 month momentum, 1–5 day reversal
and volume signals produce positive net returns after Bangladesh trading
frictions at a 15% daily participation cap.

**Design**

- Universe: DSE listed, A/B/N/G categories; Z excluded; delisted names retained
  (no survivorship bias) once a full history feed is available.
- Signals: `momentum(126, 21)`, `short_term_reversal(5)`, volume z-score(20).
- Long-only, monthly rebalance, executed at next-day prices.
- Costs from dated, verified `regimes.yaml` (brokerage 0.50%/side, exchange 0.025%, CDBL 0.015%, IPF 0.0001%, AIT 0.05%/side in 2026; CGT 15% above Tk 50 lakh applied annually). Report gross and net separately.
- Validation: walk-forward with 3-bar embargo, bootstrap CI, DSR with all
  registered trials, fee multipliers 1×/2×/4×.
- Benchmarks: DSEX and buy-and-hold.

**Decision rule** Apply all six gates in [METHODOLOGY.md](METHODOLOGY.md).
Report per-regime and per-cost-multiplier tables, including failures.

## Report 2 — Did August 2024 change the market?

**ID** `R2` · **Question** Are returns, volatility and signal efficacy different
before and after August 2024?

**Hypothesis (sealed)** Return, volatility and signal efficacy differ between
the pre-August-2024 and post-August-2024 samples, so pooled estimates
misrepresent the current market.

**Design**

- Split date `2024-08-01` (configurable; must be justified from the source).
- Rolling 60-day realised volatility and maximum drawdown per regime.
- Re-run the Report 1 signal set independently in each sample.
- Bootstrap the difference in volatility and IC; report 95% CIs.
- Test structural break rather than assuming one.

**Decision rule** Claim a break only if the bootstrap CI of the difference
excludes zero and the sign is stable across at least two sub-periods.

## Report 3 — Does macro move equities and the taka?

**ID** `R3` · **Question** Do remittance, inflation and policy rates transmit to
USD/BDT and bank-sector equities?

**Hypothesis (sealed)** Remittance growth, CPI and policy-rate changes lead
USD/BDT pressure and bank-sector equity returns with sign stability across
regimes.

**Design**

- Macro series carry **publication dates**; a release enters the model only on
  or after that date (point-in-time discipline).
- BB remittance (monthly/FY), BBS CPI, BB policy rate and FX; align to monthly
  frequency without forward-filling unpublished values.
- Measure IC at lags 0–3 months against USD/BDT and a bank-sector basket.
- Treat FX-regime changes as separate dated regimes verified from BB notices.
- Retail USD/BDT trading is limited, so this is a research/risk module, not a
  trading strategy.

**Decision rule** Report sign stability across regimes; do not claim
predictability from a single in-sample correlation.

## Supporting experiments

- **S1** inverse-volatility long-only baseline vs DSEX after costs.
- **S2** bottom-turnover-decile exclusion and its effect on net Sharpe.

## Publication package

For each report keep: registered hypothesis + seal, config snapshot, data
version/checksum, environment, commands, raw results, figures, decision and a
"what failed" section. An independent member reproduces the numbers before
publication.
