#!/usr/bin/env python3
"""A failing harness must preserve an external argv-only marker control."""
import argparse, json, os, subprocess, sys, time
from pathlib import Path
p = argparse.ArgumentParser()
p.add_argument('--root', type=Path, required=True)
p.add_argument('--harness', type=Path, required=True)
p.add_argument('--binary', type=Path)
p.add_argument('--output', type=Path, required=True)
a = p.parse_args()
a.output.mkdir(parents=True, exist_ok=False)
log = (a.output / 'harness.log').open('wb')
run = subprocess.Popen([sys.executable, str(a.harness), '--root', str(a.root), '--binary', str(a.binary or a.root / 'target/debug/rosm-supervisor'), '--case', 'idle', '--idle-seconds', '-1', '--output', str(a.output / 'attempt')], stdout=log, stderr=subprocess.STDOUT)
registry = a.output / 'attempt/idle/run/ownership.json'
control = None
try:
    deadline = time.monotonic() + 10
    while not registry.exists():
        assert time.monotonic() < deadline, 'no ownership registry'
        time.sleep(0.01)
    marker = json.loads(registry.read_text())['marker']
    # Deliberately match argv text while omitting the exact ownership environment entry.
    control = subprocess.Popen([sys.executable, '-c', 'import time;time.sleep(60)', f'ROSM_OWNERSHIP_TOKEN={marker}'], env={k: v for k, v in os.environ.items() if k != 'ROSM_OWNERSHIP_TOKEN'})
    run.wait(timeout=20)
    survived = control.poll() is None
    attempt = json.loads((a.output / 'attempt/results.json').read_text())[0]
    owned_complete = attempt.get('failure_cleanup', {}).get('cleanup_completion_observed') is True
    result = {'owned_cleanup_completion_observed': owned_complete, 'harness_exit': run.returncode, 'control_survived': survived, 'control_exit': control.returncode, 'control_pid': control.pid, 'marker_in_argv_only': True}
    (a.output / 'result.json').write_text(json.dumps(result, indent=2))
    print(json.dumps(result), flush=True)
    assert run.returncode != 0, 'negative idle duration must trigger failed-test cleanup'
    assert survived, 'failed-test cleanup killed external argv-only marker control'
    assert owned_complete, 'existing native authorities did not establish owned cleanup'
finally:
    # Only this driver's unreaped direct Popen children are stopped here.
    # There is no PID inventory, marker-based selection or descendant signalling.
    if run.poll() is None:
        run.kill()
        run.wait()
    if control is not None:
        if control.poll() is None:
            control.terminate()
        control.wait()
    log.close()
