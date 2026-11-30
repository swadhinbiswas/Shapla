"""Loaders for the real DSE index-history fixture format."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any


def load_index_history(path: str | Path, code: str = "DSEX") -> dict[str, Any]:
    """Read a DSE ``index-history`` JSON file into a report-ready index dict.

    The payload is ``{"points": [{"t": "30 Nov '25", "value": 4978.7}, ...]}``.
    No values are synthesised; a missing or empty payload raises ``ValueError``.
    """
    raw = json.loads(Path(path).read_text(encoding="utf-8"))
    points = raw.get("points")
    if not points:
        raise ValueError(f"no points in {path}")
    dates = [str(p["t"]) for p in points if isinstance(p.get("value"), (int, float))]
    values = [float(p["value"]) for p in points if isinstance(p.get("value"), (int, float))]
    if not values:
        raise ValueError(f"no numeric values in {path}")
    return {
        "symbol": code,
        "name": code,
        "history": values,
        "history_dates": dates,
    }


def index_from_fixture(code: str, values: list[float], dates: list[str] | None = None) -> dict[str, Any]:
    """Build an index payload from caller-supplied real values."""
    if not values or any(v <= 0 for v in values):
        raise ValueError("prices must be positive and non-empty")
    return {
        "symbol": code,
        "name": code,
        "history": [float(v) for v in values],
        "history_dates": list(dates or []),
    }
