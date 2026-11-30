# Reproducibility

A stranger should be able to clone this project and reproduce every number.

## Environment

```bash
rustc --version        # pinned by the toolchain file when present
cargo --version
make check             # fmt + clippy -D warnings + tests + release build
```

No network is required for tests: providers are exercised against committed
fixtures. Bootstrap and any sampling use fixed seeds, so repeated runs produce
identical output.

## Run the research surface

```bash
cargo run --release -p shapla-app -- --data-dir /tmp/shapla-research
# Press R for the BD Quant Research page:
#   engine regime, engine self-check, risk lab, validation, registry
```

The `R` page never invents history. The DSE endpoint supplies **one year**
(about 239 sessions) of daily closes for DSEX, DS30 and DSES; that feeds the
risk lab, validation and the generated report. Longer history is not exposed
publicly. `:report` writes a dated Markdown study under `<data-dir>/reports/`;
a published copy is checked into `reports/`. The engine self-check is a
labelled unit-test fixture, not market data.

## Verify the engine independently

```bash
cargo test -p shapla-core backtest -- --nocapture
cargo test -p shapla-core risk -- --nocapture
cargo test -p shapla-core validation -- --nocapture
cargo test -p shapla-core signals -- --nocapture
cargo test -p shapla-core research -- --nocapture
```

`engine_self_test()` recomputes a buy-and-hold result by hand and compares it
with the portfolio engine. `research::is_intact()` re-hashes every registered
hypothesis and flags edits.

## Configuration is data, not code

- `config/regimes.yaml` — dated, verified market rules with source IDs ([REGIME_SOURCES.md](REGIME_SOURCES.md)).
- `experiments/registry.yaml` — sealed, dated hypotheses and trial counts.
- `assets/themes/` — presentation only.

Changing a fee or a rule means adding a new dated regime, never editing code or
overwriting an old entry.

## Data versioning

Every exported snapshot carries `schema` and `as_of`. When field meanings
change, increment `schema` so old caches are discarded. Record a version tag
and checksum with any published dataset.

## Before quoting a result

1. Confirm the `R` page shows `VERIFIED` and that every regime carries a
   non-empty `sources` list; re-check the primary notices in
   [REGIME_SOURCES.md](REGIME_SOURCES.md).
2. Confirm every experiment seal is `INTACT` on the `R` page.
3. Confirm the engine self-check says `PASS`.
4. Run the full `make check`.
5. Have an independent member reproduce the output from the same config.

If any step fails, the result is not publishable.

## Unattended daily pipeline

```bash
./target/release/shapla-app --data-dir /tmp/shapla-daily --dse-live --once all
```

`--once` runs without the TUI and performs `dataset`, `report` and `paper`
using exactly the same engine functions as the interactive commands. Add
`--dse-live` to refresh from the exchange first; omit it to use the last cached
snapshot. Individual actions (`--once paper`, `--once report`, `--once dataset`)
are available for a scheduled job. Each paper record is dated from the exchange
session and sealed with SHA-256, so repeated runs on the same session are
refused rather than overwriting history.
