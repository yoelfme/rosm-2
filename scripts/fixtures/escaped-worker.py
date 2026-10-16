"""Owner-loss probe: real detached descendants; never imports ROS or Gazebo."""
import json, os, signal, subprocess, sys, threading, time
from pathlib import Path


def record(path, value):
    with Path(path).open('a') as stream:
        stream.write(json.dumps({'monotonic_ns': time.clock_gettime_ns(time.CLOCK_MONOTONIC), **value})+'\n')
        stream.flush()

if sys.argv[1] == '--helper':
    path = Path(sys.argv[2])
    for sig in (signal.SIGINT, signal.SIGTERM):
        signal.signal(sig, lambda number, _frame: record(path.with_suffix('.signals'), {'pid': os.getpid(), 'signal': number}))
    path.write_text(json.dumps({'pid': os.getpid(), 'ppid': os.getppid(), 'group': os.getpgrp(), 'session': os.getsid(0)}))
    while True: time.sleep(.05)

if sys.argv[1] == '--detach':
    subprocess.Popen([sys.executable, __file__, '--helper', sys.argv[2]], start_new_session=True,
                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    sys.exit(0)

spec = json.loads(Path(sys.argv[1]).read_text())
directory = Path(os.environ['FIXTURE_DIRECTORY'])
subprocess.run([sys.executable, __file__, '--detach', str(directory/'helper.json')], check=True)
pending = None
def on_signal(number, _frame):
    record(directory/'worker.signals', {'pid': os.getpid(), 'signal': number})
    if pending:
        late={'type':'complete','request_id':pending,'stamp':stamp(),'outcome':'success','detail':'must not become current after owner loss'}
        (directory/'late-observation.json').write_text(json.dumps(late))
        try: os.write(sys.stdout.fileno(), (json.dumps(late)+'\n').encode())
        except BrokenPipeError: pass
for sig in (signal.SIGINT, signal.SIGTERM): signal.signal(sig, on_signal)
(directory/'worker.json').write_text(json.dumps({'pid': os.getpid(), 'group': os.getpgrp(), 'session': os.getsid(0)}))
lock = threading.Lock()
def emit(message):
    with lock: print(json.dumps(message), flush=True)
def stamp():
    return {'identity': spec['identity'], 'origin': spec['role'], 'observed_ns': time.clock_gettime_ns(time.CLOCK_MONOTONIC), 'simulation_ns': None}
if os.environ.get('FIXTURE_PHASE') == 'startup': time.sleep(30)
emit({'type': 'hello', 'major': 1, 'minor': 0, 'role': spec['role'], 'identity': spec['identity'],
      'operations': ['reset_probe', 'echo'], 'dependencies': {'runtime_lock_sha256': spec['runtime_lock_sha256']}})
def heartbeat():
    while True:
        time.sleep(.1)
        emit({'type': 'heartbeat', 'stamp': stamp()})
threading.Thread(target=heartbeat, daemon=True).start()
for line in sys.stdin:
    command = json.loads(line)
    if command['type'] == 'request':
        pending=command['request_id']
        emit({'type': 'ack', 'request_id': command['request_id'], 'stamp': stamp()})
        if command['operation'] == 'echo':
            emit({'type': 'complete', 'request_id': command['request_id'], 'stamp': stamp(), 'outcome': 'success', 'detail': 'still running'})
# Deliberately survive pipe closure, forcing cleanup independently of protocol cooperation.
while True: time.sleep(.05)
