"""FastAPI service tests (TestClient, no network)."""

from __future__ import annotations

import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent.parent
sys.path.insert(0, str(ROOT / "services" / "api"))

os.environ.setdefault("SHAPLA_DATA_DIR", str(ROOT / "bdq-data" / "v1"))
os.environ.setdefault("BDQUANT_BIN", str(ROOT / "target" / "release" / "shapla-quant"))

from fastapi.testclient import TestClient  # noqa: E402
from main import app  # noqa: E402

client = TestClient(app)


def test_health() -> None:
    r = client.get("/health")
    assert r.status_code == 200
    body = r.json()
    assert body["status"] == "ok"
    assert body["verified_regimes"] is True


def test_dataset_manifest() -> None:
    r = client.get("/dataset/manifest")
    assert r.status_code == 200
    body = r.json()
    assert body["version"] == "v1"
    assert body["schema"] == 2
    assert any(f["name"] == "index_prices.csv" for f in body["files"])


def test_frictions() -> None:
    r = client.get("/frictions", params={"date": "2026-11-30"})
    assert r.status_code == 200
    body = r.json()
    assert abs(body["all_in_buy_pct"] - 0.5901) < 1e-9
    assert body["verified"] is True


def test_metrics_endpoint() -> None:
    r = client.get("/metrics")
    assert r.status_code == 200
    assert "shapla_requests_total" in r.text


def test_risk_endpoint() -> None:
    r = client.get("/risk", params={"returns": "0.01,-0.02,0.03"})
    assert r.status_code == 200
    assert r.json()["observations"] == 3
