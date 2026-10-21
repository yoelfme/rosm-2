"""Adversarial checks at the retained-trace CLI boundary; use an actual peer capture."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


class CaptureIntegrity(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.path = Path(self.tmp.name) / "capture"
        shutil.copytree(os.environ["ROSM_INTEROP_CAPTURE"], self.path)
        self.addCleanup(self.tmp.cleanup)
        self.count = json.loads((self.path / "result.json").read_text())["count"]

    def check_rejected(self):
        result = subprocess.run(
            [
                "python3",
                str(ROOT / "scripts/interop/check.py"),
                str(self.path),
                "--count",
                str(self.count),
            ],
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 1, result.stdout)
        parsed = json.loads(result.stdout)
        self.assertFalse(parsed["passed"])
        self.assertTrue(parsed["errors"])

    def test_unsealed_output_is_not_success(self):
        (self.path / "capture.json").unlink(missing_ok=True)
        self.check_rejected()

    def test_truncated_json_has_machine_readable_failure(self):
        p = self.path / "a.stdout.jsonl"
        p.write_bytes(p.read_bytes() + b'{"unfinished":')
        self.check_rejected()


if __name__ == "__main__":
    unittest.main()
