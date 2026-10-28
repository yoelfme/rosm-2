#!/usr/bin/env python3
"""Harmonic payload check (#190): the six gz versions decide, the record identity is a diagnostic."""
import json
import re
import runpy
import tempfile
import unittest
from pathlib import Path

describe=runpy.run_path(str(Path(__file__).resolve().parents[1]/'workers/harmonic/payload.py'))['describe']
# Known-good literals from runtime-inputs/harmonic/pixi.lock, as the #187 experiment table lists them.
LOCKED={'libgz-sim8':'8.10.0','libgz-transport13':'13.5.0','libgz-msgs10':'10.3.2',
        'libgz-sensors8':'8.2.2','libgz-rendering8':'8.2.2','libgz-physics7':'7.5.0'}

class PayloadCheck(unittest.TestCase):
    def setUp(self):
        self.directory=tempfile.TemporaryDirectory();self.prefix=Path(self.directory.name)
        (self.prefix/'conda-meta').mkdir()
    def tearDown(self):
        self.directory.cleanup()
    def record(self,name,version,build='h0_0'):
        (self.prefix/'conda-meta'/f'{name}-{version}-{build}.json').write_text(json.dumps(
            {'name':name,'version':version,'build':build,'sha256':'ab'*32,
             'url':f'https://prefix.dev/conda-forge/osx-arm64/{name}-{version}-{build}.conda'}))
    def test_matching_versions_are_accepted_and_the_record_identity_is_a_diagnostic(self):
        for name,version in LOCKED.items():self.record(name,version)
        self.record('libgz-common5','5.7.1','h74aa994_10')
        versions=describe(self.prefix)
        for name,version in LOCKED.items():self.assertEqual(versions[name],version+' h0_0')
        self.assertEqual(versions['package_records_match'],'false')
        for key in ('package_records_sha256','runtime_lock_sha256'):self.assertRegex(versions[key],r'^[a-f0-9]{64}$')
    def test_one_mismatched_version_is_refused_naming_the_package_and_both_versions(self):
        for name,version in LOCKED.items():self.record(name,'8.9.0' if name=='libgz-sim8' else version)
        with self.assertRaises(ValueError) as refused:describe(self.prefix)
        self.assertEqual(str(refused.exception),'libgz-sim8 8.9.0 does not match the Harmonic lock 8.10.0')
    def test_a_missing_package_is_refused_naming_it(self):
        for name,version in LOCKED.items():
            if name!='libgz-physics7':self.record(name,version)
        with self.assertRaises(ValueError) as refused:describe(self.prefix)
        self.assertEqual(str(refused.exception),'libgz-physics7 is not installed in the selected prefix; the Harmonic lock pins 7.5.0')

if __name__=='__main__':unittest.main()
