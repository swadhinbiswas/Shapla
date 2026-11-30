"""End-to-end tests: Python API -> Rust engine -> JSON response.

Run with `python3 -m unittest discover -s bdquant/tests` from the repo root.
Set BDQUANT_BIN to test a specific build.
"""

from __future__ import annotations

import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import bdquant as bq  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent.parent
FIXTURE = ROOT / "tests" / "fixtures" / "dse_index_history.json"


class EngineTests(unittest.TestCase):
    def test_version_and_verified_rules(self):
        v = bq.version()
        self.assertEqual(v["engine"], "shapla-quant")
        self.assertTrue(v["verified_regimes"])

    def test_frictions_are_the_verified_schedule(self):
        f = bq.frictions("2026-11-30")
        self.assertEqual(f["commission_buy_pct"], 0.50)
        self.assertEqual(f["exchange_fee_pct"], 0.025)
        self.assertEqual(f["cdbl_fee_pct"], 0.015)
        self.assertEqual(f["ait_sell_pct"], 0.05)
        self.assertAlmostEqual(f["all_in_buy_pct"], 0.5901, places=4)
        self.assertEqual(f["settlement_days"], 2)
        self.assertEqual(f["settlement_days_z"], 3)
        self.assertTrue(f["sources"])
        self.assertEqual(f["verified_on"], "2026-11-29")

    def test_risk_metrics(self):
        r = bq.risk_metrics([0.01, -0.02, 0.03, 0.005, -0.01])
        self.assertEqual(r["observations"], 5)
        self.assertIsNotNone(r["sharpe"])
        self.assertGreater(r["var_95"], 0.0)
        self.assertGreaterEqual(r["expected_shortfall"], r["var_95"])

    def test_signals_and_ic(self):
        sig = [1.0, 2.0, 3.0, 4.0, 5.0]
        fwd = [0.01, 0.02, 0.03, 0.04, 0.05]
        out = bq.signal_metrics(signals=sig, forward_returns=fwd)
        self.assertAlmostEqual(out["information_coefficient"], 1.0, places=6)
        self.assertEqual(out["ranks"], [1.0, 2.0, 3.0, 4.0, 5.0])

    def test_validation_is_deterministic_and_deflates(self):
        returns = [0.01, -0.02, 0.03, 0.0, 0.015, -0.005, 0.02, 0.01]
        a = bq.validate(returns, trials=1, bootstrap=200)
        b = bq.validate(returns, trials=1, bootstrap=200)
        self.assertEqual(a["bootstrap_ci"], b["bootstrap_ci"])
        self.assertGreater(a["deflated_sharpe"], bq.validate(returns, trials=100)["deflated_sharpe"])

    def test_backtest_frictions_and_rejections(self):
        buy = bq.backtest.order("2026-11-30", "GP", "buy", 100, 100.0)
        sell = bq.backtest.order("2026-12-01", "GP", "sell", 100, 110.0)
        out = bq.run_backtest([buy, sell], initial_cash=100_000.0)
        self.assertEqual([f["reason"] for f in out["fills"]], ["Filled", "Filled"])
        locked = bq.run_backtest([
            bq.backtest.order("2026-11-30", "GP", "buy", 10, 100.0, day_change_pct=10.0)
        ])
        self.assertEqual(locked["fills"][0]["reason"], "CircuitLocked")
        z = bq.run_backtest([
            bq.backtest.order("2026-11-30", "ZCO", "buy", 10, 100.0, category="Z")
        ])
        self.assertEqual(z["fills"][0]["reason"], "CategoryExcluded")

    def test_report_from_real_fixture(self):
        idx = bq.load_index_history(FIXTURE, "DSEX")
        self.assertGreater(len(idx["history"]), 10)
        md = bq.generate_report([idx])
        self.assertIn("Bangladesh market research report", md)
        self.assertIn("dse.com.bd/api/live/index-history", md)
        self.assertIn("Deflated Sharpe", md)
        self.assertNotIn("PLACEHOLDER", md)

    def test_ledger_chain_verification(self):
        self.assertTrue(bq.verify_ledger([])["intact"])
        a = bq.seal_signal_day(
            date="2026-11-29",
            generated_at="2026-11-29T10:00:00Z",
            regime="exchange-set-parameters-2026",
            signals=[{
                "symbol": "GP", "score": 71.25, "price": 100.0,
                "change_pct": 1.0, "turnover": 1e6, "reason": "top_decile",
            }],
        )
        b = bq.seal_signal_day(
            date="2026-11-30",
            generated_at="2026-11-30T10:00:00Z",
            regime="exchange-set-parameters-2026",
            signals=[],
            prev_hash=a["hash"],
        )
        self.assertTrue(bq.verify_ledger([a, b])["intact"])
        tampered = dict(b)
        tampered["date"] = "2026-12-01"
        out = bq.verify_ledger([a, tampered])
        self.assertFalse(out["intact"])
        self.assertEqual(out["records"], 2)


class DatasetTests(unittest.TestCase):
    def test_committed_dataset_integrity(self):
        import importlib.util
        path = ROOT / "bdq-data" / "verify.py"
        spec = importlib.util.spec_from_file_location("bdq_verify", path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        self.assertEqual(module.verify(), [])


if __name__ == "__main__":
    unittest.main()
