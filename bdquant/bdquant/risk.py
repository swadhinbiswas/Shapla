"""Risk and validation APIs backed by the Rust engine."""

from __future__ import annotations

from typing import Any, Sequence

from .engine import call


def risk_metrics(
    returns: Sequence[float],
    benchmark: Sequence[float] | None = None,
    periods_per_year: float = 252.0,
    confidence: float = 0.95,
) -> dict[str, Any]:
    """Sharpe, Sortino, drawdown, VaR, ES, moments and optional beta/correlation.

    ``returns`` are simple per-period returns. No risk-free rate is assumed.
    """
    payload: dict[str, Any] = {
        "returns": list(returns),
        "params": {"periods_per_year": periods_per_year, "confidence": confidence},
    }
    if benchmark is not None:
        payload["benchmark"] = list(benchmark)
    return call("risk", **payload)


def deflated_sharpe(
    returns: Sequence[float], trials: int, seed: int = 7
) -> float | None:
    """Probability that the true Sharpe is positive after selection-bias correction."""
    result = call(
        "validate",
        returns=list(returns),
        params={"trials": max(1, trials), "seed": seed},
    )
    return result["deflated_sharpe"]


def validate(
    returns: Sequence[float],
    trials: int = 1,
    bootstrap: int = 1000,
    seed: int = 7,
    confidence: float = 0.95,
) -> dict[str, Any]:
    """Walk-forward folds, bootstrap CI, Deflated Sharpe and cost sensitivity."""
    return call(
        "validate",
        returns=list(returns),
        params={
            "trials": max(1, trials),
            "bootstrap": bootstrap,
            "seed": seed,
            "confidence": confidence,
        },
    )
