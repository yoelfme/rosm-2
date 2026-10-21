"""Execute a selected command under the shared descendant-cleanup authority."""
import json
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

directory = Path(sys.argv[1])
context = json.loads((directory / 'context.json').read_text())
command = json.loads(os.environ.pop('ROSM_WORKSPACE_COMMAND'))
identity = context['identity']
started = time.monotonic_ns()
def emit(value):
    print(json.dumps(value), flush=True)
emit({'type': 'hello', 'major': 1, 'minor': 0,
      'role': 'workspace_operation', 'identity': identity, 'operations': ['execute'],
      'dependencies': {'runtime_lock_sha256': context['runtime_lock_sha256']}})
with (directory / 'stdout.log').open('xb') as out, (directory / 'stderr.log').open('xb') as err:
    environment = command['environment'] | {'ROS_LOG_DIR': str(directory / 'ros-logs')}
    # Preserve the guardian's private ownership marker across the selected environment.
    # Never include it in persisted command/context metadata.
    if token := os.environ.get('ROSM_OWNERSHIP_TOKEN'):
        environment['ROSM_OWNERSHIP_TOKEN'] = token
    child = subprocess.Popen([command['executable'], *command['args']], cwd=command['cwd'],
                             env=environment, stdout=out, stderr=err, stdin=subprocess.DEVNULL)
    (directory / 'program.json').write_text(json.dumps({'pid': child.pid}))
    finished = False
    stopping = False
    def stop(_signal, _frame):
        # The guardian interrupts the child too (#129); forwarding would double it.
        global stopping
        stopping = True
    signal.signal(signal.SIGINT, stop)
    while True:
        status = child.poll()
        if status is not None and not finished:
            temporary = directory / 'exit.pending'
            temporary.write_text(json.dumps({'returncode': status}))
            temporary.rename(directory / 'exit.json')
            finished = True
        if stopping and finished:
            break
        emit({'type': 'heartbeat', 'stamp': {'identity': identity,
              'origin': 'workspace_operation', 'observed_ns': time.monotonic_ns() - started,
              'simulation_ns': None}})
        time.sleep(0.2)
