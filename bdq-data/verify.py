#!/usr/bin/env python3
"""Verify bdq-data file checksums, row counts and basic sanity.

Standard library only. Exits non-zero on any mismatch.
"""

from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
V1 = ROOT / "v1"


def verify() -> list[str]:
    errors: list[str] = []
    manifest_path = V1 / "manifest.json"
    if not manifest_path.is_file():
        return ["manifest.json missing"]
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))

    if manifest.get("version") != "v1":
        errors.append(f"unexpected version: {manifest.get('version')}")
    if manifest.get("schema") != 2:
        errors.append(f"unexpected schema: {manifest.get('schema')}")

    for entry in manifest.get("files", []):
        path = V1 / entry["name"]
        if not path.is_file():
            errors.append(f"missing file: {entry['name']}")
            continue
        data = path.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        if digest != entry["sha256"]:
            errors.append(f"checksum mismatch: {entry['name']}")
        if len(data) != entry["bytes"]:
            errors.append(f"byte count mismatch: {entry['name']}")
        rows = len(data.decode("utf-8").splitlines()) - 1
        if rows != entry["rows"]:
            errors.append(f"row count mismatch: {entry['name']} ({rows} vs {entry['rows']})")

    prices = V1 / "index_prices.csv"
    if prices.is_file():
        lines = prices.read_text(encoding="utf-8").splitlines()
        if not lines or not lines[0].startswith("date,index,close"):
            errors.append("index_prices.csv header wrong")
        codes = {line.split(",")[1] for line in lines[1:] if "," in line}
        if codes != {"DSEX", "DS30", "DSES"}:
            errors.append(f"unexpected index codes: {sorted(codes)}")
    return errors


def main() -> int:
    errors = verify()
    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1
    print("bdq-data v1: all checksums, row counts and schema verified")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
