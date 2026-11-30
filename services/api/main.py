"""Shapla data service — FastAPI over the versioned dataset and Rust engine.

Reads pre-generated artifacts from SHAPLA_DATA_DIR (defaults to the
repository's bdq-data/v1) and delegates computation to the shapla-quant binary.
Exposes Prometheus metrics and OpenAPI docs at /docs.
"""

from __future__ import annotations

import json
import os
import subprocess
from pathlib import Path
from typing import Any

from fastapi import FastAPI, HTTPException, Query
from fastapi.responses import PlainTextResponse
from prometheus_client import Counter, Histogram, generate_latest, CONTENT_TYPE_LATEST
from pydantic import BaseModel

DATA_DIR = Path(os.environ.get("SHAPLA_DATA_DIR", "bdq-data/v1")).resolve()
BIN = os.environ.get("BDQUANT_BIN", "shapla-quant")

app = FastAPI(
    title="Shapla Data Service",
    version="0.1.0",
    description="Bangladesh market data, frictions, risk and research endpoints.",
)

REQUESTS = Counter("shapla_requests_total", "Total HTTP requests", ["endpoint"])
LATENCY = Histogram("shapla_request_latency_seconds", "Request latency", ["endpoint"])


class Health(BaseModel):
    status: str
    version: str
    verified_regimes: bool
    data_dir: str
    as_of: str | None


def _run_engine(op: str, **payload: Any) -> dict[str, Any]:
    import json as _json

    request = {"op": op, **payload}
    proc = subprocess.run(
        [BIN], input=_json.dumps(request), text=True, capture_output=True, check=False
    )
    try:
        response = _json.loads(proc.stdout)
    except _json.JSONDecodeError as exc:
        raise HTTPException(502, f"engine invalid JSON: {exc}")
    if proc.returncode != 0 or "error" in response:
        raise HTTPException(502, response.get("error", "engine failure"))
    return response


def _read_json(name: str) -> Any:
    path = DATA_DIR / name
    if not path.is_file():
        raise HTTPException(404, f"{name} not found in {DATA_DIR}")
    return json.loads(path.read_text(encoding="utf-8"))


def _read_text(name: str) -> str:
    path = DATA_DIR / name
    if not path.is_file():
        raise HTTPException(404, f"{name} not found in {DATA_DIR}")
    return path.read_text(encoding="utf-8")


@app.get("/health", response_model=Health)
def health() -> Health:
    REQUESTS.labels("health").inc()
    with LATENCY.labels("health").time():
        try:
            version = _run_engine("version")
        except HTTPException:
            version = {"version": "unknown", "verified_regimes": False}
        manifest = None
        try:
            manifest = _read_json("manifest.json")
        except HTTPException:
            pass
        return Health(
            status="ok",
            version=version.get("version", "0.1.0"),
            verified_regimes=bool(version.get("verified_regimes", False)),
            data_dir=str(DATA_DIR),
            as_of=manifest.get("as_of") if manifest else None,
        )


@app.get("/frictions")
def frictions(date: str | None = Query(default=None)) -> dict[str, Any]:
    REQUESTS.labels("frictions").inc()
    with LATENCY.labels("frictions").time():
        return _run_engine("frictions", **({"date": date} if date else {}))


@app.get("/dataset/manifest")
def dataset_manifest() -> dict[str, Any]:
    REQUESTS.labels("dataset_manifest").inc()
    with LATENCY.labels("dataset_manifest").time():
        return _read_json("manifest.json")


@app.get("/dataset/index-prices")
def index_prices() -> PlainTextResponse:
    REQUESTS.labels("index_prices").inc()
    with LATENCY.labels("index_prices").time():
        return PlainTextResponse(_read_text("index_prices.csv"), media_type="text/csv")


@app.get("/dataset/snapshot")
def snapshot() -> list[dict[str, Any]]:
    REQUESTS.labels("snapshot").inc()
    with LATENCY.labels("snapshot").time():
        text = _read_text("snapshot_prices.csv")
        lines = text.splitlines()
        header = lines[0].split(",")
        out = []
        for line in lines[1:]:
            if not line.strip():
                continue
            out.append(dict(zip(header, line.split(","))))
        return out


@app.get("/risk")
def risk(returns: str = Query(..., description="comma-separated returns")) -> dict[str, Any]:
    REQUESTS.labels("risk").inc()
    with LATENCY.labels("risk").time():
        try:
            values = [float(x) for x in returns.split(",") if x.strip()]
        except ValueError as exc:
            raise HTTPException(400, str(exc))
        return _run_engine("risk", returns=values)


@app.get("/report", response_class=PlainTextResponse)
def report() -> PlainTextResponse:
    REQUESTS.labels("report").inc()
    with LATENCY.labels("report").time():
        indices = []
        import csv, io

        # Reuse the versioned CSV so the service never invents data.
        text = _read_text("index_prices.csv")
        reader = csv.DictReader(io.StringIO(text))
        grouped: dict[str, list[tuple[str, float]]] = {}
        for row in reader:
            grouped.setdefault(row["index"], []).append((row["date"], float(row["close"])))
        for code, rows in grouped.items():
            indices.append(
                {
                    "symbol": code,
                    "name": code,
                    "history": [v for _, v in rows],
                    "history_dates": [d for d, _ in rows],
                }
            )
        return PlainTextResponse(
            _run_engine("report", indices=indices)["markdown"], media_type="text/markdown"
        )


@app.get("/metrics")
def metrics() -> PlainTextResponse:
    return PlainTextResponse(generate_latest().decode("utf-8"), media_type=CONTENT_TYPE_LATEST)


@app.get("/paper-ledger")
def paper_ledger() -> dict[str, Any]:
    REQUESTS.labels("paper_ledger").inc()
    with LATENCY.labels("paper_ledger").time():
        path = DATA_DIR.parent / "paper" / "ledger.jsonl"
        if not path.is_file():
            return {"records": 0, "intact": True, "entries": []}
        entries = []
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.strip():
                entries.append(json.loads(line))
        try:
            check = _run_engine("reconcile", ledger=entries)
        except HTTPException:
            check = {"intact": False, "records": len(entries)}
        return {"records": len(entries), "intact": check["intact"], "entries": entries}
