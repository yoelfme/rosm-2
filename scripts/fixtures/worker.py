"""Real process/protocol fixture, deliberately not a ROS or simulation provider."""
import json, os, signal, subprocess, sys, threading, time
from pathlib import Path

spec = json.loads(Path(sys.argv[1]).read_text())
mode = os.environ.get('FIXTURE_MODE', 'normal')
identity = spec['identity']
lock = threading.Lock()
started = time.monotonic_ns()
def emit(message):
    with lock:
        if 'stamp' in message:
            message['stamp']['observed_ns'] = time.monotonic_ns() - started
        print(json.dumps(message), flush=True)
def stamp(identity_override=None):
    return {'identity': identity_override or identity, 'origin': spec['role'], 'observed_ns': 0, 'simulation_ns': None}

helper = subprocess.Popen([sys.executable, '-c', 'import signal,time; signal.signal(signal.SIGINT,signal.SIG_IGN); signal.signal(signal.SIGTERM,signal.SIG_IGN); time.sleep(120)'], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
pid_path = Path(os.environ['FIXTURE_PIDS'])
pid_path.with_suffix('.tmp').write_text(json.dumps({'worker': os.getpid(), 'helper': helper.pid, 'group': os.getpgrp()}))
pid_path.with_suffix('.tmp').replace(pid_path)
def stop(*_):
    helper.kill()
    helper.wait()
    print('fixture original stderr: graceful stop', file=sys.stderr, flush=True)
    os._exit(0)
for sig in (signal.SIGINT, signal.SIGTERM):
    signal.signal(sig, signal.SIG_IGN if mode == 'stubborn' else stop)
print('fixture original stderr: started', file=sys.stderr, flush=True)
if mode == 'startup': time.sleep(30)
if mode == 'oversize':
    print('x' * 70000, flush=True)
    time.sleep(30)
if mode == 'malformed':
    print('{broken json', flush=True)
    time.sleep(30)
emit({'type':'hello', 'major': 99 if mode == 'bad_major' else 1, 'minor':0,
      'role':spec['role'], 'identity':identity,
      'operations':[] if mode == 'missing_capability' else ['echo','hold','reset_probe','stale_then_echo'],
      'dependencies':{'python':sys.version.split()[0], 'runtime_lock_sha256':'0'*64 if mode == 'bad_lock' else spec['runtime_lock_sha256']}})
def heartbeat():
    while True:
        time.sleep(.1)
        if mode != 'no_heartbeat': emit({'type':'heartbeat','stamp':stamp()})
threading.Thread(target=heartbeat,daemon=True).start()
for line in sys.stdin:
    command = json.loads(line)
    if command['type'] != 'request': continue
    rid = command['request_id']
    emit({'type':'ack','request_id':rid,'stamp':stamp()})
    if command['operation'] in ('hold','reset_probe'): continue
    if command['operation'] == 'stale_then_echo':
        old = json.loads(json.dumps(identity))
        if old['run']: old['run']['generation'] += 1
        else: old['context_generation'] += 1
        emit({'type':'complete','request_id':rid,'stamp':stamp(old),'outcome':'success','detail':'stale must not become current'})
    emit({'type':'complete','request_id':rid,'stamp':stamp(),'outcome':'success','detail':command['arguments']})
stop()
