#!/usr/bin/env python3
"""Native black-box check of the worker's lifecycle operations (#81); evidence is retained.

The fixture is `lifecycle_py lifecycle_talker` from the first-release scope,
started through `scripts/fixtures/lifecycle_talker.py` and not through the
bundled launcher, because the launcher selects the C++ talker. The release
gate C12 reference: a running process can be inactive, and a failed process is
never shown as a successful lifecycle shutdown.
"""
import argparse
import hashlib
import json
import os
import queue
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TALKER = ROOT/'scripts/fixtures/lifecycle_talker.py'
p = argparse.ArgumentParser()
p.add_argument('--binary', type=Path, required=True)
p.add_argument('--prefix', type=Path, required=True)
p.add_argument('--output', type=Path, required=True)
p.add_argument('--domain', type=int, default=76)
a = p.parse_args()
a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=False)
(a.output/'execution.json').write_text(json.dumps({
    'argv': [sys.executable, *sys.argv], 'cwd': str(Path.cwd()),
    'candidate_revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
    'candidate_dirty': bool(subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT, text=True)),
    'source_sha256': {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest() for path in
                      [ROOT/'workers/ros_observer.py', Path(__file__), TALKER]},
    'started_at': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}, indent=2))
peers = []
results = {}


def selection():
    return {'runtime_prefix': str(a.prefix.resolve()), 'runtime_lock': str(ROOT/'runtime-inputs/ros/pixi.lock'),
            'overlays': [], 'domain': a.domain, 'discovery': {'range': 'LOCALHOST', 'static_peers': []},
            'cwd': str(a.output), 'context_generation': 1, 'run': None}


class Observer:
    def __init__(self, name):
        self.directory = a.output/name
        self.directory.mkdir()
        self.events = []
        self.queue = queue.Queue()
        self.request_id = 0
        self.stderr = (self.directory/'driver.stderr').open('wb')
        source = self.directory/'selection.json'
        source.write_text(json.dumps(selection(), indent=2))
        command = [str(a.binary.resolve()), 'ros-context', str(source), str(self.directory/'evidence')]
        (self.directory/'command.json').write_text(json.dumps(command))
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.stderr,
                                        env={**os.environ, 'ROS_DOMAIN_ID': '81'})

        def consume():
            with (self.directory/'events.jsonl').open('wb') as log:
                for line in self.process.stdout:
                    log.write(line)
                    log.flush()
                    event = json.loads(line)['event']
                    self.events.append(event)
                    self.queue.put(event)
        threading.Thread(target=consume, daemon=True).start()

    def event(self, kind, predicate=lambda e: True, timeout=30):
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

    def ready(self):
        self.hello = self.event('ready')['hello']
        self.identity = self.hello['identity']
        return self.hello

    def send(self, value):
        self.process.stdin.write((json.dumps(value)+'\n').encode())
        self.process.stdin.flush()

    def call(self, operation, arguments, timeout_ms=20000):
        self.request_id += 1
        rid = str(self.request_id)
        self.send({'type': 'request', 'request_id': rid, 'identity': self.identity, 'operation': operation,
                   'arguments': arguments, 'timeout_ms': timeout_ms})
        return self.event('completed', lambda e: e['request_id'] == rid, timeout=timeout_ms/1000+10)

    def stop(self):
        if self.process.poll() is None:
            self.send({'type': 'stop'})
        self.process.wait(timeout=12)


def ros_env(name):
    return {'PATH': str(a.prefix/'bin')+':/usr/bin:/bin', 'ROS_DOMAIN_ID': str(a.domain),
            'RMW_IMPLEMENTATION': 'rmw_fastrtps_cpp', 'ROS_AUTOMATIC_DISCOVERY_RANGE': 'LOCALHOST',
            'AMENT_PREFIX_PATH': str(a.prefix), 'PYTHONUNBUFFERED': '1',
            'DYLD_LIBRARY_PATH': str(a.prefix/'lib'), 'ROS_LOG_DIR': str(a.output/(name+'-ros-logs')),
            'HOME': str(a.output), 'SKIP_DEFAULT_XML': '1'}


def peer(name, command):
    stdout = (a.output/f'{name}.stdout').open('wb')
    stderr = (a.output/f'{name}.stderr').open('wb')
    proc = subprocess.Popen(command, env=ros_env(name), cwd=a.output, stdout=stdout, stderr=stderr)
    peers.append((proc, stdout, stderr))
    (a.output/f'{name}.launch.json').write_text(json.dumps({'argv': command, 'pid': proc.pid}, indent=2))
    return proc


def wait_ready(name, proc):
    deadline = time.monotonic()+15
    while proc.poll() is None and time.monotonic() < deadline:
        text = (a.output/f'{name}.stdout').read_text()
        if '"ready": true' in text:
            return json.loads(text.splitlines()[0])
        time.sleep(.05)
    raise AssertionError(f'peer {name} not ready: {(a.output/f"{name}.stderr").read_text()}')


def talker(name, node_name):
    command = [str(a.prefix/'bin/python'), '-I', '-B', str(TALKER)]
    if node_name != 'lc_talker':
        command += ['--ros-args', '-r', f'__node:={node_name}']
    proc = peer(name, command)
    ready = wait_ready(name, proc)
    record(f'{name}_source', ready['talker_source'])
    return proc


def record(name, value):
    results[name] = value
    (a.output/'results.json').write_text(json.dumps(results, indent=2))


def state_of(observer, node):
    answer = observer.call('get_lifecycle_state', node)
    assert answer['outcome'] == 'success', answer
    return answer['detail']


def labels(answer):
    return [t['label'] for t in answer['detail']['transitions']]


def change(observer, node, transition, label):
    answer = observer.call('change_lifecycle_state', {**node, 'transition': transition, 'label': label})
    assert answer['outcome'] == 'success', answer
    assert answer['detail']['service'] == f"/{node['node']}/change_state", answer
    assert answer['detail']['transition'] == {'id': transition, 'label': label}, answer
    return answer['detail']['successful']


def sample(observer, timeout_ms):
    return observer.call('sample', {'topic': '/lifecycle_chatter', 'type': 'std_msgs/msg/String'}, timeout_ms)


def graph_has(observer, name, namespace='/'):
    answer = observer.call('graph', {})
    assert answer['outcome'] == 'success', answer
    return any(n['name'] == name and n['namespace'] == namespace for n in answer['detail']['nodes'])


def main():
    talker_process = talker('talker', 'lc_talker')
    observer = Observer('observer')
    hello = observer.ready()
    for operation in ['get_lifecycle_state', 'get_available_transitions', 'change_lifecycle_state']:
        assert operation in hello['operations'], hello
    node = {'node': 'lc_talker', 'namespace': '/'}

    # The node is reported managed and unconfigured once discovered.
    deadline = time.monotonic()+30
    while True:
        answer = observer.call('get_lifecycle_state', node)
        if answer['outcome'] == 'success' and answer['detail'].get('managed') is True:
            break
        assert time.monotonic() < deadline, answer
        time.sleep(.5)
    record('discovered', answer['detail'])
    assert answer['detail']['node'] == '/lc_talker' and answer['detail']['reachable'] is True, answer
    assert answer['detail']['service'] == '/lc_talker/get_state', answer
    assert answer['detail']['state'] == {'id': 1, 'label': 'unconfigured'}, answer
    offered = observer.call('get_available_transitions', node)
    record('unconfigured_transitions', offered['detail'])
    assert offered['outcome'] == 'success', offered
    assert offered['detail']['service'] == '/lc_talker/get_available_transitions', offered
    assert set(labels(offered)) == {'configure', 'shutdown'}, offered
    configure = next(t for t in offered['detail']['transitions'] if t['label'] == 'configure')
    assert configure['id'] == 1 and configure['goal']['label'] == 'configuring', configure

    # The worker itself is not a managed node and is reported so, not failed.
    worker_name = next(n for n in observer.call('graph', {})['detail']['nodes'] if n['name'].startswith('rosm_observer_'))
    plain = observer.call('get_lifecycle_state', {'node': worker_name['name'], 'namespace': worker_name['namespace']})
    record('not_managed', plain['detail'])
    assert plain['outcome'] == 'success' and plain['detail']['managed'] is False, plain

    # Configure and activate are accepted with the observed states inactive
    # and active. A running process is inactive: lifecycle is not process state.
    assert change(observer, node, 1, 'configure') is True
    state = state_of(observer, node)
    record('after_configure', state)
    assert state['state']['label'] == 'inactive', state
    assert talker_process.poll() is None, 'the talker process exited'
    assert set(labels(observer.call('get_available_transitions', node))) == {'cleanup', 'activate', 'shutdown'}
    # The lifecycle publication is gated by the active state.
    gated = sample(observer, 4000)
    record('inactive_sample', gated)
    assert gated['outcome'] != 'success', gated
    assert change(observer, node, 3, 'activate') is True
    state = state_of(observer, node)
    record('after_activate', state)
    assert state['state']['label'] == 'active', state
    published = sample(observer, 20000)
    record('active_sample', published['detail'] if published['outcome'] == 'success' else published)
    assert published['outcome'] == 'success', published
    assert published['detail']['value']['data'].startswith('Lifecycle HelloWorld'), published

    # Activate from active is rejected and the rejection stays: the node's
    # answer is false and the observed state is still active.
    rejected = observer.call('change_lifecycle_state', {**node, 'transition': 3, 'label': 'activate'})
    record('rejected', rejected['detail'])
    assert rejected['outcome'] == 'success' and rejected['detail']['successful'] is False, rejected
    state = state_of(observer, node)
    assert state['state']['label'] == 'active', state
    assert set(labels(observer.call('get_available_transitions', node))) == {'deactivate', 'shutdown'}

    # Deactivate and cleanup return to unconfigured.
    assert change(observer, node, 4, 'deactivate') is True
    assert state_of(observer, node)['state']['label'] == 'inactive'
    assert change(observer, node, 2, 'cleanup') is True
    state = state_of(observer, node)
    record('after_cleanup', state)
    assert state['state']['label'] == 'unconfigured', state

    # Shutdown is observed finalized because the node reports it.
    assert change(observer, node, 5, 'shutdown') is True
    state = state_of(observer, node)
    record('after_shutdown', state)
    assert state['state']['label'] == 'finalized', state
    assert talker_process.poll() is None, 'a finalized node is still a running process'

    # A live node killed from outside yields unreachable, never finalized.
    doomed_process = talker('doomed', 'lc_doomed')
    doomed = {'node': 'lc_doomed', 'namespace': '/'}
    deadline = time.monotonic()+30
    while True:
        answer = observer.call('get_lifecycle_state', doomed)
        if answer['outcome'] == 'success' and answer['detail'].get('managed') is True:
            break
        assert time.monotonic() < deadline, answer
        time.sleep(.5)
    assert change(observer, doomed, 1, 'configure') is True
    assert change(observer, doomed, 3, 'activate') is True
    assert state_of(observer, doomed)['state']['label'] == 'active'
    doomed_process.send_signal(signal.SIGKILL)
    doomed_process.wait(timeout=10)
    record('doomed_exit', doomed_process.returncode)
    # The participant leaves the graph when its lease expires.
    deadline = time.monotonic()+120
    while graph_has(observer, 'lc_doomed'):
        assert time.monotonic() < deadline, 'lc_doomed never left the graph'
        time.sleep(1)
    unreachable = observer.call('get_lifecycle_state', doomed)
    record('unreachable', unreachable['detail'])
    assert unreachable['outcome'] == 'success' and unreachable['detail']['reachable'] is False, unreachable
    assert 'finalized' not in json.dumps(unreachable), unreachable
    assert 'not in graph' in unreachable['detail']['reason'], unreachable
    refused = observer.call('change_lifecycle_state', {**doomed, 'transition': 4, 'label': 'deactivate'})
    assert refused['detail']['reachable'] is False and 'successful' not in refused['detail'], refused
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
