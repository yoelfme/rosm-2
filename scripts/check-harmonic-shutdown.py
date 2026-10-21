#!/usr/bin/env python3
"""Exercise the actual Harmonic worker/supervisor with a resistant native child."""
import argparse
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--prefix', type=Path, required=True)
p.add_argument('--binary', type=Path, required=True)
p.add_argument('--output', type=Path, required=True)
p.add_argument('--case', choices=['stop', 'owner_kill', 'supervisor_kill', 'guardian_kill'], required=True)
a = p.parse_args()
a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=False)


def save(name, value):
    (a.output/name).write_text(json.dumps(value, indent=2)+'\n')


def wait(fn, seconds=15):
    deadline = time.monotonic()+seconds
    while time.monotonic() < deadline:
        found = fn()
        if found:
            return found
        time.sleep(.02)
    raise AssertionError('bounded shutdown observation expired')


def records(path):
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text().splitlines() if line.endswith('}')]


result = {'case': a.case, 'passed': False, 'command': sys.argv,
          'scope': 'actual worker and supervisor; injected resistant native adapter; real gz server'}
events = []
process = None
external = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'], start_new_session=True)
save('external.json', {'pid': external.pid, 'ownership': 'external to supervised run'})
try:
    wrapper = a.output/'native'
    wrapper.write_text('#!'+str(a.prefix.resolve()/'bin/python3.12')+'\n'+
                       (ROOT/'scripts/fixtures/harmonic-resistant.py').read_text())
    wrapper.chmod(0o700)
    subprocess.run([sys.executable, str(ROOT/'scripts/harmonic-launch.py'), '--prefix', str(a.prefix),
                    '--native', str(wrapper), '--output', str(a.output/'launch.json'),
                    '--run-id', 'review-'+a.case], check=True)
    spec = json.loads((a.output/'launch.json').read_text())
    spec['environment']['ROSM_SHUTDOWN_RECEIPTS'] = str(a.output/'receipts.jsonl')
    save('launch.json', spec)
    command = [str(a.binary.resolve()), 'run', str(a.output/'launch.json'), str(a.output/'evidence')]
    if a.case == 'owner_kill':
        command = [sys.executable, str(ROOT/'scripts/fixtures/owner.py')]+command
    save('command.json', command)
    with (a.output/'driver.stderr').open('w') as err:
        process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=err, text=True)
    def consume():
        with (a.output/'events.jsonl').open('w') as log:
            for line in process.stdout:
                log.write(line)
                log.flush()
                events.append(json.loads(line))
    reader = threading.Thread(target=consume, daemon=True)
    reader.start()
    started = wait(lambda: next((v['event'] for v in events if v.get('event', {}).get('type') == 'started'), None))
    wait(lambda: any(v.get('event', {}).get('type') == 'ready' for v in events))
    child = wait(lambda: records(a.output/'receipts.jsonl'))[0]['pid']
    save('trigger.json', {'monotonic_ns': time.monotonic_ns(), 'supervisor_or_owner_pid': process.pid,
                         'guardian_pid': started['guardian_pid'], 'child_pid': child})
    if a.case in ('owner_kill', 'supervisor_kill'):
        process.kill()
    else:
        process.stdin.write('{"type":"stop"}\n')
        process.stdin.flush()
    if a.case == 'guardian_kill':
        wait(lambda: any(v.get('signal') == signal.SIGINT for v in records(a.output/'receipts.jsonl')))
        os.kill(started['guardian_pid'], signal.SIGKILL)
    wait(lambda: (a.output/'evidence/cleanup.json').exists() and
         json.loads((a.output/'evidence/cleanup.json').read_text())['complete'])
    process.wait(timeout=3)
    reader.join(timeout=3)
    receipts = records(a.output/'receipts.jsonl')
    journals = [row for name in ['guardian', 'reaper', 'supervisor']
                for row in records(a.output/f'evidence/{name}.jsonl')]
    save('combined-journal.json', journals)
    cleanup = json.loads((a.output/'evidence/cleanup.json').read_text())
    assert cleanup['term_claimed'] and cleanup['kill_claimed'], 'forced child stop bypassed shared escalation'
    assert [v['signal'] for v in receipts if v['kind'] == 'signal'] == [signal.SIGINT, signal.SIGTERM], receipts
    received = {v['signal']: v['monotonic_ns'] for v in receipts if v['kind'] == 'signal'}
    # The accepted deadline starts after the single graceful attempt, which
    # the guardian sends to the launcher and the child alike (#129).
    graceful = next(v for v in journals if v['kind'] == 'signal_result' and
                    v['value']['signal'] == signal.SIGINT)
    signals = [v for v in journals if v['kind'] == 'signal_result' and v['value']['expected']['pid'] == child]
    assert [v['value']['signal'] for v in signals] == [signal.SIGINT, signal.SIGTERM, signal.SIGKILL], signals
    assert all(v['value']['dispatched'] and v['value']['actual'] == v['value']['expected'] for v in signals), signals
    signals = signals[1:]
    assert signals[0]['monotonic_ns']-graceful['monotonic_ns'] >= 5_000_000_000, signals
    assert signals[1]['monotonic_ns']-signals[0]['monotonic_ns'] >= 5_000_000_000, signals
    assert cleanup['kill_at_ns']-cleanup['term_dispatched_ns'] == 5_000_000_000
    assert sum(v['kind'] == 'graceful_signal_intent' for v in journals) == 1
    if a.case == 'stop':
        stopped = next(v['event'] for v in events if v.get('event', {}).get('type') == 'stopped')
        assert not stopped['successful'] and 'escalation' in stopped['reason'], stopped
    assert external.poll() is None, 'external process was stopped'
    result.update(passed=True, graceful_to_term_ns=received[signal.SIGTERM]-received[signal.SIGINT],
                  launcher_attempt_to_term_ns=signals[0]['monotonic_ns']-graceful['monotonic_ns'],
                  term_to_kill_ns=signals[1]['monotonic_ns']-signals[0]['monotonic_ns'],
                  external_survived=True, cleanup=cleanup)
except Exception as error:
    result['reason'] = repr(error)
finally:
    if process and process.poll() is None:
        process.stdin.close()
        process.wait(timeout=15)
    external.terminate()
    external.wait(timeout=3)
    save('result.json', result)
    print(json.dumps(result), flush=True)
sys.exit(not result['passed'])
