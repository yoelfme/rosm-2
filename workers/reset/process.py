"""Supervise an ordinary selected ROS command without replacing its API."""
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import time

config = json.loads(sys.argv[1])
identity = config['identity']
role = config['role']
started = time.monotonic_ns()
stopping = False
interrupt_sent = False
child = None

def stamp():
    return {'identity':identity,'origin':role,'observed_ns':time.monotonic_ns()-started,'simulation_ns':None}

def emit(message):
    print(json.dumps(message),flush=True)

def stop(number=None, _frame=None):
    global stopping, interrupt_sent
    if not stopping:
        stopping = True
        if number is not None:
            # The guardian interrupts every owned process itself (#129).
            interrupt_sent = True
        elif child and child.poll() is None:
            try:
                child.send_signal(signal.SIGINT)
                interrupt_sent = True
            except ProcessLookupError:
                pass

for sig in (signal.SIGINT,signal.SIGTERM): signal.signal(sig,stop)
child = subprocess.Popen(config['command'],stdin=subprocess.DEVNULL,stdout=sys.stderr,stderr=sys.stderr)
print(json.dumps({'child_pid':child.pid,'role':role}),file=sys.stderr,flush=True)
emit({'type':'hello','major':1,'minor':0,'role':role,'identity':identity,'operations':['status'],
      'dependencies':{'runtime_lock_sha256':config['runtime_lock_sha256'],'python':sys.version.split()[0],
                      'python_executable':sys.executable}})
pending = b''
record = None
closed = False
while True:
    code = child.poll()
    if code is not None and record is None:
        record = {'child_pid':child.pid,'exit_code':code,'graceful_requested':interrupt_sent,
                  'observed_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC)}
        record['outcome'] = ('completed' if code == 0 else
                             'interrupted' if interrupt_sent and code in (-signal.SIGINT, 128+signal.SIGINT) else 'failed')
        if code == 0 and config.get('bag'):
            inspected = subprocess.run([sys.executable, '-I', '-B', str(Path(__file__).with_name('inspect_bag.py')), config['bag']], capture_output=True, text=True)
            record['inspection_exit_code'] = inspected.returncode
            record['inspection_stderr'] = inspected.stderr
            if inspected.returncode == 0:
                record['bag'] = json.loads(inspected.stdout)
            else:
                record['inspection_stdout'] = inspected.stdout
        destination = Path(config['exit_record'])
        temporary = destination.with_suffix('.tmp')
        temporary.write_text(json.dumps(record,indent=2)+'\n')
        temporary.replace(destination)
        print(json.dumps(record),file=sys.stderr,flush=True)
        # The selected program's outcome is status, not a lost protocol worker.
        # Keep this independent lease alive until the coordinator acknowledges it.
        if role != 'program':
            break
    if record is not None and stopping:
        break
    emit({'type':'heartbeat','stamp':stamp()})
    if closed:
        # A closed input is always readable: wait instead of selecting on it.
        time.sleep(.1)
    elif select.select([0],[],[],.1)[0]:
        data=os.read(0,4096)
        if not data: closed=True;stop();continue
        pending+=data
        if len(pending)>65536: raise RuntimeError('oversized process control')
        while b'\n' in pending:
            line,pending=pending.split(b'\n',1)
            request=json.loads(line)
            if request.get('type')=='stop': stop();continue
            if request.get('type')!='request' or request.get('identity')!=identity or request.get('operation')!='status':
                raise ValueError('stale identity or unsupported process request')
            emit({'type':'ack','request_id':request['request_id'],'stamp':stamp()})
            emit({'type':'complete','request_id':request['request_id'],'stamp':stamp(),'outcome':'success',
                  'detail':{'pid':child.pid,'running':child.poll() is None,'exit':record}})
raise SystemExit(0 if role == 'program' or (stopping and code == 0) else 1)
