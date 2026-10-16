#!/usr/bin/env python3
"""Public launch failure retention, using a failing external Docker boundary."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]


class CaptureLifecycle(unittest.TestCase):
    def test_each_family_retains_failed_launch_and_every_shared_source_byte(self):
        for family, options in [('wheeled', ['--variant', 'W1', '--case', 'motion']),
                                ('mechanism', ['--variant', 'J1', '--case', 'motion']),
                                ('perception', ['--variant', 'P1', '--condition', 'noise']),
                                ('resource', ['--case', 'relative'])]:
            with self.subTest(family=family), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                binary = root/'bin'
                binary.mkdir()
                docker = binary/'docker'
                docker.write_text('#!'+sys.executable+'\nimport json,sys\nfrom pathlib import Path\n'
                                  'mount=next(v for v in sys.argv if v.startswith("type=bind,src=") and v.endswith(",dst=/evidence"))\n'
                                  'root=Path(mount.split("src=",1)[1].rsplit(",dst=",1)[0])\n'
                                  '(root/"environment.json").write_text(json.dumps({"container_environment": "retained"}))\n'
                                  'print("injected external Docker launch failure")\nsys.exit(17)\n')
                docker.chmod(0o700)
                out = root/'capture'
                result = subprocess.run([sys.executable, str(SCRIPTS/(family+'-reference')/'run.py'),
                                         '--output', str(out), *([] if family == 'resource' else ['--seed', '1']), *options],
                                        env={**os.environ, 'PATH': str(binary)+os.pathsep+os.environ['PATH']},
                                        capture_output=True, text=True)
                self.assertEqual(result.returncode, 17, result.stdout+result.stderr)
                attempt = json.loads((out/'attempt.json').read_text())
                self.assertEqual(attempt['status'], 'failed')
                self.assertEqual(attempt['launcher_exit'], 17)
                self.assertIn('injected external Docker', (out/'container.log').read_text())
                launcher = json.loads((out/'launcher.json').read_text())
                self.assertIn('--network', launcher['command'])
                self.assertEqual(launcher['image'], launcher['command'][-4])
                self.assertEqual(json.loads((out/'environment.json').read_text()),
                                 {'container_environment': 'retained'})
                state = json.loads((out/'source-state.json').read_text())
                self.assertEqual(state.get('shared_source_snapshot'), 'source/reference_common')
                artifacts = {v['path']: v for v in json.loads((out/'index.json').read_text())['artifacts']}
                for source in (SCRIPTS/'reference_common').glob('*.py'):
                    name = 'source/reference_common/'+source.name
                    self.assertEqual((out/name).read_bytes(), source.read_bytes())
                    self.assertEqual(artifacts[name]['sha256'], hashlib.sha256(source.read_bytes()).hexdigest())


if __name__ == '__main__':
    unittest.main()
