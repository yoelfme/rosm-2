#!/usr/bin/env python3
"""Native black-box check of the drawn topics' rates (#170) and #104; evidence is retained.

The real observer, started by the supervisor, is asked to measure /scan, a
LaserScan with infinite ranges, a 640x480 Image at 20 Hz from a reliable
publisher (#299), and 12 other drawn topics, while /scan is also selected and
sampled. It keeps at most 12 rate subscriptions, reports a rate for /scan and
for the Image, keeps running and exits cleanly.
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
p.add_argument('--domain', type=int, default=76)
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


def peer(name, *args, script='ros_scan_peer.py'):
    command = [str(a.prefix/'bin/python'), '-I', '-B', str(ROOT/'scripts/fixtures'/script), '--name', name, *args]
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


    def stop(self):
        if self.process.poll() is None:
            self.process.stdin.write(b'{"type":"stop"}\n')
            self.process.stdin.flush()
        self.process.wait(timeout=12)


def main():
    peer('scan_peer', '--extra', '13')
    peer('image_peer', script='ros_image_peer.py')
    observer = Observer()
    observer.publishers('/scan', 1)
    observer.publishers('/camera/image_raw', 1)
    for i in range(13):
        observer.publishers(f'/rate_{i:02}', 1)
    # The selected topic first, as the window names it, then the rest.
    drawn = [{'topic': '/scan', 'type': 'sensor_msgs/msg/LaserScan'},
             {'topic': '/camera/image_raw', 'type': 'sensor_msgs/msg/Image'}] + [
        {'topic': f'/rate_{i:02}', 'type': 'std_msgs/msg/String'} for i in range(13)]
    first = observer.call('graph', {'rates': drawn})
    record('first_graph', first)
    assert first['outcome'] == 'success', first
    assert len(first['detail']['rates']) == 12, first['detail']['rates']
    assert '/scan' in first['detail']['rates'] and '/rate_11' not in first['detail']['rates']
    # /scan is drawn and selected: its decoded preview runs beside its rate.
    samples = []
    end = time.monotonic()+3
    while time.monotonic() < end:
        reply = observer.call('sample', {'topic': '/scan', 'type': 'sensor_msgs/msg/LaserScan'}, timeout_ms=3000)
        samples.append(reply)
        assert reply['outcome'] == 'success', reply
    record('samples', samples)
    assert samples[-1]['detail']['value']['ranges'][0] == '.inf', samples[-1]
    second = observer.call('graph', {'rates': drawn})
    record('second_graph', second)
    rates = second['detail']['rates']
    assert len(rates) == 12, rates
    assert isinstance(rates['/scan']['hz'], float) and rates['/scan']['hz'] > 0, rates
    assert isinstance(rates['/rate_00']['hz'], float), rates
    # A best-effort reader got no 640x480 frame at all (#299).
    assert isinstance(rates['/camera/image_raw']['hz'], float) and rates['/camera/image_raw']['hz'] > 10, rates
    # The observer kept running: it still answers and stops cleanly.
    assert observer.process.poll() is None, 'the observer stopped'
    observer.stop()
    assert observer.process.returncode == 0, observer.process.returncode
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
