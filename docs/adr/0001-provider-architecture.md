# ADR 0001 — Provider traits and cached snapshots

- Status: accepted
- Context: public sources change layout often; exchange terms may change; the
  terminal must render offline from the last good snapshot.
- Decision: all data access goes through `DataProvider::snapshot() -> DataSet`.
  Workers poll independently, write SQLite, and emit messages to the UI. The UI
  never blocks on network and renders a single immutable snapshot.
- Consequences: adding a source means one provider implementation plus a merge
  step. Tests use fixtures, not live sites. A licensed feed replaces a provider
  without changing any page.
