"""Actual pipe writer for diagnostic recovery; not a ROS/simulation provider."""
import json, os, signal, sys, threading, time
from pathlib import Path

spec = json.loads(Path(sys.argv[1]).read_text())
identity = spec['identity']
assert sys.argv == spec['args'], 'private argv was altered'
assert all(os.environ.get(k) == v for k, v in spec['environment'].items()), 'private environment was altered'
lock = threading.Lock()
def emit(value):
    with lock:
        os.write(1, (json.dumps(value) + '\n').encode())
def stop(*_):
    os.write(2, b'original final stderr without newline\xff')
    os._exit(0)
signal.signal(signal.SIGINT, stop)
signal.signal(signal.SIGTERM, stop)
os.write(2, b'original stderr first\r\nsecond\x00\xff\n')
emit({'type':'hello','major':1,'minor':0,'role':spec['role'],'identity':identity,
      'operations':['hold'],'dependencies':{'runtime_lock_sha256':spec['runtime_lock_sha256']}})
def heartbeat():
    while True:
        time.sleep(.1)
        emit({'type':'heartbeat','stamp':{'identity':identity,'origin':spec['role'],'observed_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC),'simulation_ns':None}})
threading.Thread(target=heartbeat, daemon=True).start()
if os.environ.get('DIAGNOSTIC_MODE') == 'overflow':
    data=b'overflow-original-'*200000
    while data:
        data=data[os.write(2,data):]
for line in sys.stdin:
    command = json.loads(line)
    if command['type'] == 'request':
        emit({'type':'ack','request_id':command['request_id'],'stamp':{'identity':identity,'origin':spec['role'],'observed_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC),'simulation_ns':None}})
stop()
