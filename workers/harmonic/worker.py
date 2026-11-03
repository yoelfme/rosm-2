#!/usr/bin/env python3
"""Harmonic control adapter. No ROS import, retries, or automatic restart."""
from collections import deque
import hashlib
import json
import math
import xml.etree.ElementTree as ET
import os
from pathlib import Path
import queue
import re
import signal
import select
import subprocess
import sys
import threading
import time

from payload import describe

spec = json.loads(Path(sys.argv[1]).read_text())
identity = spec['identity']
role = 'harmonic'
start = time.monotonic_ns()
write_lock = threading.Lock()
samples = deque(maxlen=256)
responses = {}
data_lock = threading.Lock()
stop = threading.Event()
commands = queue.Queue(maxsize=64)
children = []
# The server's recent error lines, (observed_ns, text): UserCommands queues a
# spawn and answers true, so a missing model shows only here (#200).
server_errors = deque(maxlen=8)
state = 'initializing'
last_sim = None
last_advance = None
paused_sim = None
resetting = False
spawning = False
# health() judges a stall again from this monotonic_ns on; spawn() sets it.
settled = 0
native_ready = queue.Queue(maxsize=1)


def describe_world():
    if len(sys.argv) > 4:
        description = json.loads(Path(sys.argv[4]).read_text())
    else:
        worlds = ET.parse(sys.argv[3]).getroot().findall('world')
        if len(worlds) != 1:
            raise ValueError('select exactly one declared SDF world')
        world = worlds[0]
        initial = []
        for model in world.findall('model'):
            pose = model.find('pose')
            if pose is not None and pose.attrib:
                raise ValueError('non-default SDF pose semantics require explicit world description')
            values = [float(v) for v in (pose.text if pose is not None else '0 0 0 0 0 0').split()]
            if len(values) != 6 or not all(math.isfinite(v) for v in values):
                raise ValueError('invalid model pose')
            sr, cr = math.sin(values[3]/2), math.cos(values[3]/2)
            sp, cp = math.sin(values[4]/2), math.cos(values[4]/2)
            sy, cy = math.sin(values[5]/2), math.cos(values[5]/2)
            initial.append({'name':model.attrib['name'],'position':values[:3],
                            'orientation':[sr*cp*cy-cr*sp*sy,cr*sp*cy+sr*cp*sy,cr*cp*sy-sr*sp*cy,cr*cp*cy+sr*sp*sy]})
        description = {'world':world.attrib['name'],'world_path':str(Path(sys.argv[3]).resolve()),
                       'world_sha256':hashlib.sha256(Path(sys.argv[3]).read_bytes()).hexdigest(),'initial_state':initial}
    if hashlib.sha256(Path(sys.argv[3]).read_bytes()).hexdigest() != description['world_sha256']:
        raise ValueError('selected world changed after description')
    return description


def initial_checks(observations, expected_poses=None, tolerance=1e-6):
    poses = [sample for sample in observations if sample['kind'] == 'pose']
    latest = poses[-1]['message'].get('pose', []) if poses else []
    results = []
    for expected in world_description['initial_state'] if expected_poses is None else expected_poses:
        actual = next((pose for pose in latest if pose.get('name') == expected['name']), None)
        position_error = orientation_error = None
        if actual:
            position = [actual.get('position', {}).get(axis, 0) for axis in ['x','y','z']]
            orientation = [actual.get('orientation', {}).get(axis, 0) for axis in ['x','y','z','w']]
            position_error = max(abs(a-b) for a,b in zip(position,expected['position']))
            orientation_error = min(max(abs(a-b) for a,b in zip(orientation,expected['orientation'])),
                                    max(abs(a+b) for a,b in zip(orientation,expected['orientation'])))
        results.append({'name':expected['name'],'expected':expected,'observed':actual,
                        'confirmed':actual is not None and position_error < tolerance and orientation_error < tolerance,
                        'position_error':position_error,'orientation_error':orientation_error})
    return results


def emit(message):
    with write_lock:
        if 'stamp' in message:
            message['stamp'] = {'identity': identity, 'origin': role,
                                'observed_ns': time.monotonic_ns()-start, 'simulation_ns': last_sim}
        print(json.dumps(message, separators=(',', ':')), flush=True)


def diagnostic(value):
    print(json.dumps({'monotonic_ns': time.monotonic_ns()-start, 'identity': identity, **value}),
          file=sys.stderr, flush=True)


def ns(stamp):
    return int(stamp.get('sec', 0))*1_000_000_000+int(stamp.get('nsec', 0))


def read_native():
    global last_sim, last_advance
    try:
        for line in native.stdout:
            value = json.loads(line)
            now = time.monotonic_ns()
            value['observed_ns'] = now
            diagnostic({'native': value})
            with data_lock:
                if value['kind'] == 'ready':
                    native_ready.put_nowait(value)
                elif value['kind'] in ('clock', 'stats', 'pose'):
                    value['simulation_ns'] = ns(value['message'].get('header', {}).get('stamp', {}) if value['kind'] == 'pose' else value['message'].get('sim' if value['kind'] == 'clock' else 'simTime', {}))
                    if resetting and value['simulation_ns'] != 0:
                        diagnostic({'discarded_pre_reset_observation': value})
                        continue
                    if value['kind'] == 'clock':
                        if last_sim is not None and value['simulation_ns'] < last_sim:
                            diagnostic({'error': 'simulation time moved backwards without a new generation'})
                            stop.set()
                        if value['simulation_ns'] != last_sim:
                            last_advance = now
                        last_sim = value['simulation_ns']
                    samples.append(value)
                elif value['kind'] == 'control':
                    responses[value['request_id']] = value
    except Exception as error:
        diagnostic({'native_reader_error': repr(error)})
    stop.set()


def read_server():
    for line in server.stdout:
        sys.stderr.write(line)
        sys.stderr.flush()
        plain = re.sub(r'\x1b\[[0-9;]*m', '', line).rstrip()
        if '[Err]' in plain or 'Error' in plain:
            server_errors.append((time.monotonic_ns(), re.sub(r'^.*Msg: ', '', plain)))


def snapshot():
    with data_lock:
        return list(samples)


def view():
    recent = snapshot()
    clocks = [s for s in recent if s['kind'] == 'clock']
    poses = [s for s in recent if s['kind'] == 'pose']
    return {'state': state, 'simulation_ns': last_sim,
            'pose': poses[-1]['message'] if poses else None,
            'last_clock_observed_ns': clocks[-1]['observed_ns']-start if clocks else None,
            'clock_age_ns': time.monotonic_ns()-clocks[-1]['observed_ns'] if clocks else None}


def complete(request, outcome, detail, fatal=True):
    global state
    if outcome != 'success' and fatal:
        state = 'unknown'
    emit({'type': 'complete', 'request_id': request['request_id'], 'stamp': {},
          'outcome': outcome, 'detail': detail, 'fatal': fatal})
    if outcome != 'success' and fatal:
        stop.set()


def spawn(request, deadline):
    """One EntityFactory request while paused, confirmed in the observed poses
    within 1e-3 and the deadline; a failure keeps the worker alive (#200).
    `remove` sends one Entity request the same way and is confirmed once a
    pose sample after the reply no longer names the model (#202)."""
    global spawning, settled
    rid = request['request_id']
    arguments = request['arguments']
    name = arguments['name']
    removing = request['operation'] == 'remove'
    if removing:
        mode, factory = 4, {'name': name, 'type': 'MODEL'}
    else:
        pose = arguments['pose']
        mode, factory = 3, {'sdf_filename': arguments['sdf_filename'], 'name': name, 'allow_renaming': False,
                            'pose': {'position': dict(zip('xyz', pose['position'])),
                                     'orientation': dict(zip('xyzw', pose['orientation']))}}
    # The first sensor in the world initializes the render engine inside the
    # server loop, which stops statistics for about a second; health() skips
    # its stall rule while a spawn is pending, and this deadline bounds it.
    # The render engine can start just after the pose confirms the spawn: on
    # montreal_line, the largest e2e-pilot circuit, statistics stopped for
    # 1.07-1.23 s from that point (#278). So the skip continues for 5 s after
    # the spawn ends; a stall in steady running still stops the world in 1 s.
    spawning = True
    sent = time.monotonic_ns()
    try:
        native.stdin.write(f"{rid} {mode} {min(request['timeout_ms'], 2000)} {json.dumps(factory)}\n")
        native.stdin.flush()
        response = None
        while time.monotonic() < deadline and not stop.is_set():
            with data_lock:
                response = responses.pop(rid, None)
            if response:
                break
            time.sleep(.01)
        if not response or not response['executed'] or not response['result'] or not response['data']:
            # The Boolean reply carries no text: name the flag that failed.
            why = ('not answered' if not response else 'not executed' if not response['executed']
                   else 'failed' if not response['result'] else 'rejected')
            complete(request, 'failure', f"model {name}: {'remove' if removing else 'create'} request {why}", fatal=False)
            return
        deadline = time.monotonic()+10
        while time.monotonic() < deadline and not stop.is_set():
            observations = [s for s in snapshot() if s['observed_ns'] >= response['observed_ns']]
            if removing:
                poses = [s for s in observations if s['kind'] == 'pose']
                observed = next((p for p in poses[-1]['message'].get('pose', []) if p.get('name') == name), None) if poses else None
                check = {'name': name, 'observed': observed, 'confirmed': bool(poses) and observed is None}
            else:
                check = initial_checks(observations, [{'name': name, **pose}], 1e-3)[0]
            if check['confirmed']:
                complete(request, 'success', {**view(), 'native_response': response, 'spawn_check': check})
                return
            time.sleep(.01)
        errors = [text for observed, text in list(server_errors) if observed >= sent]
        complete(request, 'failure', f"model {name}: {'still' if removing else 'not'} in the scene state after 10 s"
                 + (f"; server: {' '.join(errors)}" if errors else ''), fatal=False)
    finally:
        settled = time.monotonic_ns()+5_000_000_000
        spawning = False


def execute(request):
    global state, paused_sim, identity, last_sim, last_advance, resetting
    rid = request['request_id']
    is_reset = request['type'] == 'reset_generation'
    if is_reset:
        with data_lock:
            identity = request['identity']
            resetting = True
            state = 'resetting'
            samples.clear()
            last_sim = last_advance = None
    emit({'type': 'ack', 'request_id': rid, 'stamp': {}})
    operation = request['operation']
    if request['arguments'] != {} and operation not in ('spawn', 'remove'):
        complete(request, 'failure', {'state': 'unknown', 'error': 'this control accepts empty arguments only'})
        return
    deadline = time.monotonic()+request['timeout_ms']/1000
    if operation in ('spawn', 'remove'):
        spawn(request, deadline)
        return
    if operation == 'observe':
        while state == 'initializing' and time.monotonic() < deadline and not stop.is_set():
            time.sleep(.01)
        complete(request, 'success' if state in ('running', 'paused') else 'failure', view())
        return
    if operation not in ('pause', 'resume', 'reset_world') or (operation == 'reset_world' and not is_reset):
        complete(request, 'failure', {'state': 'unknown', 'error': 'unsupported operation'})
        return
    # A receipt acknowledgement never changes observed simulation state.
    state = 'resetting' if is_reset else 'unknown'
    native.stdin.write(f"{rid} {2 if is_reset else int(operation == 'pause')} {min(request['timeout_ms'], 2000)}\n")
    native.stdin.flush()
    response = None
    while time.monotonic() < deadline and not stop.is_set():
        with data_lock:
            response = responses.pop(rid, None)
        if response:
            break
        time.sleep(.01)
    if not response or not response['executed'] or not response['result'] or not response['data']:
        complete(request, 'timed_out' if not response or not response['executed'] else 'failure', {'state': 'unknown', 'error': 'native world-control unavailable or rejected',
                                      'native_response': response})
        return
    # Require fresh independent world statistics and clock samples after acceptance.
    confirmed_at = response['observed_ns']
    while time.monotonic() < deadline and not stop.is_set():
        observations = [s for s in snapshot() if s['observed_ns'] >= confirmed_at]
        clocks = [s for s in observations if s['kind'] == 'clock']
        stats = [s for s in observations if s['kind'] == 'stats']
        if operation == 'resume':
            confirmed = len(clocks) >= 2 and clocks[-1]['simulation_ns'] > clocks[0]['simulation_ns'] and stats and not stats[-1]['message'].get('paused', False)
        else:
            # Fresh stats distinguish a responsive paused world from a frozen process.
            stable = [s for s in observations if s['observed_ns'] >= time.monotonic_ns()-350_000_000]
            times = [s['simulation_ns'] for s in stable]
            confirmed = len(stats) >= 2 and stats[-1]['message'].get('paused', False) and times and len(set(times)) == 1 and stats[-1]['observed_ns']-stats[0]['observed_ns'] >= 350_000_000 and clocks
        if confirmed and is_reset:
            poses = [s for s in observations if s['kind'] == 'pose']
            confirmed = last_sim == 0 and all(check['confirmed'] for check in initial_checks(observations))
        if confirmed:
            resetting = False
            paused_sim = last_sim if operation in ('pause', 'reset_world') else None
            state = 'paused' if operation in ('pause', 'reset_world') else 'running'
            complete(request, 'success', {**view(), 'native_response': response,
                      'initial_state_checks': initial_checks(observations) if is_reset else None,
                      'observations': [{**s, 'observed_ns': s['observed_ns']-start} for s in observations[-32:]]})
            return
        time.sleep(.01)
    complete(request, 'timed_out', {'state': 'unknown', 'error': 'accepted control was not observed complete',
                                   'native_response': response})


def read_commands():
    pending = b''
    try:
        while not stop.is_set():
            if not select.select([0], [], [], .1)[0]:
                continue
            chunk = os.read(0, 4096)
            if not chunk:
                break
            pending += chunk
            while b'\n' in pending:
                line, pending = pending.split(b'\n', 1)
                if len(line) > 65535:
                    raise ValueError('control frame exceeds 64 KiB')
                request = json.loads(line)
                if request['type'] == 'reset_generation':
                    expected = json.loads(json.dumps(identity))
                    if not expected['run']:
                        raise ValueError('reset requires owned run')
                    expected['run']['generation'] += 1
                    if request['operation'] != 'reset_world' or request['identity'] != expected:
                        raise ValueError('unsanctioned generation transition')
                elif request['type'] != 'request' or request['identity'] != identity:
                    raise ValueError('unexpected control or stale identity')
                commands.put_nowait(request)
            if len(pending) > 65535:
                raise ValueError('control frame exceeds 64 KiB')
    except Exception as error:
        diagnostic({'control_reader_error': repr(error)})
    stop.set()


def health():
    global state
    while not stop.wait(.1):
        if any(child.poll() is not None for child in children):
            diagnostic({'error': 'native child exited', 'exit_codes': [c.poll() for c in children]})
            stop.set()
            return
        recent = snapshot()
        clocks = [s for s in recent if s['kind'] == 'clock']
        if state == 'initializing' and len(clocks) > 1 and clocks[-1]['simulation_ns'] > clocks[0]['simulation_ns']:
            state = 'running'
        stats = [s for s in recent if s['kind'] == 'stats']
        now = time.monotonic_ns()
        if state == 'paused' and last_sim != paused_sim:
            state = 'unknown'
            diagnostic({'error': 'clock advanced after confirmed pause without an owned resume', **view()})
            stop.set()
            return
        if not spawning and now >= settled and last_advance and ((state == 'running' and now-last_advance > 1_000_000_000) or
                             (stats and now-stats[-1]['observed_ns'] > 1_000_000_000)):
            state = 'unknown'
            diagnostic({'error': 'world observations stalled; live data invalidated', **view()})
            stop.set()
            return
        emit({'type': 'heartbeat', 'stamp': {}})


signalled = threading.Event()
def on_signal(*_):
    signalled.set()
    stop.set()
for sig in (signal.SIGINT, signal.SIGTERM):
    signal.signal(sig, on_signal)
try:
    prefix = Path(os.environ['CONDA_PREFIX'])
    versions = describe(prefix)
    if versions['runtime_lock_sha256'] != spec['runtime_lock_sha256']:
        raise ValueError('launch lock does not identify the selected native payload')
    world_description = describe_world()
    diagnostic({'initialization': 'payload_validated', 'elapsed_ns': time.monotonic_ns()-start,
                **{key: versions[key] for key in ('package_records_match', 'package_records_sha256', 'runtime_lock_sha256')}})
    if stop.is_set():
        sys.exit(0)
    native = subprocess.Popen([sys.argv[2], world_description['world']], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True)
    children.append(native)
    threading.Thread(target=read_native, daemon=True).start()
    native_deadline = time.monotonic()+10
    while True:
        if stop.is_set():
            sys.exit(0)
        if native.poll() is not None:
            raise RuntimeError('native exited before initialization completed')
        if time.monotonic() >= native_deadline:
            raise TimeoutError('native initialization deadline exceeded')
        try:
            ready = native_ready.get(timeout=.05)
            break
        except queue.Empty:
            pass
    if stop.is_set():
        sys.exit(0)
    diagnostic({'initialization': 'native_ready', 'elapsed_ns': time.monotonic_ns()-start})
    versions.update({'python': sys.version.split()[0], 'python_executable': sys.executable,
                     'prefix': str(prefix), 'partition': os.environ['GZ_PARTITION'],
                     'world': world_description['world'], 'native_executable':str(Path(sys.argv[2]).resolve()),
                     'transport_headers': ready['transport'], 'msgs_headers': ready['msgs'],
                     'native_sha256': hashlib.sha256(Path(sys.argv[2]).read_bytes()).hexdigest(),
                     'world_sha256': hashlib.sha256(Path(sys.argv[3]).read_bytes()).hexdigest()})
    if stop.is_set():
        sys.exit(0)
    emit({'type': 'hello', 'major': 1, 'minor': 0, 'role': role, 'identity': identity,
          'operations': ['observe', 'pause', 'resume', 'reset_world', 'spawn', 'remove'], 'dependencies': versions})
    if stop.is_set():
        sys.exit(0)
    server_command = [str(prefix/'bin/gz'), 'sim', '-s', '-r', '-v', '3', sys.argv[3]]
    diagnostic({'server_command': server_command})
    server = subprocess.Popen(server_command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, text=True, errors='replace')
    children.append(server)
    threading.Thread(target=read_server, daemon=True).start()
    diagnostic({'processes': {'worker': os.getpid(), 'native': native.pid, 'server': server.pid, 'group': os.getpgrp()}})
    threading.Thread(target=read_commands, daemon=True).start()
    threading.Thread(target=health, daemon=True).start()
    while not stop.is_set():
        try:
            execute(commands.get(timeout=.05))
        except queue.Empty:
            pass
finally:
    stop.set()
    # A stop signal comes from the guardian, which interrupts every owned
    # process itself (#129); forward only when the worker stops on its own.
    if not signalled.is_set():
        for child in reversed(children):
            if child.poll() is None:
                child.send_signal(signal.SIGINT)
    for child in reversed(children):
        # The guardian/reaper owns the single persisted 5s/TERM/5s/KILL
        # schedule and birth-identity inventory, including after owner death.
        # A private timeout here races that authority and hides escalation.
        # Remain its owned launcher while reaping; it will bound this wait if
        # a child resists shutdown. Never independently TERM/KILL descendants.
        code = child.wait()
        diagnostic({'child_termination': {'pid': child.pid, 'exit_code': code}})
