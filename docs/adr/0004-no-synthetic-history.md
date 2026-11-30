# ADR 0004 — No synthetic historical candles in live data

- Status: accepted
- Context: the DSE provider previously injected generated OHLC candles for one
  ticker, and stock navigation regenerated them on selection. This made a
  candlestick chart appear real, which is unacceptable in a research platform.
- Decision: live providers never synthesise history. `DataSet::candles` stays
  empty until a licensed history feed supplies it; charts render an explicit
  "requires feed" state. Generated series exist only inside test fixtures and
  the clearly labelled engine self-check.
- Consequences: historical panels can be empty by design; reviewers can trust
  that every plotted market observation came from a provider.
