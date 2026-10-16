#!/usr/bin/env python3
"""Native black-box checks; every attempt has its own retained evidence directory."""
import argparse
import hashlib
import json
import os
import queue
import shutil
import signal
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
p.add_argument('--case', choices=['ordinary', 'lock', 'custom', 'mutation', 'faults', 'identity', 'core-shadow'], default='ordinary')
p.add_argument('--fixtures', type=Path)
a = p.parse_args()
a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=False)
(a.output/'execution.json').write_text(json.dumps({
    'argv':[sys.executable,*sys.argv], 'cwd':str(Path.cwd()),
    'candidate_revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),
    'candidate_dirty':bool(subprocess.check_output(['git','status','--porcelain'],cwd=ROOT,text=True)),
    'source_sha256':{str(path.relative_to(ROOT)):hashlib.sha256(path.read_bytes()).hexdigest() for path in
                     [ROOT/'workers/ros_observer.py',Path(__file__),ROOT/'scripts/fixtures/ros_peer.py',a.binary.resolve()] if path.is_relative_to(ROOT)},
    'started_at':time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime())},indent=2))
active = []
peers = []

def inventory():
    return [{'pid':int(pid),'parent':int(parent),'group':int(group),'state':state}
            for pid,parent,group,state in (line.split() for line in subprocess.check_output(['/bin/ps','-axo','pid=,ppid=,pgid=,stat='],text=True).splitlines())]

def selection(domain=71, overlays=None):
    return {'runtime_prefix': str(a.prefix.resolve()), 'runtime_lock': str(ROOT/'runtime-inputs/ros/pixi.lock'),
            'overlays': overlays or [], 'domain': domain, 'discovery': {'range': 'LOCALHOST', 'static_peers': []},
            'cwd': str(a.output), 'context_generation': 1, 'run': None}

class Observer:
    def __init__(self, name, selected, direct=False):
        self.directory = a.output/name
        self.directory.mkdir()
        self.events = []
        self.queue = queue.Queue()
        self.request_id = 0
        self.stderr = (self.directory/'driver.stderr').open('wb')
        source = self.directory/'selection.json'
        source.write_text(json.dumps(selected, indent=2))
        command = [str(a.binary.resolve()), 'run' if direct else 'ros-context', str(source), str(self.directory/'evidence')]
        (self.directory/'command.json').write_text(json.dumps(command))
        # Deliberately hostile inherited inputs must not enter selected workers.
        env = {**os.environ, 'ROS_DOMAIN_ID': '79', 'ROS_STATIC_PEERS':'invalid-host', 'PYTHONHOME':'/invalid/python-home',
               'PYTHONPATH': '/invalid/python', 'AMENT_PREFIX_PATH': '/invalid/overlay', 'RMW_IMPLEMENTATION': 'invalid_rmw',
               'DYLD_LIBRARY_PATH':'/invalid/native-libraries', 'SHELL':'/invalid/shell'}
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.stderr, env=env)
        active.append(self)
        def consume():
            with (self.directory/'events.jsonl').open('wb') as log:
                for line in self.process.stdout:
                    log.write(line); log.flush()
                    event = json.loads(line)['event']
                    self.events.append(event); self.queue.put(event)
        threading.Thread(target=consume, daemon=True).start()

    def event(self, kind, predicate=lambda e: True, timeout=12):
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
        self.process.stdin.write((json.dumps(value)+'\n').encode()); self.process.stdin.flush()

    def request(self, operation, arguments=None, identity=None):
        self.request_id += 1
        self.send({'type': 'request', 'request_id': str(self.request_id), 'identity': identity or self.identity,
                   'operation': operation, 'arguments': arguments or {}, 'timeout_ms': 10000})
        return str(self.request_id)

    def call(self, operation, arguments=None):
        rid = self.request(operation, arguments)
        return self.event('completed', lambda e: e['request_id'] == rid)

    def stop(self):
        if self.process.poll() is None:
            self.send({'type': 'stop'})
        self.process.wait(timeout=12)

def peer(name, domain=71, overlays=None, custom=False, unverified_hash=False):
    env = {'PATH': str(a.prefix/'bin')+':/usr/bin:/bin', 'ROS_DOMAIN_ID': str(domain),
           'RMW_IMPLEMENTATION': 'rmw_fastrtps_cpp', 'ROS_AUTOMATIC_DISCOVERY_RANGE': 'LOCALHOST',
           'AMENT_PREFIX_PATH': ':'.join([*(overlays or []), str(a.prefix)]), 'PYTHONUNBUFFERED': '1',
           'DYLD_LIBRARY_PATH': ':'.join(str(Path(x)/'lib') for x in [*(overlays or []),str(a.prefix)]),
           'ROS_LOG_DIR': str(a.output/(name+'-ros-logs')), 'SKIP_DEFAULT_XML': '1'}
    cmd = [str(a.prefix/'bin/python'), '-I', '-B', str(ROOT/'scripts/fixtures/ros_peer.py'), '--name', name]
    for overlay in overlays or []: cmd.extend(['--overlay', overlay])
    if custom: cmd.append('--custom')
    if unverified_hash: cmd.append('--unverified-hash')
    stdout = (a.output/f'{name}.stdout').open('wb'); stderr = (a.output/f'{name}.stderr').open('wb')
    proc = subprocess.Popen(cmd, env=env, cwd=a.output, stdout=stdout, stderr=stderr)
    peers.append((proc, stdout, stderr))
    (a.output/f'{name}.launch.json').write_text(json.dumps({'argv': cmd, 'environment': env, 'pid': proc.pid}, indent=2))
    deadline = time.monotonic()+8
    while not (a.output/f'{name}.stdout').read_text() and proc.poll() is None and time.monotonic() < deadline:
        time.sleep(.05)
    assert proc.poll() is None and '"ready": true' in (a.output/f'{name}.stdout').read_text(), f'peer failed: {(a.output/f"{name}.stderr").read_text()}'
    return proc

def ordinary():
    (a.output/'rclpy.py').write_text('raise RuntimeError("cwd Python leakage")\n')
    external = peer('independent_peer')
    observer = Observer('ordinary', selection())
    hello = observer.ready()
    assert hello['role'] == 'ros_observer' and hello['identity']['run'] is None
    assert hello['dependencies']['python'].startswith('3.12.')
    result = observer.call('sample', {'topic': '/native_sample', 'type': 'std_msgs/msg/String'})
    assert result['outcome'] == 'success', result
    assert result['detail']['value'] == {'data': 'independent-native-peer'}, result
    deadline = time.monotonic()+5
    graph = observer.call('graph')['detail']
    while not any(n['name'] == 'independent_peer' for n in graph['nodes']) and time.monotonic() < deadline:
        time.sleep(.1)
        graph = observer.call('graph')['detail']
    assert any(n['name'] == 'independent_peer' for n in graph['nodes']), graph
    assert any(t['name'] == '/native_sample' for t in graph['topics']), graph
    missing = observer.call('sample', {'topic':'/native_sample', 'type':'not_installed_msgs/msg/Sample'})
    assert missing['outcome'] == 'failure' and 'type_support_unavailable' in str(missing['detail']), missing
    observer.stop()
    assert observer.process.returncode == 0 and external.poll() is None

def lock_mismatch():
    changed = a.output/'unrelated.lock'
    changed.write_text('version: 6\nenvironments: {}\npackages: []\n')
    selected = selection(); selected['runtime_lock'] = str(changed)
    observer = Observer('lock-mismatch', selected)
    observer.process.wait(timeout=8)
    assert observer.process.returncode != 0
    assert 'runtime lock does not contain installed package' in (observer.directory/'driver.stderr').read_text()
    assert not any(e['type']=='ready' for e in observer.events)

def fixture(version):
    assert a.fixtures, '--fixtures is required'
    return str((a.fixtures/('v'+str(version))/'install/rosm_context_interfaces').resolve())

def mutation():
    overlay = a.output/'mutable-overlay'
    shutil.copytree(fixture(1), overlay)
    external = peer('mutation_peer', domain=73, overlays=[str(overlay)], custom=True)
    observer = Observer('mutation', selection(73, [str(overlay)])); observer.ready()
    graph_observer = Observer('mutation-graph', selection(73, [str(overlay)])); graph_observer.ready()
    package = overlay/'share/rosm_context_interfaces/package.xml'
    package.write_text(package.read_text().replace('1.0.0', '9.0.0'))
    result = observer.call('sample', {'topic':'/native_sample', 'type':'rosm_context_interfaces/msg/Sample'})
    assert result['outcome'] == 'failure' and 'context_changed' in str(result['detail']), result
    result = graph_observer.call('graph')
    assert result['outcome'] == 'failure' and 'context_changed' in str(result['detail']), result
    assert external.poll() is None

def custom():
    first, second = fixture(1), fixture(2)
    a_peer = peer('context_v1_peer', domain=71, overlays=[first], custom=True)
    b_peer = peer('context_v2_peer', domain=72, overlays=[second], custom=True)
    left = Observer('context-v1', selection(71, [first,second])); left.ready()
    right = Observer('context-v2', selection(72, [second,first])); right.ready()
    sample = {'topic':'/native_sample','type':'rosm_context_interfaces/msg/Sample'}
    v1 = left.call('sample', sample); v2 = right.call('sample', sample)
    assert v1['outcome'] == v2['outcome'] == 'success', (v1,v2)
    assert v1['detail']['value'] == {'text':'overlay-v1','sequence':27}, v1
    assert v2['detail']['value'] == {'reading':27.5,'labels':['overlay-v2','native']}, v2
    assert v1['detail']['type_hash'] != v2['detail']['type_hash']
    assert v1['detail']['support']['prefix'] == first and v2['detail']['support']['prefix'] == second
    assert left.identity['context_id'] != right.identity['context_id']
    changed_domain = Observer('changed-domain', selection(74, [first,second])); changed_domain.ready()
    assert changed_domain.identity['context_id'] != left.identity['context_id']
    reversed_order = Observer('reversed-order', selection(71, [second,first])); reversed_order.ready()
    assert reversed_order.identity['context_id'] != left.identity['context_id']
    conflict = reversed_order.call('sample', sample)
    assert conflict['outcome'] == 'failure' and 'schema_conflict' in str(conflict['detail']), conflict
    reversed_order.stop(); changed_domain.stop()
    # The already running v1 observer must reject a newly arrived incompatible endpoint.
    wrong = peer('conflicting_v2_peer', domain=71, overlays=[second], custom=True)
    deadline = time.monotonic()+8
    while True:
        observed = left.call('graph')['detail']
        topic = next(t for t in observed['topics'] if t['name']=='/native_sample')
        if any(p['type_hash'] == v2['detail']['type_hash'] for p in topic['publishers']): break
        assert time.monotonic() < deadline, observed
        time.sleep(.1)
    conflict = left.call('sample', sample)
    assert conflict['outcome'] == 'failure' and 'schema_conflict' in str(conflict['detail']), conflict
    assert right.call('sample', sample)['detail']['value'] == {'reading':27.5,'labels':['overlay-v2','native']}
    # Type support exists, but an absent generated descriptor is explicitly unverified.
    unknown = a.output/'unverified-overlay'; shutil.copytree(first, unknown)
    (unknown/'share/rosm_context_interfaces/msg/Sample.json').unlink()
    unverified = Observer('unverified-schema', selection(73, [str(unknown)])); unverified.ready()
    rejected = unverified.call('sample', sample)
    assert rejected['outcome'] == 'failure' and 'schema_unverified' in str(rejected['detail']), rejected
    unverified.stop()
    remote_unknown = peer('unknown_hash_peer', domain=73, overlays=[first], custom=True, unverified_hash=True)
    remote = Observer('unverified-remote-schema', selection(73, [first])); remote.ready()
    rejected = remote.call('sample', sample)
    assert rejected['outcome'] == 'failure' and 'schema_unverified: publisher' in str(rejected['detail']), rejected
    remote.stop(); assert remote_unknown.poll() is None
    assert all(p.poll() is None for p in [a_peer, b_peer, wrong])

def faults():
    first_peer = peer('surviving_peer_71', domain=71)
    second_peer = peer('surviving_peer_72', domain=72)
    first = Observer('failure-context', selection()); first.ready()
    selected = selection(72); selected['context_generation'] = 4; selected['run'] = {'id':'optional-run','generation':8}
    second = Observer('independent-context', selected); second.ready()
    assert second.identity['context_generation'] == 4 and second.identity['run']['generation'] == 8
    old = json.loads(json.dumps(second.identity)); old['run']['generation'] = 7
    second.request('graph', identity=old); second.event('rejected')
    assert second.call('graph')['outcome'] == 'success'
    launch = json.loads((first.directory/'evidence/selected-launch.json').read_text())
    incompatible = json.loads(json.dumps(launch)); incompatible['required_operations'].append('not_a_native_capability')
    bad = Observer('incompatible-native-handshake', incompatible, direct=True)
    bad.event('invalidated', lambda e:'incompatible' in e['reason']); bad.process.wait(timeout=10)
    assert bad.process.returncode != 0 and not any(e['type']=='ready' for e in bad.events)
    stale_launch = json.loads(json.dumps(launch))
    stale_launch['args'] = ['-I','-B',str(ROOT/'scripts/fixtures/stale_native_event.py'),launch['executable'],*launch['args']]
    stale = Observer('stale-native-event', stale_launch, direct=True); stale.ready()
    rid = stale.request('graph')
    stale.event('stale', lambda e:e['request_id']==rid)
    completed = stale.event('completed', lambda e:e['request_id']==rid)
    assert completed['outcome'] == 'success' and 'nodes' in completed['detail']
    assert sum(e['type']=='completed' and e['request_id']==rid for e in stale.events) == 1
    stale.stop()
    unavailable = selection(); unavailable['runtime_prefix'] = str(a.output/'missing-runtime')
    missing = Observer('unavailable-dependency', unavailable)
    missing.process.wait(timeout=8)
    assert missing.process.returncode != 0 and (missing.directory/'driver.stderr').read_text()
    # Pending real subscription is failed and invalidated when its actual worker dies.
    rid = first.request('sample', {'topic':'/no_publisher_here','type':'std_msgs/msg/String'})
    first.event('acknowledged', lambda e:e['request_id']==rid)
    started = next(e for e in first.events if e['type']=='started')
    os.kill(started['worker_pid'], signal.SIGKILL)
    first.event('invalidated')
    completed = first.event('completed', lambda e:e['request_id']==rid)
    assert completed['outcome'] == 'failure'
    first.process.wait(timeout=10)
    assert first.process.returncode != 0
    assert second.call('sample', {'topic':'/native_sample','type':'std_msgs/msg/String'})['detail']['value'] == {'data':'independent-native-peer'}
    assert first_peer.poll() is None and second_peer.poll() is None
    second.send({'type':'advance_generation'})
    invalidation = second.event('invalidated')
    assert invalidation['identity'] == second.identity
    second.process.wait(timeout=10)
    assert second.process.returncode == 0

def identity():
    first = Observer('identity-base', selection()); first.ready()
    baseline = first.identity['context_id']; first.stop()
    changed = selection(); changed['context_generation'] = 7; changed['run'] = {'id':'independent-run','generation':2}
    generation = Observer('identity-generation', changed); generation.ready()
    assert generation.identity['context_id'] == baseline
    assert generation.identity['context_generation'] == 7 and generation.identity['run']['generation'] == 2
    generation.stop()
    lock = a.output/'equivalent-pins.lock'; lock.write_text((ROOT/'runtime-inputs/ros/pixi.lock').read_text()+'\n# a distinct selected runtime lock\n')
    changed = selection(); changed['runtime_lock'] = str(lock)
    locked = Observer('identity-lock', changed); locked.ready()
    assert locked.identity['context_id'] != baseline; locked.stop()
    changed = selection(); changed['discovery']['range'] = 'OFF'
    discovery = Observer('identity-discovery', changed); discovery.ready()
    assert discovery.identity['context_id'] != baseline; discovery.stop()
    persisted = json.loads((first.directory/'evidence/context.json').read_text())
    launch = json.loads((first.directory/'evidence/selected-launch.json').read_text())
    assert persisted['identity']['context_id'] == baseline
    assert launch['environment']['ROS_DOMAIN_ID'] == '71' and launch['environment']['RMW_IMPLEMENTATION'] == 'rmw_fastrtps_cpp'
    assert launch['environment']['ROS_STATIC_PEERS'] == ''
    assert all(key not in launch['environment'] for key in ['PYTHONPATH','PYTHONHOME','SHELL','HOME'])
    assert launch['args'][0] == '-I' and launch['cwd'] == str(a.output)

def core_shadow():
    overlay = a.output/'core-shadow-overlay'
    location = overlay/'lib/python3.12/site-packages/rclpy'
    shutil.copytree(a.prefix/'lib/python3.12/site-packages/rclpy', location)
    observer = Observer('core-shadow', selection(73, [str(overlay)]))
    observer.event('invalidated')
    observer.process.wait(timeout=10)
    assert observer.process.returncode != 0 and not any(e['type']=='ready' for e in observer.events)
    stderr = (observer.directory/'evidence/supervisor/worker.stderr').read_text()
    assert 'locked runtime dependency shadowed' in stderr, stderr

result = {'case': a.case, 'result': 'fail'}
try:
    {'ordinary': ordinary, 'lock': lock_mismatch, 'custom':custom, 'mutation':mutation, 'faults':faults, 'identity':identity, 'core-shadow':core_shadow}[a.case]()
    result['result'] = 'pass'
except Exception as error:
    result['reason'] = repr(error)
finally:
    groups = {e['process_group'] for observer in active for e in observer.events if e['type']=='started'}
    pids = {observer.process.pid for observer in active} | {proc.pid for proc,_,_ in peers}
    owned_before = [p for p in inventory() if p['pid'] in pids or p['group'] in groups]
    pids.update(p['pid'] for p in owned_before)
    for observer in active:
        try: observer.stop()
        except Exception as error: result.setdefault('cleanup_errors', []).append(repr(error))
        observer.stderr.close()
    for proc, stdout, stderr in peers:
        if proc.poll() is None: proc.send_signal(signal.SIGINT)
        try: proc.wait(timeout=5)
        except subprocess.TimeoutExpired: proc.kill(); proc.wait(); result.setdefault('cleanup_errors', []).append('peer required kill')
        stdout.close(); stderr.close()
        if proc.returncode != 0: result.setdefault('cleanup_errors', []).append(f'peer {proc.pid} exit {proc.returncode}')
    remaining = [p for p in inventory() if (p['pid'] in pids or p['group'] in groups) and not p['state'].startswith('Z')]
    audit = {'owned_before_cleanup':owned_before, 'remaining':remaining,
             'supervisor_exits':[{'pid':o.process.pid,'exit':o.process.returncode,'case':o.directory.name} for o in active],
             'peer_exits':[{'pid':p.pid,'exit':p.returncode} for p,_,_ in peers]}
    (a.output/'process-audit.json').write_text(json.dumps(audit,indent=2))
    if remaining: result.setdefault('cleanup_errors', []).append('owned processes remain')
    if result.get('cleanup_errors'): result['result'] = 'fail'
    (a.output/'result.json').write_text(json.dumps(result, indent=2))
    print(json.dumps(result), flush=True)
sys.exit(0 if result['result'] == 'pass' and not result.get('cleanup_errors') else 1)
