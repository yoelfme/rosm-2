#!/usr/bin/env python3
"""Public calibration CLI checks: plans and whole-trial summaries, not physics."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

CLI = Path(__file__).with_name('cli.py')

class CalibrationCLI(unittest.TestCase):
    def test_plan_keeps_all_conditions_and_disjoint_trial_roles(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/'plan.json'
            run = subprocess.run([sys.executable, str(CLI), 'plan', '--output', str(path)], capture_output=True, text=True)
            self.assertEqual(run.returncode, 0, run.stderr)
            plan = json.loads(path.read_text())
            self.assertEqual(len(plan['conditions']), 20)
            self.assertEqual(plan['scientific_claim'], 'blocked')
            for condition in plan['conditions']:
                trials = condition['trials']
                independent = [x['seed'] for x in trials if x['role'] == 'independent']
                repeat = [x['seed'] for x in trials if x['role'] == 'fixed-seed-repeat']
                self.assertEqual(len(set(independent)), 10)
                self.assertEqual(len(repeat), 3)
                self.assertEqual(len(set(repeat)), 1)
                self.assertNotIn(repeat[0], independent)
                self.assertEqual(condition['measurement_s'], 60)
                self.assertIsNone(condition['held_out_seeds'])
            self.assertEqual(sum(x['executable'] for x in plan['conditions']), 4)

    def test_capture_request_records_provisional_window_and_rejects_changed_plan(self):
        with tempfile.TemporaryDirectory() as directory:
            plan = Path(directory)/'plan.json'
            subprocess.run([sys.executable, str(CLI), 'plan', '--output', str(plan)], check=True)
            command = [sys.executable, str(CLI), 'capture', '--plan', str(plan), '--trial', 'J1-motion-independent-01', '--output', str(Path(directory)/'capture'), '--dry-run']
            result = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            request = json.loads(result.stdout)['request']
            self.assertEqual(request['planned_iterations'], 80000)
            self.assertEqual(request['pilot']['settling_s'], 20)
            self.assertEqual(request['pilot']['measurement_s'], 60)
            body = json.loads(plan.read_text()); body['conditions'][6]['measurement_s'] = 1
            plan.write_text(json.dumps(body))
            result = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(result.returncode, 1)
            self.assertIn('plan differs', result.stderr)

    def test_summary_uses_whole_trials_and_separates_repeats(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/'trials.json'
            output = Path(directory)/'summary.json'
            trials = [{'id': str(i), 'condition': 'J1-motion', 'seed': seed,
                       'role': role, 'settling_s': 20, 'measurement_s': 60,
                       'metrics': {'joint1.velocity_mean': value}}
                      for i, (seed, role, value) in enumerate([(1,'independent',1), (2,'independent',3), (9,'fixed-seed-repeat',10), (9,'fixed-seed-repeat',14)])]
            path.write_text(json.dumps({'purpose': 'synthetic', 'trials': trials}))
            run = subprocess.run([sys.executable, str(CLI), 'summarize', '--input', str(path), '--output', str(output)], capture_output=True, text=True)
            self.assertEqual(run.returncode, 0, run.stderr)
            result = json.loads(output.read_text())
            groups = result['groups']['J1-motion']
            self.assertEqual(groups['independent']['metrics']['joint1.velocity_mean']['mean'], 2)
            self.assertAlmostEqual(groups['independent']['metrics']['joint1.velocity_mean']['sample_sd'], 2**.5)
            self.assertEqual(groups['fixed-seed-repeat']['metrics']['joint1.velocity_mean']['mean'], 12)
            self.assertIsNone(groups['independent']['metrics']['joint1.velocity_mean']['confidence_interval'])
            self.assertFalse(groups['pilot_minima_met'])
            self.assertEqual(result['scientific_claim'], 'blocked')
            trials[1]['seed'] = 1
            path.write_text(json.dumps({'purpose': 'synthetic', 'trials': trials}))
            failed = subprocess.run([sys.executable, str(CLI), 'summarize', '--input', str(path), '--output', str(Path(directory)/'invalid.json')], capture_output=True, text=True)
            self.assertEqual(failed.returncode, 1)
            self.assertIn('duplicate independent seed', failed.stderr)

if __name__ == '__main__':
    unittest.main()
