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
import time

source=json.loads(Path(sys.argv[1]).read_text())
config=source['config'];root=Path(config['repository'])
sys.path.insert(0,str(Path(__file__).resolve().parent))
sys.path.insert(0,str(root/'workers/harmonic'))
from common import Protocol,MAX_LINE,COMMAND_KINDS
from payload import describe
versions=describe(Path(config['harmonic_prefix']))
versions.update({'native_sha256':hashlib.sha256(Path(config['native']).read_bytes()).hexdigest(),
                 'bridge_schema':'1;SI;clock,pose,imu,twist,odometry,tf,joint_state,laser_scan,image,twist_stamped,camera_info,point_cloud2,int32,string,nav_sat_fix,int32_to_ros','partition':config['partition']})
protocol=Protocol(config,'bridge_harmonic',versions)
native=None
native_initialized=False
responses=queue.Queue(maxsize=4)

def read_native():
    try:
        while not protocol.stopped.is_set():
            line=native.stdout.readline(MAX_LINE+1)
            if not line:break
            if len(line)>MAX_LINE or not line.endswith('\n'):raise ValueError('oversized native bridge metadata')
            responses.put_nowait(json.loads(line))
    except Exception as error:
        print(json.dumps({'native_reader_error':repr(error)}),file=sys.stderr,flush=True)
    try:responses.put_nowait({'error':'native bridge channel ended'})
    except queue.Full:pass

try:
    if protocol.stopped.is_set():sys.exit(0)
    native=subprocess.Popen([config['native'],sys.argv[1]],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    threading.Thread(target=read_native,daemon=True).start()
    # Initialization may load the entire selected native closure. Keep this
    # distinct from live exchange (1.5s) and the owner's first exchange (10s).
    native_deadline=time.monotonic()+8
    while True:
        if protocol.stopped.is_set():sys.exit(0)
        if native.poll() is not None:raise RuntimeError('native bridge exited during initialization')
        if time.monotonic()>=native_deadline:raise TimeoutError('native bridge initialization deadline exceeded')
        try:
            ready=responses.get(timeout=.05)
            break
        except queue.Empty:pass
    if protocol.stopped.is_set():sys.exit(0)
    if not ready.get('ready'):raise RuntimeError(ready)
    native_initialized=True
    while not protocol.stopped.is_set():
        try:request=protocol.commands.get(timeout=.01)
        except queue.Empty:continue
        incoming=protocol.exchange(request)
        for packet in incoming:protocol.validate(packet,(*COMMAND_KINDS,'bulk_release'))
        native.stdin.write(json.dumps({'packets':incoming},separators=(',',':'))+'\n');native.stdin.flush()
        try:result=responses.get(timeout=1.5)
        except queue.Empty:result={'error':'native bridge response timed out'}
        if 'error' in result:
            protocol.emit({'type':'complete','request_id':request['request_id'],'stamp':{},'outcome':'failure','detail':{'state':'unknown','error':result['error'],**({'mapping':result['mapping']} if 'mapping' in result else {})}})
            # Keep the failed adapter alive until its owner consumes the failure
            # and closes the lease; process-exit polling must not race this detail.
            protocol.stopped.wait()
            break
        result['packets']=[protocol.packet(packet) for packet in result['packets']]
        protocol.complete(request,result)
finally:
    protocol.stopped.set()
    if native:
        # During loading the child cannot read EOF yet. INT is the single
        # graceful attempt then; initialized children receive EOF. The shared
        # guardian/reaper remains the only TERM/KILL escalation authority.
        if not native_initialized and native.poll() is None:native.send_signal(signal.SIGINT)
        if native.stdin: native.stdin.close()
        print(json.dumps({'native_exit':native.wait()}),file=sys.stderr,flush=True)
