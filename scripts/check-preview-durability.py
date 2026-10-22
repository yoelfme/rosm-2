#!/usr/bin/env python3
"""Native black-box check of the preview durability (#138); evidence is retained.

The real observer, started by the supervisor, samples three topics of
fixture publishers that published before the request: a transient local one
gives its kept message at once, a volatile one gives nothing, and a topic with
both falls back to volatile without a QoS incompatibility.
"""
import argparse
import json
import os
import queue
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser()
p.add_argument('--binary', type=Path, required=True)
p.add_argument('--prefix', type=Path, required=True)
p.add_argument('--output', type=Path, required=True)
p.add_argument('--lock', type=Path, default=ROOT/'runtime-inputs/ros/pixi.lock',
               help='the lock of the prefix; a workspace environment has its own')
p.add_argument('--domain', type=int, default=75)
a = p.parse_args()
a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=False)
(a.output/'execution.json').write_text(json.dumps({
    'argv': [sys.executable, *sys.argv],
    'candidate_revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
    'candidate_dirty': bool(subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT, text=True)),
    'started_at': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}, indent=2))
peers = []
results = {}


def record(name, value):
    results[name] = value
    (a.output/'results.json').write_text(json.dumps(results, indent=2))


def ros_env(name):
    return {'PATH': str(a.prefix/'bin')+':/usr/bin:/bin', 'ROS_DOMAIN_ID': str(a.domain),
            'RMW_IMPLEMENTATION': 'rmw_fastrtps_cpp', 'ROS_AUTOMATIC_DISCOVERY_RANGE': 'LOCALHOST',
            'AMENT_PREFIX_PATH': str(a.prefix), 'PYTHONUNBUFFERED': '1',
            'DYLD_LIBRARY_PATH': str(a.prefix/'lib'), 'ROS_LOG_DIR': str(a.output/(name+'-ros-logs')),
            'HOME': str(a.output), 'SKIP_DEFAULT_XML': '1'}


def peer(name, *args):
    command = [str(a.prefix/'bin/python'), '-I', '-B', str(ROOT/'scripts/fixtures/ros_durable_peer.py'), '--name', name, *args]
    stdout = (a.output/f'{name}.stdout').open('wb')
    stderr = (a.output/f'{name}.stderr').open('wb')
    proc = subprocess.Popen(command, env=ros_env(name), cwd=a.output, stdout=stdout, stderr=stderr)
    peers.append((proc, stdout, stderr))
    deadline = time.monotonic()+40
    while proc.poll() is None and time.monotonic() < deadline:
        if '"ready": true' in (a.output/f'{name}.stdout').read_text():
            return
        time.sleep(.05)
    raise AssertionError(f'peer {name} not ready: {(a.output/f"{name}.stderr").read_text()}')


class Observer:
    def __init__(self):
        self.directory = a.output/'observer'
        self.directory.mkdir()
        self.events = []
        self.queue = queue.Queue()
        self.request_id = 0
        self.stderr = (self.directory/'driver.stderr').open('wb')
        source = self.directory/'selection.json'
        source.write_text(json.dumps({
            'runtime_prefix': str(a.prefix.resolve()), 'runtime_lock': str(a.lock.resolve()),
            'overlays': [], 'domain': a.domain, 'discovery': {'range': 'LOCALHOST', 'static_peers': []},
            'cwd': str(a.output), 'context_generation': 1, 'run': None}, indent=2))
        command = [str(a.binary.resolve()), 'ros-context', str(source), str(self.directory/'evidence')]
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.stderr,
                                        env={**os.environ, 'ROSM_REPOSITORY': str(ROOT)})

        def consume():
            with (self.directory/'events.jsonl').open('wb') as log:
                for line in self.process.stdout:
                    log.write(line)
                    log.flush()
                    event = json.loads(line)['event']
                    self.events.append(event)
                    self.queue.put(event)
        threading.Thread(target=consume, daemon=True).start()
        self.identity = self.event('ready', timeout=60)['hello']['identity']

    def event(self, kind, predicate=lambda e: True, timeout=20):
        end = time.monotonic()+timeout
        while time.monotonic() < end:
            try:
                event = self.queue.get(timeout=min(.1, end-time.monotonic()))
            except queue.Empty:
                if self.process.poll() is not None:
                    break
                continue
            if event['type'] == kind and predicate(event):
                return event
        raise AssertionError(f'missing {kind}: {self.events}; stderr: {(self.directory/"driver.stderr").read_text()}')

    def call(self, operation, arguments, timeout_ms=20000):
        self.request_id += 1
        rid = str(self.request_id)
        self.process.stdin.write((json.dumps({'type': 'request', 'request_id': rid, 'identity': self.identity,
                                              'operation': operation, 'arguments': arguments,
                                              'timeout_ms': timeout_ms})+'\n').encode())
        self.process.stdin.flush()
        return self.event('completed', lambda e: e['request_id'] == rid, timeout=timeout_ms/1000+10)

    def publishers(self, topic, count):
        deadline = time.monotonic()+20
        while True:
            graph = self.call('graph', {})['detail']
            found = [t['publishers'] for t in graph['topics'] if t['name'] == topic]
            if found and len(found[0]) == count:
                return found[0]
            assert time.monotonic() < deadline, (topic, graph)
            time.sleep(.2)

    def sample(self, topic):
        started = time.monotonic()
        reply = self.call('sample', {'topic': topic, 'type': 'std_msgs/msg/String'}, timeout_ms=3000)
        return reply, time.monotonic()-started

    def stop(self):
        if self.process.poll() is None:
            self.process.stdin.write(b'{"type":"stop"}\n')
            self.process.stdin.flush()
        self.process.wait(timeout=12)


def main():
    peer('kept_peer', '--topic', '/preview_kept', '--durability', 'transient_local', '--text', 'kept')
    peer('gone_peer', '--topic', '/preview_volatile', '--durability', 'volatile', '--text', 'gone')
    peer('mixed_kept_peer', '--topic', '/preview_mixed', '--durability', 'transient_local', '--text', 'kept')
    peer('mixed_live_peer', '--topic', '/preview_mixed', '--durability', 'volatile', '--text', 'live', '--period', '.2')
    observer = Observer()
    observer.publishers('/preview_kept', 1)
    observer.publishers('/preview_volatile', 1)
    observer.publishers('/preview_mixed', 2)

    # Every publisher keeps its last message: the preview shows it at once.
    kept, seconds = observer.sample('/preview_kept')
    record('kept', {'reply': kept, 'seconds': seconds})
    assert kept['outcome'] == 'success', kept
    assert kept['detail']['value'] == {'data': 'kept'}, kept
    assert kept['detail']['preview_qos']['durability'] == 'transient_local', kept
    assert seconds < 2, seconds

    # A volatile publisher that published before the request gives nothing.
    gone, seconds = observer.sample('/preview_volatile')
    record('volatile', {'reply': gone, 'seconds': seconds})
    assert gone['outcome'] == 'failure', gone
    assert 'missing_producer_or_sample' in str(gone['detail']), gone

    # Mixed publishers: volatile, so both match and the live one is read.
    mixed, seconds = observer.sample('/preview_mixed')
    record('mixed', {'reply': mixed, 'seconds': seconds})
    assert mixed['outcome'] == 'success', mixed
    assert mixed['detail']['value'] == {'data': 'live'}, mixed
    assert mixed['detail']['preview_qos']['durability'] == 'volatile', mixed
    observer.stop()
    assert observer.process.returncode == 0, observer.process.returncode
    logs = '\n'.join(path.read_text(errors='replace') for path in a.output.rglob('*')
                     if path.is_file() and path.suffix in {'', '.log', '.stderr'})
    assert 'incompatible' not in logs.lower(), 'a QoS incompatibility was reported'
    record('passed', True)


try:
    main()
finally:
    for proc, stdout, stderr in peers:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
        stdout.close()
        stderr.close()
