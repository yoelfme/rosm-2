"""Test-only delivery fault: replay original real frames after generation changes."""
import json
from pathlib import Path
import signal
import subprocess
import sys

child=subprocess.Popen(sys.argv[2:],stdout=subprocess.PIPE,text=True)
stopping=False

def stop(*_):
    global stopping
    if not stopping:
        stopping=True
        if child.poll() is None: child.send_signal(signal.SIGINT)
for sig in [signal.SIGINT,signal.SIGTERM]: signal.signal(sig,stop)
old=[]
with Path(sys.argv[1]).open('x') as raw:
    for line in child.stdout:
        raw.write(line);raw.flush()
        message=json.loads(line)
        if message['type']=='heartbeat' and message['stamp']['identity']['run']['generation']==1 and message['stamp']['simulation_ns'] is not None:
            if old and json.loads(old[0])['type']=='heartbeat': old[0]=line
            else: old.insert(0,line)
        if message['type']=='complete' and message['request_id']=='1': old.append(line)
        if message['type']=='ack' and message['request_id']=='4':
            # Preserve identity, clocks and response bytes; only delivery is delayed.
            for cached in old: print(cached,end="",flush=True)
        print(line,end='',flush=True)
raise SystemExit(child.wait())
