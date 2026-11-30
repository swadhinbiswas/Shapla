"""Bangladesh-specific backtest friction engine."""

from __future__ import annotations

from typing import Any, Sequence

from .engine import call

BUY = "buy"
SELL = "sell"


def order(
    date: str,
    symbol: str,
    side: str,
    quantity: float,
    execution_price: float,
    category: str = "A",
    day_change_pct: float = 0.0,
    avg_daily_value: float = 1_000_000_000.0,
) -> dict[str, Any]:
    """Build one order. Execute at the NEXT session's price, never signal-day close."""
    if side not in (BUY, SELL):
        raise ValueError("side must be 'buy' or 'sell'")
    return {
        "date": date,
        "symbol": symbol,
        "category": category,
        "side": side,
        "quantity": quantity,
        "execution_price": execution_price,
        "day_change_pct": day_change_pct,
        "avg_daily_value": avg_daily_value,
    }


def run_backtest(
    orders: Sequence[dict[str, Any]], initial_cash: float = 1_000_000.0
) -> dict[str, Any]:
    """Simulate orders with verified frictions, circuit limits, caps and T+2/T+3.

    Each fill reports ``Filled``, ``Partial``, ``CircuitLocked``,
    ``LiquidityCap``, ``InsufficientSettledCash``, ``ShortNotAllowed`` or
    ``CategoryExcluded``.
    """
    return call("backtest", orders=list(orders), initial_cash=initial_cash)
