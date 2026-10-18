#!/usr/bin/env python3
"""Public calibration CLI checks: plans and whole-trial summaries, not physics."""
import json
import os
import hashlib
import shutil
import gzip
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
                self.assertTrue(all(seed < 2**31 for seed in independent+repeat))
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

    @unittest.skipUnless(os.getenv('CALIBRATION_ANALYSIS_ARCHIVE'), 'set immutable construction analysis archive')
    def test_frozen_import_preserves_failures_and_never_counts_construction_as_pilot(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory)/'import.json'
            result = subprocess.run([sys.executable, str(CLI), 'import-construction', '--archive', os.environ['CALIBRATION_ANALYSIS_ARCHIVE'], '--output', str(output)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            data = json.loads(output.read_text())
            self.assertEqual(len(data['original_attempts']), 23)
            self.assertEqual(sum(len(v['attempts']) for v in data['historical_ledgers'].values()), 49)
            self.assertEqual(len(data['trials']), 8)
            self.assertTrue(all(t['role'] == 'construction' for t in data['trials']))
            self.assertEqual(data['summary']['groups']['J1-motion']['construction']['metrics']['freefall.max_z_residual_m']['mean'], 0.0029693999999942655)
            self.assertTrue(any(t['attempt']['launcher_exit'] != 0 for t in data['original_attempts']))
            self.assertTrue(all(not g['pilot_minima_met'] for g in data['summary']['groups'].values()))

    @unittest.skipUnless(os.getenv('CALIBRATION_PILOT_CAPTURE'), 'set complete provisional motion capture')
    def test_pilot_import_uses_only_post_settling_samples(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory)/'import.json'
            result = subprocess.run([sys.executable, str(CLI), 'import-pilot', '--capture', os.environ['CALIBRATION_PILOT_CAPTURE'], '--output', str(output)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            data = json.loads(output.read_text())
            self.assertEqual(data['measured_samples'], 60000)
            self.assertEqual(data['observed_window_ns'], [20001000000, 80000000000])
            self.assertEqual(data['trial']['measurement_s'], 60)
            self.assertEqual(data['trial']['settling_s'], 20)
            self.assertEqual(data['scientific_claim'], 'blocked')
            self.assertEqual(len(data['trial']['metrics']), 6)

    @unittest.skipUnless(os.getenv('CALIBRATION_PILOT_CAPTURE'), 'set complete provisional motion capture')
    def test_resealed_capture_cannot_substitute_another_reference_image(self):
        with tempfile.TemporaryDirectory() as directory:
            capture = Path(directory)/'capture'
            shutil.copytree(os.environ['CALIBRATION_PILOT_CAPTURE'], capture)
            path = capture/'launcher.json'; launcher = json.loads(path.read_text())
            launcher['image'] = 'sha256:'+'0'*64; path.write_text(json.dumps(launcher))
            index = json.loads((capture/'index.json').read_text())
            entry = next(e for e in index['artifacts'] if e['path'] == 'launcher.json')
            entry['sha256'] = hashlib.sha256(path.read_bytes()).hexdigest(); entry['bytes'] = path.stat().st_size
            (capture/'index.json').write_text(json.dumps(index))
            result = subprocess.run([sys.executable,str(CLI),'import-pilot','--capture',str(capture),'--output',str(Path(directory)/'result.json')], capture_output=True,text=True)
            self.assertEqual(result.returncode,1)
            self.assertIn('reference image differs',result.stderr)

    @unittest.skipUnless(os.getenv('CALIBRATION_TRANSIENT_CAPTURE'), 'set complete transient capture')
    def test_missing_contact_depth_is_not_imported_as_zero(self):
        with tempfile.TemporaryDirectory() as directory:
            capture = Path(directory)/'capture'
            shutil.copytree(os.environ['CALIBRATION_TRANSIENT_CAPTURE'], capture)
            path = capture/'truth.jsonl.gz'
            with gzip.open(path, 'rt') as stream:
                rows = [json.loads(line) for line in stream]
            removed = 0
            for row in rows:
                for contact in row['contacts']:
                    for point in contact['points']:
                        if 'depth_m' in point:
                            del point['depth_m']; removed += 1
            self.assertGreater(removed, 0)
            with gzip.open(path, 'wt') as stream:
                for row in rows:
                    stream.write(json.dumps(row)+'\n')
            index = json.loads((capture/'index.json').read_text())
            entry = next(e for e in index['artifacts'] if e['path'] == 'truth.jsonl.gz')
            entry['sha256'] = hashlib.sha256(path.read_bytes()).hexdigest(); entry['bytes'] = path.stat().st_size
            (capture/'index.json').write_text(json.dumps(index))
            result = subprocess.run([sys.executable,str(CLI),'import-pilot','--capture',str(capture),'--output',str(Path(directory)/'result.json')], capture_output=True,text=True)
            self.assertEqual(result.returncode,1)
            self.assertIn('contact depth unavailable',result.stderr)

    def test_transient_plan_keeps_event_at_zero_and_full_observation_window(self):
        with tempfile.TemporaryDirectory() as directory:
            plan = Path(directory)/'plan.json'
            result = subprocess.run([sys.executable, str(CLI), 'plan', '--version', '3', '--output', str(plan)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            body = json.loads(plan.read_text())
            self.assertTrue(all(c['executable'] for c in body['conditions']))
            for trial_id in ('J1-freefall-independent-01','P2-noise-independent-01','W2-collision-independent-01'):
                result = subprocess.run([sys.executable, str(CLI), 'capture', '--plan', str(plan), '--trial', trial_id, '--output', str(Path(directory)/trial_id), '--dry-run'], capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stderr)
                request = json.loads(result.stdout)['request']
                self.assertEqual(request['planned_iterations'], 60000)
                self.assertEqual(request['pilot']['settling_s'], 0)
                self.assertEqual(request['pilot']['measurement_s'], 60)
                self.assertEqual(request['transport_warmup_paused_wall_s'], 2)
                self.assertEqual(request['pilot']['version'], 3)

    def test_summary_rejects_comparing_trials_with_different_capture_protocols(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/'trials.json'
            rows = [{'id': str(i), 'condition': 'J1-motion', 'seed': i,
                     'role': 'independent', 'settling_s': 20, 'measurement_s': 60,
                     'protocol_sha256': protocol, 'metrics': {'error': 1}}
                    for i, protocol in enumerate(['a'*64, 'b'*64])]
            path.write_text(json.dumps({'purpose': 'synthetic', 'trials': rows}))
            run = subprocess.run([sys.executable, str(CLI), 'summarize', '--input', str(path), '--output', str(Path(directory)/'result.json')], capture_output=True, text=True)
            self.assertEqual(run.returncode, 1)
            self.assertIn('capture protocol differs', run.stderr)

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
