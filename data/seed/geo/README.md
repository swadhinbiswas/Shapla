# Seed data for the GEO layers

Each CSV is a **curated** dataset with its source URL. Values I could not
verify against a primary source are marked `TODO_VERIFY` in the relevant
column (none in this first cut, but capacities and coordinates should be
cross-checked against WRI/BPDB/BEPZA/BEZA before any figure is quoted).
Coordinates are approximate plant/port/zone centroids.

- `epz_sez.csv` — BEPZA export-processing zones and BEZA economic zones.
- `ports.csv` — seaports (Chattogram, Mongla, Payra, Matarbari) and land
  ports (BLPA).
- `power_plants.csv` — major Bangladesh power plants by fuel and capacity
  (BPDB/Power Cell; cross-check against WRI Global Power Plant Database).

Population, literacy, poverty and remittance per capita come from the embedded
district table, which is sourced from BBS census/HIES summaries. Any figure
that is a modelled estimate rather than a published statistic must be labelled
"derived" in the UI.
