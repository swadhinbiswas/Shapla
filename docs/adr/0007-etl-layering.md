# ADR 0007 — Bronze, silver, gold with lineage

- Status: accepted
- Context: a research result must be traceable to the exact raw bytes that
  produced it. The TUI cache stores only the latest merged snapshot, so it
  cannot serve as an audit trail.
- Decision: `shapla-etl` writes immutable date-partitioned bronze payloads with
  SHA-256 and metadata, typed and quality-flagged silver tables, and gold
  features loaded into the serving SQLite cache. Each stage manifest records
  the checksums of its inputs and outputs.
- Consequences: re-running a date never overwrites raw data; a bad row can be
  traced to a source payload; adding a source parser does not change the
  architecture. The pipeline is offline-reproducible from committed fixtures.
