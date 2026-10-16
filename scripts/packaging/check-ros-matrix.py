#!/usr/bin/env python3
"""Move the same assembly across final layouts; retain each public CLI outcome."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
p = argparse.ArgumentParser()
p.add_argument('--assembly', required=True, type=Path)
p.add_argument('--output', required=True, type=Path)
p.add_argument('--user-app', required=True, type=Path)
p.add_argument('--user-payload-root', required=True, type=Path)
p.add_argument('--deny-prefix', action='append', default=[])
p.add_argument('--denied-probe', type=Path)
a = p.parse_args()
a.assembly = a.assembly.resolve()
a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=False)
app = a.assembly / 'ROSM.app'
payloads = a.assembly / 'payloads'
manifest = json.loads((app / 'Contents/Resources/release.json').read_text())
records = []
launcher = []
profile = None
if a.deny_prefix:
    if not a.denied_probe or not a.denied_probe.is_file():
        raise RuntimeError('Provide an existing --denied-probe file to prove the sandbox restriction')
    profile = a.output / 'deny-development-prefixes.sb'
    profile.write_text('(version 1)\n(allow default)\n(deny file-read* ' + ' '.join('(subpath ' + json.dumps(str(Path(path).resolve())) + ')' for path in a.deny_prefix) + ')\n')
    launcher = ['/usr/bin/sandbox-exec', '-f', str(profile)]
    denial_command = launcher + ['/bin/cat', str(a.denied_probe.resolve())]
    denial = subprocess.run(denial_command, capture_output=True, text=True)
    (a.output / 'denial-control.json').write_text(json.dumps({'argv': denial_command, 'returncode': denial.returncode, 'stdout': denial.stdout, 'stderr': denial.stderr}, indent=2) + '\n')
    assert denial.returncode != 0 and 'Operation not permitted' in denial.stderr
try:
    cases = [('intended-user-layout', a.user_app.expanduser(), a.user_payload_root.expanduser()), ('spaces-and-non-ascii', a.output / 'Otro usuario José/Applications/ROSM aplicación.app', a.output / 'Otro usuario José/Library/Application Support/ROSM/payloads')]
    for name, next_app, next_payloads in cases:
        if next_app.exists() or next_payloads.exists(): raise RuntimeError('Refusing to replace an existing installation')
        next_app.parent.mkdir(parents=True, exist_ok=True)
        next_payloads.parent.mkdir(parents=True, exist_ok=True)
        shutil.move(app, next_app)
        shutil.move(payloads, next_payloads)
        app, payloads = next_app.resolve(), next_payloads.resolve()
        case = a.output / name
        case.mkdir()
        command = launcher + [str(app / 'Contents/MacOS/rosm'), '--manifest', str(app / 'Contents/Resources/release.json'), '--payload-root', str(payloads), '--state-dir', str(case / 'origin-state'), 'exec', 'python', '-I', '-B', str(app / 'Contents/Resources/diagnose-ros.py')]
        (case / 'command.json').write_text(json.dumps(command, indent=2) + '\n')
        result = subprocess.run(command, capture_output=True, text=True, timeout=120, env={'PATH': '/unselected/bin', 'PYTHONHOME': '/unselected/python', 'PYTHONPATH': '/unselected/python', 'DYLD_LIBRARY_PATH': '/unselected/lib'})
        (case / 'origins.json').write_text(result.stdout)
        (case / 'loader.txt').write_text(result.stderr)
        assert result.returncode == 0, result.stderr
        origins = json.loads(result.stdout)
        assert origins['outside_payload'] == [], origins['outside_payload']
        assert origins['rmw'] == 'rmw_fastrtps_cpp'
        assert str(payloads) in origins['resource']['path']
        assert not any('gz-sim' in item for item in origins['images'])
        check = [sys.executable, str(HERE / 'check-ros-program.py'), '--app', str(app), '--payload-root', str(payloads), '--output', str(case / 'upstream')]
        if profile: check += ['--sandbox-profile', str(profile)]
        subprocess.run(check, check=True)
        records.append({'case': name, 'app': str(app), 'payloads': str(payloads), 'result': 'pass', 'real_other_os_user': False, 'denied_prefixes': a.deny_prefix, 'app_index_sha256': manifest['app_index_sha256'], 'ros_index_sha256': manifest['ros_index_sha256']})
    # One unchanged content identity after both relocation/launch cases.
    case = a.output / 'negative-controls'
    case.mkdir()
    base = [str(app / 'Contents/MacOS/rosm'), '--manifest', str(app / 'Contents/Resources/release.json'), '--payload-root', str(payloads), '--state-dir', str(case / 'must-not-start'), 'exec', 'ros2', '--help']
    def negative(name, command, expected):
        result = subprocess.run(command, capture_output=True, text=True, timeout=120, env={'PATH': '/usr/bin:/bin'})
        (case / f'{name}.json').write_text(json.dumps({'command': command, 'returncode': result.returncode, 'stdout': result.stdout, 'stderr': result.stderr}, indent=2) + '\n')
        assert result.returncode != 0 and expected in result.stderr, result.stderr
        assert not (case / 'must-not-start').exists(), 'Rejected launch created run state'
    missing = base.copy()
    missing[4] = str(case / 'absent-payloads')
    negative('missing-payload', missing, 'selected ROS payload is unavailable')
    root = payloads / manifest['ros_version']
    dependency = root / 'lib/librcl.dylib'
    original = dependency.read_bytes()
    try:
        dependency.write_bytes(b'corrupted dependency negative control\n')
        negative('corrupt-dependency', base, 'artifact digest mismatch')
    finally: dependency.write_bytes(original)
    extra = root / 'unselected.py'
    try:
        extra.write_text('raise RuntimeError("must not execute")\n')
        negative('extra-file', base, 'artifact file set changed')
    finally: extra.unlink()
    missing_command = base.copy()
    missing_command[8] = 'not-in-payload'
    negative('missing-command', missing_command, 'command not-in-payload is missing')
    # After restoring injected faults, verify all hashes again by real import.
    final = base[:8] + ['python', '-I', '-B', str(app / 'Contents/Resources/diagnose-ros.py')]
    final[6] = str(case / 'restored-state')
    result = subprocess.run(final, capture_output=True, text=True, timeout=120, env={'PATH': '/usr/bin:/bin'})
    (case / 'restored-origins.json').write_text(result.stdout)
    (case / 'restored-loader.txt').write_text(result.stderr)
    assert result.returncode == 0 and json.loads(result.stdout)['outside_payload'] == []
    records.append({'case': 'negative-controls-and-restored-immutable-artifact', 'result': 'pass', 'controls': ['missing-payload', 'corrupt-dependency', 'extra-file', 'missing-command'], 'final_content_identity': manifest})
except Exception as error:
    (a.output / 'failure.txt').write_text(repr(error) + '\n')
    raise
finally:
    # Return only our task-owned artifacts to their original assembly directory.
    if app.exists() and app != a.assembly / 'ROSM.app': shutil.move(app, a.assembly / 'ROSM.app')
    if payloads.exists() and payloads != a.assembly / 'payloads': shutil.move(payloads, a.assembly / 'payloads')
    (a.output / 'results.json').write_text(json.dumps(records, indent=2) + '\n')
