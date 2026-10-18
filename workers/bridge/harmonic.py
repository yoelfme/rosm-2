#!/usr/bin/env python3
"""Gazebo-side typed adapter. No ROS imports or unsupervised process authority."""
import hashlib
import json
from pathlib import Path
import queue
import signal
import subprocess
import sys
import threading

source=json.loads(Path(sys.argv[1]).read_text())
config=source['config'];root=Path(config['repository'])
sys.path.insert(0,str(Path(__file__).resolve().parent))
sys.path.insert(0,str(root/'workers/harmonic'))
from common import Protocol
from payload import describe
versions=describe(Path(config['harmonic_prefix']))
versions.update({'native_sha256':hashlib.sha256(Path(config['native']).read_bytes()).hexdigest(),
                 'bridge_schema':'1;SI;clock,pose,imu,twist','partition':config['partition']})
protocol=Protocol(source,'bridge_harmonic',versions)
native=None
responses=queue.Queue(maxsize=4)

def read_native():
    try:
        while not protocol.stopped.is_set():
            line=native.stdout.readline(65537)
            if not line:break
            if len(line)>65536 or not line.endswith('\n'):raise ValueError('oversized native bridge metadata')
            responses.put_nowait(json.loads(line))
    except Exception as error:
        print(json.dumps({'native_reader_error':repr(error)}),file=sys.stderr,flush=True)
    try:responses.put_nowait({'error':'native bridge channel ended'})
    except queue.Full:pass

try:
    native=subprocess.Popen([config['native'],sys.argv[1]],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    threading.Thread(target=read_native,daemon=True).start()
    ready=responses.get(timeout=2)
    if not ready.get('ready'):raise RuntimeError(ready)
    while not protocol.stopped.is_set():
        try:request=protocol.commands.get(timeout=.01)
        except queue.Empty:continue
        incoming=protocol.exchange(request)
        for packet in incoming:protocol.validate(packet,('twist',))
        native.stdin.write(json.dumps({'packets':incoming},separators=(',',':'))+'\n');native.stdin.flush()
        result=responses.get(timeout=1.5)
        if 'error' in result:
            protocol.emit({'type':'complete','request_id':request['request_id'],'stamp':{},'outcome':'failure','detail':{'state':'unknown','error':result['error']}})
            # Keep the failed adapter alive until its owner consumes the failure
            # and closes the lease; process-exit polling must not race this detail.
            protocol.stopped.wait()
            break
        result['packets']=[protocol.packet(packet) for packet in result['packets']]
        protocol.complete(request,result)
finally:
    protocol.stopped.set()
    if native:
        # EOF is the single graceful launcher attempt; supervisor owns escalation.
        if native.stdin: native.stdin.close()
        print(json.dumps({'native_exit':native.wait()}),file=sys.stderr,flush=True)
