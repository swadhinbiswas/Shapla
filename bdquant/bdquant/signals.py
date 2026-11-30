"""Explainable factor signals and Information Coefficient."""

from __future__ import annotations

from typing import Any, Sequence

from .engine import call


def signal_metrics(
    returns: Sequence[float] | None = None,
    prices: Sequence[float] | None = None,
    signals: Sequence[float] | None = None,
    forward_returns: Sequence[float] | None = None,
    lookback: int = 5,
    skip: int = 0,
    horizon: int = 5,
    periods_per_year: float = 252.0,
) -> dict[str, Any]:
    """Compute momentum, reversal, low-volatility, IC, ranks and z-scores.

    ``momentum`` uses ``lookback`` sessions ending ``skip`` sessions ago.
    ``information_coefficient`` is Spearman rank correlation between
    ``signals`` and ``forward_returns`` (both must be the same length).
    """
    return call(
        "signals",
        returns=list(returns or []),
        prices=list(prices or []),
        signals=list(signals or []),
        forward_returns=list(forward_returns or []),
        params={
            "lookback": lookback,
            "skip": skip,
            "horizon": horizon,
            "periods_per_year": periods_per_year,
        },
    )
