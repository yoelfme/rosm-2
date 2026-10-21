#!/usr/bin/env python3
"""Bounded supervised adapter. Native rendering stays on the child's main thread."""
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

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'harmonic'))
from payload import describe

spec = json.loads(Path(sys.argv[1]).read_text())
identity = spec['identity']
start = time.monotonic_ns()
stop = threading.Event()
write_lock = threading.Lock()
responses = queue.Queue(maxsize=4)
commands = queue.Queue(maxsize=64)
native = None


def emit(message):
    with write_lock:
        if 'stamp' in message:
            message['stamp'] = {'identity': identity, 'origin': 'scene',
                                'observed_ns': time.monotonic_ns() - start, 'simulation_ns': None}
        print(json.dumps(message, separators=(',', ':')), flush=True)


def diagnostic(value):
    print(json.dumps(value, separators=(',', ':')), file=sys.stderr, flush=True)


def read_native():
    try:
        while not stop.is_set():
            line = native.stdout.readline(65537)
            if not line:
                break
            if len(line) > 65536 or not line.endswith('\n'):
                raise ValueError('native frame exceeds metadata bound')
            value = json.loads(line)
            diagnostic({'native': value})
            responses.put_nowait(value)
    except Exception as error:
        diagnostic({'native_reader_error': repr(error)})
    stop.set()


def read_commands():
    try:
        while not stop.is_set():
            line = sys.stdin.readline(65537)
            if not line:
                break
            if len(line) > 65536 or not line.endswith('\n'):
                raise ValueError('control frame exceeds bound')
            value = json.loads(line)
            if value['type'] == 'stop':
                break
            commands.put_nowait(value)
    except Exception as error:
        diagnostic({'control_error': repr(error)})
    stop.set()


def health():
    while not stop.wait(.1):
        if native.poll() is not None:
            stop.set()
            return
        emit({'type': 'heartbeat', 'stamp': {}})


for sig in (signal.SIGINT, signal.SIGTERM):
    signal.signal(sig, lambda *_: stop.set())
try:
    prefix = Path(os.environ['CONDA_PREFIX'])
    versions = describe(prefix)
    if versions['runtime_lock_sha256'] != spec['runtime_lock_sha256']:
        raise ValueError('selected native payload differs from locked Harmonic closure')
    versions.update({'native_sha256': hashlib.sha256(Path(sys.argv[2]).read_bytes()).hexdigest(),
                     'partition': os.environ['GZ_PARTITION'], 'world': sys.argv[4],
                     'frame_transport': 'shared-memory-v1;3-slots;BGRA8;sRGB;opaque'})
    native = subprocess.Popen([sys.argv[2], *sys.argv[3:], str(identity['run']['generation'])],
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    threading.Thread(target=read_native, daemon=True).start()
    # Hello establishes protocol compatibility; native readiness is separately observed by requests.
    emit({'type': 'hello', 'major': 1, 'minor': 0, 'role': 'scene', 'identity': identity,
          'operations': ['frame', 'release', 'camera', 'scene'], 'dependencies': versions})
    threading.Thread(target=read_commands, daemon=True).start()
    threading.Thread(target=health, daemon=True).start()
    ready = responses.get(timeout=10)
    if ready.get('kind') != 'ready':
        raise ValueError(f'native scene initialization failed: {ready}')
    while not stop.is_set():
        try:
            request = commands.get(timeout=.05)
        except queue.Empty:
            continue
        if request.get('identity') != identity or request.get('type') != 'request':
            raise ValueError('stale or unsupported scene request')
        emit({'type': 'ack', 'request_id': request['request_id'], 'stamp': {}})
        native.stdin.write(json.dumps({'operation': request['operation'], 'arguments': request['arguments']})+'\n')
        native.stdin.flush()
        try:
            response = responses.get(timeout=request['timeout_ms']/1000)
        except queue.Empty:
            response = {'error': 'native scene response timed out'}
            stop.set()
        emit({'type': 'complete', 'request_id': request['request_id'], 'stamp': {},
              'outcome': 'failure' if 'error' in response else 'success', 'detail': response})
finally:
    stop.set()
    if native is not None:
        if native.poll() is None:
            native.send_signal(signal.SIGINT)
        diagnostic({'native_exit': native.wait()})
