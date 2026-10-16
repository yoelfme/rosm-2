#!/usr/bin/env python3
"""Real native checks at the supervisor CLI seam; every attempt is retained."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import signal
import subprocess
import sys
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--prefix', type=Path, required=True)
parser.add_argument('--native', type=Path, required=True)
parser.add_argument('--binary', type=Path, default=ROOT/'target/debug/rosm-supervisor')
parser.add_argument('--output', type=Path, required=True)
parser.add_argument('--case', default='control', choices=['control', 'stall', 'rejection', 'transport_timeout', 'completion_timeout', 'worker_kill', 'stale', 'external', 'lock_mismatch', 'unexpected_resume'])
args = parser.parse_args()
args.output = args.output.resolve()
args.output.mkdir(parents=True, exist_ok=False)


def inventory():
    rows = []
    for line in subprocess.check_output(['/bin/ps', '-axo', 'pid=,ppid=,pgid=,stat='], text=True).splitlines():
        pid, ppid, group, state = line.split()
        rows.append({'pid': int(pid), 'ppid': int(ppid), 'group': int(group), 'state': state})
    return rows


def wait_until(fn, timeout=10):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        value = fn()
        if value:
            return value
        time.sleep(.02)
    raise AssertionError('deadline exceeded')


class Run:
    def __init__(self, name):
        global run
        run = self
        self.process = None
        self.fault_peer = None
        self.path = args.output/name
        self.path.mkdir()
        command = [sys.executable, str(ROOT/'scripts/harmonic-launch.py'),
                   '--prefix', str(args.prefix), '--native', str(args.native),
                   '--output', str(self.path/'launch.json'), '--run-id', name]
        (self.path/'prepare-command.json').write_text(json.dumps(command))
        subprocess.run(command, check=True)
        self.spec = json.loads((self.path/'launch.json').read_text())
        self.fault_peer = None
        if args.case in ('rejection', 'transport_timeout'):
            wrapper = self.path/'native-wrapper.py'
            endpoint = '/rosm_test/reject' if args.case == 'rejection' else '/rosm_test/unavailable'
            wrapper.write_text('#!'+str(args.prefix/'bin/python3.12')+'\nimport os, sys\nos.execv('+repr(str(args.native.resolve()))+', ['+repr(str(args.native.resolve()))+', sys.argv[1], '+repr(endpoint)+'])\n')
            wrapper.chmod(0o700)
            self.spec['args'][2] = str(wrapper)
            (self.path/'launch.json').write_text(json.dumps(self.spec, indent=2))
            self.fault_log = (self.path/'fault-peer.stderr').open('w')
            self.fault_peer = subprocess.Popen([str(args.native.resolve().parent/'harmonic-fault-peer')],
                env=self.spec['environment'], stdout=subprocess.PIPE, stderr=self.fault_log, text=True,
                start_new_session=True)
            assert self.fault_peer.stdout.readline().strip() == 'READY'
        if args.case == 'stale':
            self.spec['args'] = [str(ROOT/'scripts/harmonic/stale-worker.py'), str(self.path/'original-worker.jsonl'), self.spec['executable']]+self.spec['args']
            (self.path/'launch.json').write_text(json.dumps(self.spec, indent=2))
        if args.case == 'lock_mismatch':
            self.spec['runtime_lock_sha256'] = '0'*64
            (self.path/'launch.json').write_text(json.dumps(self.spec, indent=2))
        self.stderr = (self.path/'driver.stderr').open('w')
        self.command = [str(args.binary.resolve()), 'run', str(self.path/'launch.json'), str(self.path/'evidence')]
        (self.path/'command.json').write_text(json.dumps(self.command))
        self.process = subprocess.Popen(self.command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=self.stderr, text=True)
        self.events = []
        self.queue = queue.Queue()
        self.sequence = 0
        def consume():
            with (self.path/'events.jsonl').open('w') as out:
                for line in self.process.stdout:
                    out.write(line)
                    out.flush()
                    envelope = json.loads(line)
                    self.events.append(envelope)
                    self.queue.put(envelope['event'])
        threading.Thread(target=consume, daemon=True).start()
        self.started = self.event('started')
        self.hello = self.event('ready')['hello'] if args.case != 'lock_mismatch' else None

    def event(self, kind, timeout=8):
        end = time.monotonic()+timeout
        while time.monotonic() < end:
            try:
                event = self.queue.get(timeout=max(.001, end-time.monotonic()))
            except queue.Empty:
                break
            if event['type'] == kind:
                return event
        raise AssertionError(f'missing {kind}: {self.events}')

    def send(self, command):
        self.process.stdin.write(json.dumps(command)+'\n')
        self.process.stdin.flush()

    def request(self, operation, arguments=None, timeout=10000):
        self.sequence += 1
        self.send({'type': 'request', 'request_id': str(self.sequence),
                   'identity': self.spec['identity'], 'operation': operation,
                   'arguments': arguments or {}, 'timeout_ms': timeout})
        return str(self.sequence)

    def complete(self, operation, arguments=None):
        rid = self.request(operation, arguments)
        ack = self.event('acknowledged')
        assert ack['request_id'] == rid
        done = self.event('completed')
        assert done['request_id'] == rid and done['outcome'] == 'success', done
        return done['detail']

    def absent(self):
        self.process.wait(timeout=12)
        group = self.started['process_group']
        wait_until(lambda: not [p for p in inventory() if p['group'] == group and not p['state'].startswith('Z')], 3)
        (self.path/'final-inventory.json').write_text(json.dumps(inventory(), indent=2))

    def finish(self):
        if self.process.poll() is None:
            self.send({'type': 'stop'})
        self.absent()
        assert self.process.returncode == 0, self.events


class Peer:
    def __init__(self, run):
        self.samples = []
        env = {**run.spec['environment'], 'GZ_PARTITION': run.spec['environment']['GZ_PARTITION']+'-external'}
        self.path = run.path/'external'
        self.path.mkdir()
        self.log = (self.path/'server.stderr').open('w')
        server_command = [str(args.prefix/'bin/gz'), 'sim', '-s', '-r', str(ROOT/'workers/harmonic/minimal.sdf')]
        observer_command = [str(args.native.resolve()), 'rosm_control']
        self.observer = subprocess.Popen(observer_command, env=env, stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=self.log, text=True, start_new_session=True)
        def consume():
            with (self.path/'native.jsonl').open('w') as log:
                for line in self.observer.stdout:
                    log.write(line)
                    log.flush()
                    sample = json.loads(line)
                    if sample['kind'] == 'clock':
                        stamp = sample['message'].get('sim', {})
                        self.samples.append(int(stamp.get('sec', 0))*1_000_000_000+int(stamp.get('nsec', 0)))
        threading.Thread(target=consume, daemon=True).start()
        self.server = subprocess.Popen(server_command, env=env, stdin=subprocess.DEVNULL,
                                       stdout=self.log, stderr=self.log, start_new_session=True)
        (self.path/'launch.json').write_text(json.dumps({'environment': env, 'server_command': server_command,
              'observer_command': observer_command, 'server_pid': self.server.pid, 'observer_pid': self.observer.pid}, indent=2))
        wait_until(lambda: len(self.samples) > 1 and self.samples[-1] > self.samples[0])

    def close(self):
        for process in (self.server, self.observer):
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGINT)
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                process.wait(timeout=3)
        self.log.close()


run = None
peer = None
result = {'case': args.case, 'result': 'fail', 'command': sys.argv}
try:
    run = Run(args.case)
    if args.case == 'lock_mismatch':
        run.event('invalidated', timeout=6)
        assert not any(e['event']['type'] == 'ready' for e in run.events)
        run.absent()
        result['result'] = 'pass'
        raise SystemExit(0)
    assert run.hello['role'] == 'harmonic'
    first = run.complete('observe')
    assert first['state'] == 'running', first
    (run.path/'before-injection-inventory.json').write_text(json.dumps(inventory(), indent=2))
    if args.case in ('rejection', 'transport_timeout'):
        run.request('pause')
        run.event('acknowledged')
        done = run.event('completed')
        assert done['outcome'] == ('failure' if args.case == 'rejection' else 'timed_out'), done
        assert done['detail']['state'] == 'unknown', done
        assert done['detail']['native_response']['executed'] == (args.case == 'rejection')
        assert done['detail']['native_response']['result'] is False
        run.event('invalidated', timeout=6)
        run.absent()
        assert run.process.returncode != 0
        result['result'] = 'pass'
        raise SystemExit(0)
    if args.case in ('completion_timeout', 'stale', 'worker_kill'):
        rid = run.request('pause', timeout=150 if args.case == 'completion_timeout' else 1000)
        run.event('acknowledged')
        if args.case == 'worker_kill':
            os.kill(run.started['worker_pid'], signal.SIGKILL)
        if args.case == 'stale':
            run.event('stale')
        done = run.event('completed')
        assert done['request_id'] == rid and done['outcome'] == ('failure' if args.case == 'worker_kill' else 'timed_out'), done
        # Invalidation may precede the pending-request failure on worker death.
        if not any(e['event']['type'] == 'invalidated' for e in run.events):
            run.event('invalidated')
        run.absent()
        assert run.process.returncode != 0
        result['result'] = 'pass'
        raise SystemExit(0)
    if args.case == 'stall':
        worker_log = run.path/'evidence/worker.stderr'
        records = [json.loads(line) for line in worker_log.read_text().splitlines() if line.startswith('{')]
        server_pid = next(r['processes']['server'] for r in records if 'processes' in r)
        os.kill(server_pid, signal.SIGSTOP)
        try:
            run.event('invalidated', timeout=6)
        finally:
            try:
                os.kill(server_pid, signal.SIGCONT)
            except ProcessLookupError:
                pass
        run.absent()
        assert run.process.returncode != 0
        result['result'] = 'pass'
        raise SystemExit(0)
    if args.case == 'external':
        peer = Peer(run)
        (run.path/'with-external-inventory.json').write_text(json.dumps(inventory(), indent=2))
    paused = run.complete('pause')
    assert paused['state'] == 'paused' and paused['native_response']['data'] is True
    if args.case == 'unexpected_resume':
        command = [str(args.native.resolve()), 'rosm_control']
        with (run.path/'external-control.jsonl').open('w') as log:
            external = subprocess.Popen(command, env=run.spec['environment'], stdin=subprocess.PIPE, stdout=log, stderr=log, text=True, start_new_session=True)
            try:
                external.stdin.write('999 0 1000\n')
                external.stdin.flush()
                run.event('invalidated', timeout=5)
            finally:
                external.stdin.close()
                external.wait(timeout=3)
        run.absent()
        assert run.process.returncode != 0
        result['result'] = 'pass'
        raise SystemExit(0)
    time.sleep(3.5)  # More than the supervisor wall-health timeout.
    observed = run.complete('observe')
    assert observed['state'] == 'paused' and observed['simulation_ns'] == paused['simulation_ns']
    resumed = run.complete('resume')
    assert resumed['state'] == 'running' and resumed['simulation_ns'] > paused['simulation_ns']
    run.finish()
    if peer:
        before = peer.samples[-1]
        wait_until(lambda: peer.samples[-1] > before + 100_000_000)
        assert peer.server.poll() is None and peer.observer.poll() is None
        (peer.path/'survival.json').write_text(json.dumps({'before_ns': before, 'after_ns': peer.samples[-1], 'server_alive': True, 'observer_alive': True}, indent=2))
    result['result'] = 'pass'
except Exception as error:
    result['reason'] = repr(error)
finally:
    if peer:
        peer.close()
    if run and run.process and run.process.poll() is None:
        run.process.stdin.close()
        try:
            run.process.wait(timeout=12)
        except subprocess.TimeoutExpired:
            os.killpg(run.started['process_group'], signal.SIGKILL)
            run.process.kill()
            run.process.wait()
    if run and run.fault_peer:
        run.fault_peer.terminate()
        run.fault_peer.wait(timeout=3)
        run.fault_log.close()
    (args.output/'result.json').write_text(json.dumps(result, indent=2)+'\n')
    print(json.dumps(result), flush=True)
sys.exit(result['result'] != 'pass')
