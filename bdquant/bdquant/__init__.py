"""bdquant — Bangladesh quantitative research toolkit.

All computations are performed by the Rust engine in ``shapla-core`` and are
shared with the Shapla terminal, so Python results and TUI results cannot
silently diverge. Missing data is represented as ``None``, never invented.
"""

from __future__ import annotations

from .engine import EngineError, binary_path, call
from .risk import deflated_sharpe, risk_metrics, validate
from .signals import signal_metrics
from .backtest import run_backtest
from .data import index_from_fixture, load_index_history

__all__ = [
    "EngineError",
    "binary_path",
    "call",
    "version",
    "frictions",
    "risk_metrics",
    "deflated_sharpe",
    "validate",
    "signal_metrics",
    "run_backtest",
    "index_from_fixture",
    "load_index_history",
    "generate_report",
    "verify_ledger",
    "seal_signal_day",
]


def version() -> dict:
    """Engine build information."""
    return call("version")


def frictions(date: str | None = None) -> dict:
    """Verified, dated Bangladesh trading frictions for a session date."""
    return call("frictions", **({"date": date} if date else {}))


def seal_signal_day(
    date: str,
    generated_at: str,
    regime: str,
    signals: list[dict] | None = None,
    prev_hash: str = "",
    data_as_of: str = "",
) -> dict:
    """Build and SHA-256 seal one dated paper-trading record."""
    return call(
        "seal",
        paper={
            "date": date,
            "data_as_of": data_as_of,
            "generated_at": generated_at,
            "regime": regime,
            "signals": signals or [],
            "prev_hash": prev_hash,
        },
    )


def generate_report(indices: list[dict]) -> str:
    """Generate a dated Markdown research report from real index history."""
    return call("report", indices=indices)["markdown"]


def verify_ledger(records: list[dict]) -> dict:
    """Check a hash-chained paper-trading ledger for tampering."""
    return call("reconcile", ledger=records)
