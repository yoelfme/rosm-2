#!/usr/bin/env python3
"""Public CLI checks. Real attempts are retained; negative mutations are isolated copies.

ROSM_REFERENCE_TRIAL may point to an existing final capture to avoid rerunning it.
Otherwise a new attempt is retained under .reference/reference-cli-tests/.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
import uuid

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]


def invoke(*args):
    return subprocess.run([sys.executable, str(HERE / 'check.py'), *map(str,args)], capture_output=True, text=True)


def rehash(trial):
    # Models a producer resealing semantically invalid raw data. Integrity alone
    # cannot substitute for completeness/units/oracle checks.
    for filename, key in [('manifest.json','artifacts'),('index.json','manifests')]:
        path=trial/filename
        data=json.loads(path.read_text())
        for entry in data[key]:
            raw=(trial/entry['path']).read_bytes()
            entry.update(bytes=len(raw),sha256=hashlib.sha256(raw).hexdigest())
        path.write_text(json.dumps(data))


class ReferenceTrial(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        existing=os.environ.get('ROSM_REFERENCE_TRIAL')
        cls.trial=Path(existing).resolve() if existing else REPO/'.reference/reference-cli-tests'/uuid.uuid4().hex
        if not existing:
            result=subprocess.run([sys.executable,str(HERE/'run.py'),'--output',str(cls.trial),
                                   '--trial-id','test-'+cls.trial.name,'--seed','39'],capture_output=True,text=True)
            if result.returncode: raise RuntimeError(result.stdout+result.stderr)

    def test_real_reference_capture_is_complete(self):
        checked=invoke(self.trial)
        self.assertEqual(checked.returncode,0,checked.stdout+checked.stderr)
        report=json.loads(checked.stdout)
        self.assertEqual(report['comparison'],'valid_descriptive_only')
        self.assertEqual(report['gate_result'],'blocked')
        self.assertEqual(report['samples'],1200)
        self.assertEqual(report['oracle']['z_at_0_5_s_m'],0.775)

    def test_contact_solver_defaults_are_observed_and_frozen(self):
        checked=invoke(self.trial)
        self.assertEqual(checked.returncode,0,checked.stdout)
        self.assertEqual(json.loads(checked.stdout)['effective']['contact_constraint'],{
            'error_allowance_m':0.0,'error_reduction_parameter':0.01,
            'max_error_reduction_velocity_m_s':0.001,'constraint_force_mixing':0.00001})

    def test_public_checker_cannot_disable_integrity(self):
        self.assertNotEqual(invoke(self.trial,'--unsealed').returncode,0)

    def test_corrupt_missing_samples_units_and_wrong_oracle_fail_closed(self):
        def changed_hash(trial):
            with (trial/'raw.jsonl').open('a') as stream: stream.write(' ')
        def missing_sample(trial):
            raw=trial/'raw.jsonl'; raw.write_text('\n'.join(raw.read_text().splitlines()[1:])+'\n'); rehash(trial)
        def units(trial):
            raw=trial/'raw.jsonl'; raw.write_text(raw.read_text().replace('"length_unit":"m"','"length_unit":"cm"')); rehash(trial)
        def oracle(trial):
            path=trial/'oracle.json'; data=json.loads(path.read_text()); data['gravity_z_m_s2']=-1.62; path.write_text(json.dumps(data)); rehash(trial)
        for name,mutate,reason in [('hash',changed_hash,'hash changed'),('sample',missing_sample,'missing samples'),
                                   ('units',units,'inconsistent units'),('oracle',oracle,'oracle inputs disagree')]:
            with self.subTest(name=name),tempfile.TemporaryDirectory(prefix='rosm-reference-negative-') as directory:
                trial=Path(directory)/'trial'; shutil.copytree(self.trial,trial); mutate(trial)
                checked=invoke(trial)
                self.assertNotEqual(checked.returncode,0,checked.stdout)
                report=json.loads(checked.stdout)
                self.assertEqual(report['comparison'],'invalid')
                self.assertIn(reason,report['reason'])

    def test_unavailable_container_launcher_retains_failed_attempt(self):
        with tempfile.TemporaryDirectory(prefix='rosm-reference-launch-') as directory:
            directory=Path(directory)
            (directory/'git').symlink_to(shutil.which('git'))
            trial=directory/'trial'
            result=subprocess.run([sys.executable,str(HERE/'run.py'),'--output',str(trial),
                                   '--trial-id','no-launcher','--seed','39'],
                                  env={**os.environ,'PATH':str(directory)},capture_output=True,text=True)
            self.assertNotEqual(result.returncode,0)
            self.assertTrue((trial/'index.json').is_file(),result.stderr)
            self.assertEqual(json.loads((trial/'manifest.json').read_text())['result'],'fail')

    def test_capture_refuses_to_overwrite_an_existing_attempt(self):
        before=(self.trial/'manifest.json').read_bytes()
        result=subprocess.run([sys.executable,str(HERE/'run.py'),'--output',str(self.trial),
                               '--trial-id','overwrite','--seed','39'],capture_output=True,text=True)
        self.assertNotEqual(result.returncode,0)
        self.assertEqual(before,(self.trial/'manifest.json').read_bytes())

if __name__=='__main__': unittest.main()
