#!/usr/bin/env python3
"""Delay the real native adapter at the supervisor boundary; never fabricate Ready."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser(description=__doc__)
for name in ['prefix', 'native', 'binary', 'output']:
    p.add_argument('--'+name, type=Path, required=True)
p.add_argument('--case', choices=['delayed', 'stop', 'timeout'], required=True)
a = p.parse_args()
a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=False)


def save(name, value):
    (a.output/name).write_text(json.dumps(value, indent=2)+'\n')


def wait(predicate, seconds=18):
    deadline = time.monotonic()+seconds
    while time.monotonic() < deadline:
        value = predicate()
        if value:
            return value
        time.sleep(.02)
    raise AssertionError('bounded startup observation expired')


save('invocation.json', {
    'argv': sys.argv, 'revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
    'worktree_status': subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT, text=True),
    'sha256': {str(path): hashlib.sha256(path.read_bytes()).hexdigest() for path in
               [a.native, a.binary, Path(__file__), ROOT/'workers/harmonic/worker.py', ROOT/'crates/rosm-runtime/src/protocol.rs']}})
wrapper = a.output/'delayed-native'
marker = a.output/'native-entered.json'
delay = 3.5 if a.case == 'delayed' else 20
wrapper.write_text('#!'+str(a.prefix.resolve()/'bin/python3.12')+'\n'+
                   'import json, os, sys, time\nfrom pathlib import Path\n'+
                   f'Path({str(marker)!r}).write_text(json.dumps({{"pid":os.getpid(),"monotonic_ns":time.monotonic_ns()}}))\n'+
                   f'time.sleep({delay})\n'+
                   f'os.execv({str(a.native.resolve())!r}, [{str(a.native.resolve())!r}, *sys.argv[1:]])\n')
wrapper.chmod(0o700)
subprocess.run([sys.executable, str(ROOT/'scripts/harmonic-launch.py'), '--prefix', str(a.prefix),
                '--native', str(wrapper), '--output', str(a.output/'launch.json'), '--run-id', 'startup-'+a.case], check=True)
spec = json.loads((a.output/'launch.json').read_text())
events = []
started = time.monotonic()
with (a.output/'driver.stderr').open('w') as err:
    process = subprocess.Popen([str(a.binary.resolve()), 'run', str(a.output/'launch.json'), str(a.output/'evidence')],
                               stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=err, text=True)


def consume():
    with (a.output/'events.jsonl').open('w') as log:
        for line in process.stdout:
            log.write(line)
            log.flush()
            events.append(json.loads(line)['event'])


reader = threading.Thread(target=consume, daemon=True)
reader.start()
result = {'case': a.case, 'passed': False, 'injected_delay_seconds': delay}
try:
    wait(marker.exists)
    if a.case == 'delayed':
        ready = wait(lambda: next((event for event in events if event['type'] == 'ready'), None))
        result['ready_seconds'] = time.monotonic()-started
        assert result['ready_seconds'] >= delay
        assert ready['hello']['dependencies']['transport_headers'] and ready['hello']['dependencies']['msgs_headers']
        process.stdin.write(json.dumps({'type': 'request', 'identity': spec['identity'], 'request_id': '1',
                                       'operation': 'observe', 'arguments': {}, 'timeout_ms': 10000})+'\n')
        process.stdin.flush()
        observed = wait(lambda: next((event for event in events if event['type'] == 'completed'), None))
        assert observed['outcome'] == 'success', observed
        result['observed'] = observed
    if a.case != 'timeout':
        stop_at = time.monotonic()
        process.stdin.write('{"type":"stop"}\n')
        process.stdin.flush()
    process.wait(timeout=18)
    reader.join(timeout=2)
    cleanup_path = a.output/'evidence/cleanup.json'
    cleanup = wait(lambda: json.loads(cleanup_path.read_text()) if cleanup_path.exists() and json.loads(cleanup_path.read_text())['complete'] else None)
    if a.case == 'stop':
        result['stop_seconds'] = time.monotonic()-stop_at
        assert result['stop_seconds'] < 4, result
    if a.case != 'delayed':
        assert not any(event['type'] == 'ready' for event in events), events
        stderr = (a.output/'evidence/worker.stderr').read_text()
        assert 'server_command' not in stderr, stderr
        if a.case == 'timeout':
            assert 'native initialization deadline exceeded' in stderr, stderr
            assert 10 <= time.monotonic()-started < 17
    assert not cleanup['term_claimed'] and not cleanup['kill_claimed'], cleanup
    result.update(passed=True, cleanup=cleanup, elapsed_seconds=time.monotonic()-started)
except Exception as error:
    result['reason'] = repr(error)
finally:
    if process.poll() is None:
        process.stdin.close()
        process.wait(timeout=15)
    save('result.json', result)
    print(json.dumps(result), flush=True)
sys.exit(not result['passed'])
