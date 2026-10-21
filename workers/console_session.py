"""Attach the user's login shell to a terminal replica under the shared
descendant-cleanup authority (#100, ADR 0004).

The window owns the terminal primary. This launcher opens the replica named
by its last argument, becomes a session leader, makes the replica the
controlling terminal and runs the selected shell on it. A hangup from the
supervisor's graceful stop is forwarded to the shell as SIGHUP, an interrupt
as SIGINT. The shell's exit status is recorded in `exit.json`."""
import fcntl
import json
import os
import signal
import subprocess
import sys
import termios
import time
from pathlib import Path

directory = Path(sys.argv[1])
replica = sys.argv[2]
context = json.loads((directory / 'context.json').read_text())
command = json.loads(os.environ.pop('ROSM_CONSOLE_COMMAND'))
identity = context['identity']
started = time.monotonic_ns()
def emit(value):
    print(json.dumps(value), flush=True)
emit({'type': 'hello', 'major': 1, 'minor': 0,
      'role': 'console_session', 'identity': identity, 'operations': ['console'],
      'dependencies': {'runtime_lock_sha256': context['runtime_lock_sha256']}})
environment = dict(command['environment'])
# Preserve the guardian's private ownership marker across the selected environment.
# Never include it in persisted command/context metadata.
if token := os.environ.get('ROSM_OWNERSHIP_TOKEN'):
    environment['ROSM_OWNERSHIP_TOKEN'] = token
tty = os.open(replica, os.O_RDWR | os.O_NOCTTY)
def controlling_terminal():
    # Runs in the child after setsid (start_new_session) and after the
    # standard descriptors point at the replica.
    fcntl.ioctl(0, termios.TIOCSCTTY, 0)
child = subprocess.Popen([command['executable'], *command['args']], cwd=command['cwd'],
                         env=environment, stdin=tty, stdout=tty, stderr=tty,
                         start_new_session=True, preexec_fn=controlling_terminal)
os.close(tty)
(directory / 'program.json').write_text(json.dumps({'pid': child.pid}))
finished = False
stopping = False
def forward(number):
    def handler(_signal, _frame):
        global stopping
        stopping = True
        if child.poll() is None:
            child.send_signal(number)
    return handler
signal.signal(signal.SIGHUP, forward(signal.SIGHUP))
signal.signal(signal.SIGINT, forward(signal.SIGINT))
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
          'origin': 'console_session', 'observed_ns': time.monotonic_ns() - started,
          'simulation_ns': None}})
    time.sleep(0.2)
