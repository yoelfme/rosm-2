"""Public-command acceptance test; needs the explicitly selected native closure and image."""

import json
import os
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[2]


class FullFixtureControls(unittest.TestCase):
    def test_independently_built_full_workloads_and_live_negative_controls(self):
        output = Path(os.environ["ROSM_INTEROP_OUTPUT"]).resolve()
        command = [
            "python3",
            str(ROOT / "scripts/interop/run.py"),
            "self-verify",
            "--native-prefix",
            os.environ["ROSM_INTEROP_NATIVE_PREFIX"],
            "--image",
            os.environ["ROSM_INTEROP_IMAGE"],
            "--output",
            str(output),
        ]
        result = subprocess.run(command, cwd=ROOT, timeout=1200)
        self.assertEqual(result.returncode, 0, str(output))
        report = json.loads((output / "summary.json").read_text())
        self.assertEqual(report["scope"], "local harness self-verification")
        self.assertFalse(report["independent_lan_qualified"])
        self.assertEqual(len(report["positive"]), 6)
        for row in report["positive"]:
            self.assertTrue(row["passed"], row)
            self.assertEqual(len(row["matrix"]), 12)
            for item in row["matrix"]:
                self.assertEqual(
                    item["observed"],
                    {"topic": 10000, "service": 100, "action": 20}[item["operation"]],
                )
        self.assertEqual(len(report["isolation"]), 6)
        self.assertTrue(all(row["passed"] for row in report["isolation"]))
        for fault in ["payload", "missing-sequence", "operation-attribution"]:
            self.assertTrue(report["broken_controls"][fault]["detected"])


if __name__ == "__main__":
    unittest.main()
