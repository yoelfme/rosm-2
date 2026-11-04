#!/usr/bin/env python3
"""Native black-box check of the worker's parameter operations (#79); evidence is retained."""
import argparse
import hashlib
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
p.add_argument('--domain', type=int, default=74)
a = p.parse_args()
a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=False)
(a.output/'execution.json').write_text(json.dumps({
    'argv': [sys.executable, *sys.argv], 'cwd': str(Path.cwd()),
    'candidate_revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
    'candidate_dirty': bool(subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT, text=True)),
    'source_sha256': {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest() for path in
                      [ROOT/'workers/ros_observer.py', Path(__file__), ROOT/'scripts/fixtures/ros_parameter_peer.py']},
    'started_at': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}, indent=2))
peers = []
results = {}


def selection():
    return {'runtime_prefix': str(a.prefix.resolve()), 'runtime_lock': str(a.lock.resolve()),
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
                                        env={**os.environ, 'ROS_DOMAIN_ID': '79', 'ROSM_REPOSITORY': str(ROOT)})

        def consume():
            with (self.directory/'events.jsonl').open('wb') as log:
                for line in self.process.stdout:
                    log.write(line)
                    log.flush()
                    event = json.loads(line)['event']
                    self.events.append(event)
                    self.queue.put(event)
        threading.Thread(target=consume, daemon=True).start()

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

    def ready(self):
        self.hello = self.event('ready')['hello']
        self.identity = self.hello['identity']
        return self.hello

    def send(self, value):
        self.process.stdin.write((json.dumps(value)+'\n').encode())
        self.process.stdin.flush()

    def send_request(self, operation, arguments):
        self.request_id += 1
        rid = str(self.request_id)
        self.send({'type': 'request', 'request_id': rid, 'identity': self.identity, 'operation': operation,
                   'arguments': arguments, 'timeout_ms': 20000})
        return rid
    def call(self, operation, arguments):
        rid = self.send_request(operation, arguments)
        return self.event('completed', lambda e: e['request_id'] == rid)
    def completed(self, rid, timeout):
        # event() drops the events it skips; every event is also kept in self.events.
        end = time.monotonic()+timeout
        while time.monotonic() < end:
            found = [e for e in self.events if e['type'] == 'completed' and e['request_id'] == rid]
            if found:
                return found[0]
            time.sleep(.05)
        raise AssertionError(f'request {rid} did not complete: {self.events}')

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
        if '"ready": true' in (a.output/f'{name}.stdout').read_text():
            return
        time.sleep(.05)
    raise AssertionError(f'peer {name} not ready: {(a.output/f"{name}.stderr").read_text()}')


def ros2(*args):
    """The pinned ros2 CLI, without leaving a daemon behind."""
    command = [str(a.prefix/'bin/ros2'), *args]
    run = subprocess.run(command, env=ros_env('cli'), cwd=a.output, capture_output=True, text=True, timeout=60)
    (a.output/'cli.log').open('a').write(json.dumps({'argv': command, 'returncode': run.returncode,
                                                     'stdout': run.stdout, 'stderr': run.stderr})+'\n')
    assert run.returncode == 0, f'{command}: {run.stderr}'
    return run.stdout


def param_list(node):
    return {line.strip() for line in ros2('param', 'list', node, '--no-daemon', '--spin-time', '5').splitlines()
            if line.startswith('  ')}


def record(name, value):
    results[name] = value
    (a.output/'results.json').write_text(json.dumps(results, indent=2))


def main():
    # The Python parameter callback node named in the first-release scope.
    demo = peer('demo', [str(a.prefix/'bin/python'), '-I', '-B', '-c',
                         'import json; print(json.dumps({"ready": True}), flush=True); '
                         'from demo_nodes_py.parameters.set_parameters_callback import main; main()'])
    fixture = peer('fixture', [str(a.prefix/'bin/python'), '-I', '-B', str(ROOT/'scripts/fixtures/ros_parameter_peer.py')])
    silent = peer('silent', [str(a.prefix/'bin/python'), '-I', '-B', str(ROOT/'scripts/fixtures/ros_parameter_peer.py'),
                             '--name', 'rosm_silent_peer', '--silent'])
    wait_ready('demo', demo)
    wait_ready('fixture', fixture)
    wait_ready('silent', silent)
    observer = Observer('observer')
    hello = observer.ready()
    for operation in ['list_parameters', 'get_parameters', 'set_parameters', 'set_parameters_atomically']:
        assert operation in hello['operations'], hello
    demo_node = {'node': 'set_parameters_callback', 'namespace': '/'}
    peer_node = {'node': 'rosm_parameter_peer', 'namespace': '/'}

    # List and get agree with ros2 param.
    deadline = time.monotonic()+20
    while True:
        listed = observer.call('list_parameters', demo_node)
        if listed['outcome'] == 'success' and {p['name'] for p in listed['detail']['parameters']} >= {'param1', 'param2'}:
            break
        assert time.monotonic() < deadline, listed
        time.sleep(.5)
    record('demo_list', listed['detail'])
    assert listed['detail']['node'] == '/set_parameters_callback', listed
    assert listed['detail']['service'] == '/set_parameters_callback/describe_parameters', listed
    types = {p['name']: p['type'] for p in listed['detail']['parameters']}
    assert types['param1'] == 'double' and types['param2'] == 'double', types
    assert set(types) == param_list('/set_parameters_callback'), (types, param_list('/set_parameters_callback'))
    got = observer.call('get_parameters', {**demo_node, 'names': ['param1', 'param2']})
    record('demo_get', got['detail'])
    assert got['outcome'] == 'success' and got['detail']['service'] == '/set_parameters_callback/get_parameters', got
    values = {v['name']: v for v in got['detail']['values']}
    assert values['param1']['value'] == 0.0 and values['param2']['value'] == 0.0, values
    assert got['detail']['read_at'].endswith('Z'), got
    assert 'Double value is: 0.0' in ros2('param', 'get', '/set_parameters_callback', 'param1', '--no-daemon', '--spin-time', '5')

    # A single set is accepted and the node's own pre-set cascade is observed.
    accepted = observer.call('set_parameters', {**demo_node, 'parameters': [{'name': 'param1', 'type': 'double', 'value': 1.0}]})
    record('demo_set', accepted['detail'])
    assert accepted['outcome'] == 'success', accepted
    result = accepted['detail']['results'][0]
    # The pinned rclpy reports an accepted single set with an empty reason.
    assert result['name'] == 'param1' and result['successful'] is True, accepted
    got = observer.call('get_parameters', {**demo_node, 'names': ['param1', 'param2']})
    values = {v['name']: v['value'] for v in got['detail']['values']}
    assert values == {'param1': 1.0, 'param2': 4.0}, values
    assert 'Double value is: 4.0' in ros2('param', 'get', '/set_parameters_callback', 'param2', '--no-daemon', '--spin-time', '5')

    # The fixture peer: a validation callback refuses with its own reason.
    listed = observer.call('list_parameters', peer_node)
    record('peer_list', listed['detail'])
    types = {p['name']: p['type'] for p in listed['detail']['parameters']}
    assert types['count'] == 'integer' and types['gains'] == 'double_array' and types['enabled'] == 'bool', types
    got = observer.call('get_parameters', {**peer_node, 'names': ['count', 'label', 'gains']})
    record('peer_get', got['detail'])
    values = {v['name']: v for v in got['detail']['values']}
    assert values['count']['value'] == 2 and values['label']['value'] == 'idle', values
    assert len(values['gains']['value']) == 32 and values['gains']['omitted'] == 8, values['gains']
    refused = observer.call('set_parameters', {**peer_node, 'parameters': [{'name': 'count', 'type': 'integer', 'value': 3}]})
    record('peer_refused', refused['detail'])
    result = refused['detail']['results'][0]
    assert result['successful'] is False and result['reason'] == 'count must be even', refused
    accepted = observer.call('set_parameters', {**peer_node, 'parameters': [{'name': 'count', 'type': 'integer', 'value': 4}]})
    assert accepted['detail']['results'][0]['successful'] is True, accepted

    # An atomic set with one refused value changes no value.
    atomic = observer.call('set_parameters_atomically', {**peer_node, 'parameters': [
        {'name': 'count', 'type': 'integer', 'value': 5}, {'name': 'label', 'type': 'string', 'value': 'next'}]})
    record('peer_atomic_rejected', atomic['detail'])
    assert atomic['outcome'] == 'success' and atomic['detail']['result']['successful'] is False, atomic
    assert atomic['detail']['result']['reason'] == 'count must be even', atomic
    assert atomic['detail']['service'] == '/rosm_parameter_peer/set_parameters_atomically', atomic
    got = observer.call('get_parameters', {**peer_node, 'names': ['count', 'label']})
    values = {v['name']: v['value'] for v in got['detail']['values']}
    assert values == {'count': 4, 'label': 'idle'}, values
    assert 'Integer value is: 4' in ros2('param', 'get', '/rosm_parameter_peer', 'count', '--no-daemon', '--spin-time', '5')
    atomic = observer.call('set_parameters_atomically', {**peer_node, 'parameters': [
        {'name': 'count', 'type': 'integer', 'value': 6}, {'name': 'label', 'type': 'string', 'value': 'next'}]})
    assert atomic['detail']['result']['successful'] is True, atomic
    got = observer.call('get_parameters', {**peer_node, 'names': ['count', 'label']})
    assert {v['name']: v['value'] for v in got['detail']['values']} == {'count': 6, 'label': 'next'}, got

    # An undeclared name and a wrong type return the upstream errors.
    undeclared = observer.call('set_parameters', {**peer_node, 'parameters': [{'name': 'missing', 'type': 'integer', 'value': 1}]})
    record('peer_undeclared', undeclared['detail'])
    assert undeclared['outcome'] == 'success', undeclared
    result = undeclared['detail']['results'][0]
    assert result['successful'] is False and result['reason'], undeclared
    wrong = observer.call('set_parameters', {**peer_node, 'parameters': [{'name': 'count', 'type': 'string', 'value': 'x'}]})
    record('peer_wrong_type', wrong['detail'])
    assert wrong['outcome'] == 'success', wrong
    result = wrong['detail']['results'][0]
    assert result['successful'] is False and result['reason'], wrong
    got = observer.call('get_parameters', {**peer_node, 'names': ['count']})
    assert got['detail']['values'][0]['value'] == 6, got

    # A node whose parameter services never answer delays only its own
    # request (#304): a graph and another node's request complete first.
    silent_node = {'node': 'rosm_silent_peer', 'namespace': '/'}
    deadline = time.monotonic()+20
    while '/rosm_silent_peer/get_parameters' not in str(observer.call('graph', {})['detail']):
        assert time.monotonic() < deadline, 'the silent peer has no parameter service in the graph'
        time.sleep(.2)
    started = time.monotonic()
    silent_id = observer.send_request('get_parameters', {**silent_node, 'names': ['count']})
    graph = observer.call('graph', {})
    other = observer.call('get_parameters', {**peer_node, 'names': ['count']})
    beside = time.monotonic()-started
    record('silent_beside', {'seconds': beside, 'graph': graph['outcome'], 'other': other['detail']})
    assert graph['outcome'] == 'success' and other['outcome'] == 'success', (graph, other)
    assert beside < 3, beside
    stalled = observer.completed(silent_id, timeout=20)
    waited = time.monotonic()-started
    record('silent_timeout', {'seconds': waited, 'completed': stalled})
    assert stalled['outcome'] == 'timed_out', stalled
    assert 'service did not answer' in stalled['detail']['diagnostic'], stalled
    assert 7 < waited < 10, waited
    # A stopped node yields a timeout and not a success.
    fixture.terminate()
    fixture.wait(timeout=10)
    timed_out = observer.call('get_parameters', {**peer_node, 'names': ['count']})
    record('peer_timeout', timed_out)
    assert timed_out['outcome'] == 'timed_out', timed_out
    assert 'values unknown' in str(timed_out['detail']), timed_out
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
    subprocess.run([str(a.prefix/'bin/ros2'), 'daemon', 'stop'], env=ros_env('cli'), cwd=a.output,
                   capture_output=True, text=True, timeout=60)
