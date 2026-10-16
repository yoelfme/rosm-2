#!/usr/bin/env python3
"""Public family-checker integrity rejection, before independent science checks."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]
FAMILIES = ['wheeled', 'mechanism', 'perception', 'resource']


def command(checker, family, root):
    return [sys.executable, str(checker), *(['capture'] if family == 'resource' else []), str(root)]


def seed(root):
    # Deliberately incomplete synthetic attempt: reaching the aborted/incomplete
    # semantic rejection establishes integrity acceptance, never native success.
    for name, value in {'request.json': {'aborted': True, 'case': 'motion', 'variant': 'J1'},
                        'profile.json': {'variant': 'P1', 'condition': 'deterministic'},
                        'attempt.json': {'status': 'aborted'}}.items():
        (root/name).write_text(json.dumps(value))
    artifacts = [{'path': p.name, 'bytes': p.stat().st_size,
                  'sha256': hashlib.sha256(p.read_bytes()).hexdigest()}
                 for p in sorted(root.iterdir())]
    return {'schema_version': 1, 'artifacts': artifacts}


class Integrity(unittest.TestCase):
    def test_embedded_checker_preserves_every_sealed_capture_byte(self):
        for family in FAMILIES:
            with self.subTest(family=family), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)/'capture'
                root.mkdir()
                seed(root)
                snapshot = root/'source'
                shutil.copytree(SCRIPTS/(family+'-reference'), snapshot,
                                ignore=shutil.ignore_patterns('__pycache__'))
                shutil.copytree(SCRIPTS/'reference_common', snapshot/'reference_common',
                                ignore=shutil.ignore_patterns('__pycache__'))
                def inventory():
                    return {p.relative_to(root).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
                            for p in root.rglob('*') if p.is_file()}
                artifacts = [{'path': name, 'sha256': digest, 'bytes': (root/name).stat().st_size}
                             for name, digest in inventory().items()]
                (root/'index.json').write_text(json.dumps({'artifacts': artifacts}))
                before = inventory()
                result = subprocess.run(command(snapshot/'check.py', family, root),
                                        capture_output=True, text=True)
                self.assertEqual(inventory(), before, result.stdout+result.stderr)
                self.assertNotEqual(result.returncode, 0)
                reason = 'attempt' if family == 'perception' else 'result.json' if family == 'resource' else 'aborted'
                self.assertIn(reason, result.stdout, result.stdout+result.stderr)
                help_result = subprocess.run([sys.executable, str(snapshot/'run.py'), '--help'],
                                             capture_output=True, text=True)
                self.assertEqual(help_result.returncode, 0, help_result.stdout+help_result.stderr)
                self.assertEqual(inventory(), before, help_result.stdout+help_result.stderr)
                if family == 'perception':
                    comparison = subprocess.run([sys.executable, str(snapshot/'compare.py'), str(root), str(root)],
                                                capture_output=True, text=True)
                    self.assertNotEqual(comparison.returncode, 0)
                    self.assertIn('attempt', comparison.stdout, comparison.stdout+comparison.stderr)
                    self.assertEqual(inventory(), before, comparison.stdout+comparison.stderr)

    def test_checker_runs_from_a_self_contained_source_snapshot(self):
        for family in FAMILIES:
            with self.subTest(family=family), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)/'capture'
                root.mkdir()
                index = seed(root)
                index['artifacts'].append(index['artifacts'][0].copy())
                (root/'index.json').write_text(json.dumps(index))
                snapshot = Path(tmp)/'source'
                shutil.copytree(SCRIPTS/(family+'-reference'), snapshot,
                                ignore=shutil.ignore_patterns('__pycache__'))
                shutil.copytree(SCRIPTS/'reference_common', snapshot/'reference_common',
                                ignore=shutil.ignore_patterns('__pycache__'))
                result = subprocess.run(command(snapshot/'check.py', family, root),
                                        capture_output=True, text=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn('duplicate artifact path', result.stdout, result.stdout+result.stderr)

    def test_unsafe_paths_and_wrong_bytes_are_rejected_by_every_family(self):
        for family in FAMILIES:
            for mutation, reason in [('unchanged', 'attempt' if family == 'perception' else 'result.json' if family == 'resource' else 'aborted'),
                                     ('absolute', 'unsafe'), ('parent', 'unsafe'), ('alias', 'unsafe'),
                                     ('symlink', 'unsafe'), ('symlink_escape', 'unsafe'),
                                     ('unindexed', 'inventory incomplete'), ('wrong_bytes', 'hash changed'),
                                     ('wrong_size', 'hash changed')]:
                with self.subTest(family=family, mutation=mutation), tempfile.TemporaryDirectory() as tmp:
                    root = Path(tmp)/'capture'
                    root.mkdir()
                    index = seed(root)
                    first = index['artifacts'][0]
                    if mutation == 'absolute':
                        first['path'] = str(root/first['path'])
                    elif mutation == 'parent':
                        first['path'] = '../capture/'+first['path']
                    elif mutation == 'alias':
                        first['path'] = './'+first['path']
                    elif mutation in ['symlink', 'symlink_escape']:
                        original = root/first['path']
                        target = root/'request.json' if mutation == 'symlink' else root.parent/'outside'
                        if mutation == 'symlink_escape':
                            target.write_bytes(original.read_bytes())
                        original.unlink()
                        original.symlink_to(target)
                    elif mutation == 'unindexed':
                        (root/'extra').write_text('unindexed')
                    elif mutation == 'wrong_bytes':
                        (root/first['path']).write_text('changed')
                    elif mutation == 'wrong_size':
                        first['bytes'] += 1
                    (root/'index.json').write_text(json.dumps(index))
                    result = subprocess.run(command(SCRIPTS/(family+'-reference')/'check.py', family, root),
                                            capture_output=True, text=True)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(reason, result.stdout, result.stdout+result.stderr)

    def test_duplicate_artifacts_are_rejected_before_semantic_analysis(self):
        for family in FAMILIES:
            with self.subTest(family=family), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                index = seed(root)
                index['artifacts'].append(index['artifacts'][0].copy())
                (root/'index.json').write_text(json.dumps(index))
                result = subprocess.run(command(SCRIPTS/(family+'-reference')/'check.py', family, root),
                                        capture_output=True, text=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn('duplicat', result.stdout, result.stdout+result.stderr)


if __name__ == '__main__':
    unittest.main()
