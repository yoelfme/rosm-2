#!/usr/bin/env python3
"""check-recorder-inputs: a prefix is checked against its own environment of a lock with two environments (#232)."""
import runpy
import tempfile
import unittest
from pathlib import Path

environment=runpy.run_path(str(Path(__file__).resolve().parents[1]/'scripts/check-recorder-inputs.py'),run_name='check')['environment']
LOCK='''version: 6
environments:
  default:
    packages:
      osx-arm64:
      - conda: https://x/a.conda
  train:
    packages:
      osx-arm64:
      - conda: https://x/a.conda
      - conda: https://x/b.conda
packages:
- conda: https://x/a.conda
  sha256: %s
''' % ('0'*64)

class Environments(unittest.TestCase):
    def test_each_environment_lists_its_own_packages(self):
        with tempfile.TemporaryDirectory() as d:
            lock=Path(d)/'pixi.lock';lock.write_text(LOCK)
            self.assertEqual(environment(lock,'default'),{'https://x/a.conda'})
            self.assertEqual(environment(lock,'train'),{'https://x/a.conda','https://x/b.conda'})
            self.assertIsNone(environment(lock,'other'))

if __name__=='__main__':unittest.main()
