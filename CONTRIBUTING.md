# Contributing

Research changes must be reviewable and reproducible. Read
[docs/RESEARCH_BLUEPRINT.md](docs/RESEARCH_BLUEPRINT.md) and
[docs/METHODOLOGY.md](docs/METHODOLOGY.md) before changing analytical code.

## Workflow

1. Open an issue describing the hypothesis or bug. For a new experiment,
   register it in `experiments/registry.yaml` **before** running it; the
   SHA-256 seal must be committed with the hypothesis.
2. Work on a branch. Never push directly to `main`; at least one other person
   reviews each change.
3. Add or update tests. `make check` must pass: formatting, clippy
   `-D warnings`, Rust tests, Python end-to-end tests, dataset verification and
   release builds.
4. If a result changes, explain why in the commit and update
   [docs/WHAT_DIDNT_WORK.md](docs/WHAT_DIDNT_WORK.md) for failures.
5. An independent member reproduces research numbers before publication.

## Rules that cannot be bypassed

- No synthetic market data in live surfaces. Missing values are `None` or an
  explicit "requires feed" state.
- No hardcoded fees, tax rates or price limits in strategy code — add a dated
  regime to `config/regimes.yaml` with source IDs.
- No unlicensed third-party datasets (ADR 0006).
- No secrets in the repository; use environment variables and `.env` locally.
- No live order routing. The paper ledger records research signals only.

## Verification commands

```bash
make check
python3 bdq-data/verify.py
./target/release/shapla-app --data-dir /tmp/shapla-check --once all
```
