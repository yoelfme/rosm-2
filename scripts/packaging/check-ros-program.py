#!/usr/bin/env python3
"""Run original ros2 and demo_nodes_py bodies through the selected entry point."""
import argparse
import json
import os
from pathlib import Path
import signal
import subprocess
import time

p = argparse.ArgumentParser()
p.add_argument('--app', required=True, type=Path)
p.add_argument('--payload-root', required=True, type=Path)
p.add_argument('--output', required=True, type=Path)
p.add_argument('--sandbox-profile', type=Path)
a = p.parse_args()
a.app = a.app.resolve()
a.payload_root = a.payload_root.resolve()
a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=False)
cmd = [str(a.app / 'Contents/MacOS/rosm'), '--manifest', str(a.app / 'Contents/Resources/release.json'), '--payload-root', str(a.payload_root), '--state-dir', str(a.output / 'state'), 'exec', 'ros2', 'run', 'demo_nodes_py', 'talker']
if a.sandbox_profile:
    cmd = ['/usr/bin/sandbox-exec', '-f', str(a.sandbox_profile.resolve())] + cmd
(a.output / 'command.json').write_text(json.dumps(cmd, indent=2) + '\n')
proc = None
try:
    with (a.output / 'stdout.txt').open('w') as out, (a.output / 'stderr.txt').open('w') as err:
        proc = subprocess.Popen(cmd, stdout=out, stderr=err, start_new_session=True, env={'PATH': '/unselected/bin', 'PYTHONPATH': '/unselected/python', 'CONDA_PREFIX': '/unselected/conda', 'AMENT_PREFIX_PATH': '/unselected/ros'})
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            if proc.poll() is not None: raise AssertionError(f'upstream exit before sample: {proc.returncode}')
            if 'Publishing:' in (a.output / 'stdout.txt').read_text() + (a.output / 'stderr.txt').read_text(): break
            time.sleep(.1)
        else: raise AssertionError('no original upstream Publishing output within 30s')
        children = subprocess.run(['/usr/bin/pgrep', '-P', str(proc.pid)], capture_output=True, text=True)
        pids = [proc.pid] + [int(v) for v in children.stdout.split()]
        commands = {str(pid): subprocess.run(['/bin/ps', '-p', str(pid), '-o', 'command='], capture_output=True, text=True).stdout.strip() for pid in pids}
        (a.output / 'process-commands.json').write_text(json.dumps(commands, indent=2) + '\n')
        os.killpg(proc.pid, signal.SIGINT)
        status = proc.wait(timeout=10)
        assert status == 0, f'upstream ros2 did not stop cleanly: {status}'
        for pid in pids:
            assert subprocess.run(['/bin/ps', '-p', str(pid), '-o', 'pid='], capture_output=True).returncode != 0, f'owned process survived stop: {pid}'
        for command in commands.values():
            assert str(a.payload_root) in command, command
            assert 'native-feasibility' not in command, f'original development prefix used: {command}'
        loader = (a.output / 'stderr.txt').read_text()
        assert 'native-feasibility' not in loader, 'loader escaped selected payload'
        assert '/opt/homebrew/' not in loader and '/Library/Frameworks/Python.framework/' not in loader
        (a.output / 'result.json').write_text(json.dumps({'result': 'pass', 'exit_code': status, 'pids_absent_after_clean_stop': pids, 'scope': 'native upstream ros2 run demo_nodes_py talker; explicit SIGINT to this test-owned group'}, indent=2) + '\n')
except Exception as e:
    (a.output / 'failure.txt').write_text(repr(e) + '\n')
    raise
finally:
    if proc is not None and proc.poll() is None:
        os.killpg(proc.pid, signal.SIGKILL)
        proc.wait()
