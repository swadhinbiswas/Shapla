# ADR 0006 — Do not copy unlicensed third-party datasets

- Status: accepted
- Context: public GitHub repositories contain long DSE histories and forward
  signal records that would unblock Reports 2 and 3. Several have no visible
  open-source data licence.
- Decision: this project publishes only data obtained from the exchange's own
  public endpoints, with provenance in `bdq-data/v1/manifest.json`. Public
  availability of a repository is not treated as a data licence. Prior art is
  cited in `docs/RELATED_WORK.md` but its data is not copied or redistributed.
- Consequences: Reports 2 and 3 stay pending until licensed pre-2024 history is
  obtained. Legal review is required before publishing any dataset derived from
  a third party.
