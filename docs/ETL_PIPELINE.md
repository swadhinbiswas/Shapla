# ETL pipeline

This project is now a data-engineering project as well as a research terminal.
It has a real three-stage pipeline with immutable bronze payloads, typed and
quality-checked silver tables, and gold features loaded into a serving cache.
Every stage writes a manifest with input checksums (lineage) and output
checksums.

```mermaid
flowchart LR
    SRC[12 configured sources<br/>DSE · BB · World Bank · IMF · RSS] --> B[Bronze<br/>raw bytes + SHA-256<br/>date-partitioned, immutable]
    B --> S[Silver<br/>typed DataSet · CSV tables<br/>quality checks · lineage]
    S --> G[Gold<br/>factor features<br/>SQLite serving cache]
```

## Run

```bash
cargo build --release -p shapla-etl

# Offline, reproducible: uses committed fixtures in tests/fixtures/
./target/release/shapla-etl --data-dir /tmp/etl --stage all

# Live (opt-in): DSE /api is disallowed by robots.txt; obtain permission first
./target/release/shapla-etl --data-dir /tmp/etl --stage all --live

# Individual stages and explicit date partition
./target/release/shapla-etl --data-dir /tmp/etl --stage bronze --date 2026-11-30
```

## Stages

### Bronze — extract

- 12 sources are declared in `crates/shapla-etl/src/main.rs` with URL, fixture
  path and extension.
- Each run writes `<data-dir>/etl/bronze/<YYYY-MM-DD>/<source>.<ext>` plus
  `<source>.meta.json` containing URL, fetch time, origin (`live`, `fixture` or
  `reused`), HTTP status, byte count and SHA-256.
- **Existing files are never overwritten.** Re-running a date reuses the same
  bytes, so a research result can always be tied to the exact raw payload.
- Live fetch failures are recorded as notes; the stage continues with the
  sources it could obtain. Offline mode is deterministic and requires no
  network.

### Silver — transform

- Parses the DSE snapshot and intraday history with the same functions as the
  live provider (`parse_snapshot`, `parse_intraday`), then applies
  `apply_snapshot` so TUI and ETL produce identical typed data.
- Types the other bronze payloads too: BB FX (11 rates), treasury curve
  (7 tenors), auction calendar (8 events) and wage remittance (2 series),
  World Bank GDP/CPI (15 points each) and both RSS feeds (30 headlines).
  IMF is attempted through the existing WAF-sensitive parser and skipped with
  a note when it cannot be parsed — never fabricated.
- Adds real one-year index closes from the bronze history payload.
- Runs `shapla_data::quality::check_quotes` against the verified tiered circuit
  limits; each quote is flagged `OK` or `REVIEW`.
- Writes `quotes.csv`, `index_prices.csv`, `quality_issues.csv`, `rates.csv`,
  `curve.csv`, `calendar.csv`, `macro.csv`, `news.csv` and a typed
  `dataset.json`, plus a manifest whose `inputs` are the bronze artifacts.

### Gold — load and feature engineering

- Computes cross-sectional composite alpha scores, liquidity percentiles,
  sector relative strength, gap, range, close position and average ticket from
  the silver `DataSet`, using `shapla-core/src/quant.rs`.
- Writes `factors.csv`.
- Loads the typed snapshot into `<data-dir>/shapla.sqlite`, the same serving
  cache the terminal reads. This is the "load" step: a downstream consumer can
  start the TUI against the ETL output with no network access.
- Manifest inputs are the silver artifacts, so a feature row can be traced back
  through silver to the original raw bytes.

## Quality gates

1. Bronze checksum mismatch → do not transform; regenerate the partition.
2. Silver quality issues → rows are flagged `REVIEW`, not silently repaired.
3. Gold refuses to run without a valid silver manifest.
4. `make check` runs the pipeline smoke path in CI and asserts the three
   manifests, dataset and ledger files exist.

## Limits

- The pipeline ingests and types the exchange snapshot, intraday, one-year
  index history, BB FX/treasury/auction/remittance, World Bank GDP/CPI and two
  RSS feeds. The IMF payload is stored in bronze but its parser can be blocked
  by the provider's WAF; when that happens silver records a note and omits the
  series. Adding another source is one function in the silver stage, not a new
  architecture.
- No orchestrator (Airflow/Prefect) is bundled. The `--stage` CLI is designed
  to be invoked by one; the unattended `--once` app pipeline can follow it.
- DVC/MLflow versioning and a measured 80% coverage gate are declared targets,
  not claimed results.
