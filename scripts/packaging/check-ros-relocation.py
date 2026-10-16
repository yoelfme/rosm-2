#!/usr/bin/env python3
"""Native public-boundary check; no simulator and no mock ROS implementation."""
import argparse
import json
from pathlib import Path
import subprocess

p = argparse.ArgumentParser()
p.add_argument('--assembly', required=True, type=Path)
p.add_argument('--output', required=True, type=Path)
a = p.parse_args()
a.output.mkdir(parents=True, exist_ok=False)
app = a.assembly / 'ROSM.app/Contents'
cmd = [str(app / 'MacOS/rosm'), '--manifest', str(app / 'Resources/release.json'), '--payload-root', str(a.assembly / 'payloads'), '--state-dir', str(a.output / 'state'), 'exec', 'python', '-I', '-B', str(app / 'Resources/diagnose-ros.py')]
(a.output / 'command.json').write_text(json.dumps(cmd, indent=2) + '\n')
try:
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=30, env={'PATH': '/usr/bin:/bin'})
    (a.output / 'stdout.txt').write_text(result.stdout)
    (a.output / 'stderr.txt').write_text(result.stderr)
    assert result.returncode == 0, result.stderr
    origins = json.loads(result.stdout)
    assert origins['rmw'] == 'rmw_fastrtps_cpp'
    assert origins['outside_payload'] == [], origins['outside_payload']
except Exception as e:
    (a.output / 'failure.txt').write_text(repr(e) + '\n')
    raise
