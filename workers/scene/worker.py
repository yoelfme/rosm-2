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

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'harmonic'))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'bridge'))
from payload import describe
from common import Protocol

spec = json.loads(Path(sys.argv[1]).read_text())
identity = spec['identity']
responses = queue.Queue(maxsize=4)
native = None
protocol = None


def diagnostic(value):
    print(json.dumps(value, separators=(',', ':')), file=sys.stderr, flush=True)


def read_native():
    try:
        while not protocol.stopped.is_set():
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
    protocol.stopped.set()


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
    # Hello establishes protocol compatibility; native readiness is separately observed by requests.
    protocol = Protocol(spec, 'scene', versions, ['frame', 'release', 'camera', 'scene', 'overlay'])
    threading.Thread(target=read_native, daemon=True).start()
    try:
        ready = responses.get(timeout=10)
    except queue.Empty:
        ready = 'no ready line within 10 s'
    if not isinstance(ready, dict) or ready.get('kind') != 'ready':
        raise ValueError(f'native scene initialization failed: {ready}')
    while not protocol.stopped.is_set():
        if native.poll() is not None:
            break
        try:
            request = protocol.commands.get(timeout=.05)
        except queue.Empty:
            continue
        arguments = protocol.accept(request)
        native.stdin.write(json.dumps({'operation': request['operation'], 'arguments': arguments})+'\n')
        native.stdin.flush()
        try:
            response = responses.get(timeout=request['timeout_ms']/1000)
        except queue.Empty:
            response = {'error': 'native scene response timed out'}
            protocol.stopped.set()
        if not isinstance(response, dict):
            response = {'error': f'native scene response is not an object: {response!r}'}
        protocol.emit({'type': 'complete', 'request_id': request['request_id'], 'stamp': {},
                       'outcome': 'failure' if 'error' in response else 'success', 'detail': response})
finally:
    if protocol is not None:
        protocol.stopped.set()
    if native is not None:
        if native.poll() is None:
            native.send_signal(signal.SIGINT)
        diagnostic({'native_exit': native.wait()})
