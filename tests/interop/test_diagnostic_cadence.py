"""A short intentionally broken control records cadence without claiming full workload."""

import json
import os
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[2]


class DiagnosticCadence(unittest.TestCase):
    def test_missing_sequence_is_classified_without_an_invented_short_window_rate_gate(
        self,
    ):
        result = subprocess.run(
            [
                "python3",
                str(ROOT / "scripts/interop/check.py"),
                os.environ["ROSM_INTEROP_FAILED_CONTROL"],
                "--count",
                "50",
            ],
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 1)
        report = json.loads(result.stdout)
        self.assertTrue(any("topic_receive count" in x for x in report["errors"]))
        self.assertFalse(any("producer faster" in x for x in report["errors"]))
        self.assertTrue(
            all(
                any(
                    token in e
                    for token in [
                        "topic_publish count",
                        "topic_receive count",
                        "payload/sequence",
                    ]
                )
                for e in report["errors"]
            )
        )
        self.assertTrue(any(x.get("observed_hz", 0) > 105 for x in report["timing"]))


if __name__ == "__main__":
    unittest.main()
