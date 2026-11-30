"""Subprocess bridge to the Rust JSON engine.

The binary is discovered in this order:

1. ``BDQUANT_BIN`` environment variable
2. ``shapla-quant`` on ``PATH``
3. ``target/release/shapla-quant`` relative to this package's repository root

No Python-side math is duplicated: every number comes from the tested Rust
engine shared with the Shapla terminal.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
from pathlib import Path
from typing import Any


class EngineError(RuntimeError):
    """The Rust engine rejected a request or could not be started."""


def binary_path() -> Path:
    """Locate the compiled engine binary."""
    env = os.environ.get("BDQUANT_BIN")
    if env:
        path = Path(env).expanduser()
        if not path.is_file():
            raise EngineError(f"BDQUANT_BIN does not point to a file: {path}")
        return path

    found = shutil.which("shapla-quant")
    if found:
        return Path(found)

    root = Path(__file__).resolve().parent.parent.parent
    for profile in ("release", "debug"):
        candidate = root / "target" / profile / "shapla-quant"
        if candidate.is_file():
            return candidate

    raise EngineError(
        "shapla-quant binary not found. Build it with "
        "`cargo build --release -p shapla-quant` or set BDQUANT_BIN."
    )


def call(op: str, **payload: Any) -> dict[str, Any]:
    """Send one JSON request to the engine and return its JSON response."""
    request = dict(payload)
    request["op"] = op
    try:
        proc = subprocess.run(
            [str(binary_path())],
            input=json.dumps(request),
            text=True,
            capture_output=True,
            check=False,
        )
    except OSError as exc:  # pragma: no cover - platform dependent
        raise EngineError(f"could not start engine: {exc}") from exc

    try:
        response = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise EngineError(
            f"engine returned invalid JSON (exit {proc.returncode}): "
            f"{proc.stdout[:400]} {proc.stderr[:400]}"
        ) from exc

    if proc.returncode != 0 or "error" in response:
        raise EngineError(response.get("error", f"engine exit {proc.returncode}"))
    return response
