"""Re-evaluate immutable original worker output without repeating external operations."""

import json
import os
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[2]


class RecheckFullCapture(unittest.TestCase):
    def test_all_original_full_counts_and_negative_controls(self):
        output = Path(os.environ["ROSM_INTEROP_RECHECK_OUTPUT"])
        result = subprocess.run(
            [
                "python3",
                str(ROOT / "scripts/interop/run.py"),
                "verify-capture",
                os.environ["ROSM_INTEROP_FULL_CAPTURE"],
                "--output",
                str(output),
            ],
            cwd=ROOT,
            timeout=120,
        )
        self.assertEqual(result.returncode, 0)
        report = json.loads((output / "summary.json").read_text())
        self.assertEqual(report["scope"], "local harness self-verification")
        self.assertFalse(report["independent_lan_qualified"])
        self.assertEqual(len(report["positive"]), 6)
        self.assertEqual(len(report["isolation"]), 6)
        for row in report["positive"]:
            self.assertTrue(row["passed"])
            self.assertEqual(len(row["matrix"]), 12)
            for item in row["matrix"]:
                self.assertEqual(
                    item["observed"],
                    {"topic": 10000, "service": 100, "action": 20}[item["operation"]],
                )
        self.assertTrue(all(x["passed"] for x in report["isolation"]))
        for fault in ["payload", "missing-sequence", "operation-attribution"]:
            self.assertTrue(report["broken_controls"][fault]["detected"])
            self.assertEqual(len(report["broken_controls"][fault]["attempts"]), 6)


if __name__ == "__main__":
    unittest.main()
