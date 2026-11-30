# Data platform and the Data Engineer role

This repository is a complete data-engineering portfolio, not a toy. This
document maps the code to the responsibilities and stack that a senior Data
Engineer role (8+ years, remote) typically asks for.

## Responsibility → implementation

| Responsibility | Where it lives |
| --- | --- |
| Build and maintain robust batch pipelines | `crates/shapla-etl` — bronze → silver → gold with checksums and lineage; `make etl` |
| Source and integrate diverse internal/external systems | 12 sources in bronze: DSE, Bangladesh Bank (FX, treasury, auction, remittance), World Bank, IMF, RSS, USGS, Open-Meteo |
| Design data models and schemas for analytics | `shapla-core/src/models.rs` (typed `DataSet`, `IndexQuote`, `Quote`, `MacroSeries`, `District`), `bdq-data/v1` CSV schema, Parquet conversion script |
| Orchestrate workflows, scheduling, monitoring | `orchestration/dags/shapla_daily.py` (Airflow DAG with retries, SLA, task dependencies) and `--once` headless pipeline |
| Ensure data quality, reliability, observability | `shapla-data/src/quality.rs`, silver quality flags, per-source health, Prometheus metrics in the FastAPI service, structured logs |
| Collaborate with analysts and product teams | `bdquant/` Python library, FastAPI REST + OpenAPI docs, generated Markdown reports |
| Optimize storage and query performance at scale | SQLite serving cache, DuckDB→Parquet interchange, versioned dataset, indexed manifest |

## Stack coverage

| Asked for | Present |
| --- | --- |
| Python (FastAPI a plus) | `services/api/main.py` — FastAPI + Pydantic + OpenAPI, 5 passing tests |
| Apache Airflow | `orchestration/dags/shapla_daily.py` — DAG with retries and dependencies |
| Kafka streaming | Not implemented. The ingestion boundary is trait-based (`DataProvider`), so a Kafka consumer can be added as another provider without touching pages or engines. Documented as the next step, not faked. |
| PostgreSQL | Not the default. SQLite is used for the single-node cache; the API and ETL are written so a Postgres backend can replace it behind the same `Cache` trait. Terraform includes RDS as a placeholder. |
| ClickHouse / OLAP | DuckDB is used as the local OLAP engine for Parquet conversion and ad-hoc SQL. |
| SQL | Used throughout Rust (rusqlite) and documented in the DuckDB conversion script. |
| Data modeling / ETL/ELT | Bronze/silver/gold with typed schemas, quality flags, lineage manifests. |
| Performance and caching | SQLite cache, immutable bronze, content-addressed manifests, render-only-on-dirty UI. |
| Git, code review, Agile | Git repo with conventional commits, PR-style CI, `CONTRIBUTING.md`. |
| CI/CD for data pipelines | GitHub Actions: fmt, clippy, Rust tests (default + all-features), Python tests, dataset verification, ETL smoke, release build, preview. |
| Cloud + IaC | `infra/terraform/main.tf` (S3 versioned bucket, RDS/ECS skeleton) + `docker-compose.yml` (Postgres, API, Airflow). |
| Data quality and observability | `quality.rs`, silver flags, FastAPI `/metrics` (Prometheus), health endpoints. |

## Honest gaps

- **Kafka / true streaming** is not implemented. The provider trait makes it
  addable, but there is no live consumer. Do not claim streaming experience
  from this repo.
- **PostgreSQL and cloud deployments** are skeletons. They demonstrate design
  intent and are wired for replacement, but they have not been run against a
  managed database.
- **Coverage and dependency scanning** are declared targets, not measured
  results (`cargo-llvm-cov` and `cargo-audit` are not installed).
- **8+ years of experience** is a claim only the candidate can make; this
  repository demonstrates patterns, not tenure.

## Why it still helps

The repository shows the *patterns* a senior Data Engineer is hired for:
immutable raw ingestion, typed and quality-checked transformation, feature
engineering, serving caches, lineage, reproducible datasets, orchestration
definitions, observability endpoints, and CI that treats data artifacts as
first-class build outputs. The Rust engine plus Python library also show that
the same logic serves a terminal, a notebook and a web service without drift.
