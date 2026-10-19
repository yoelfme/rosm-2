"""Real owned children born while the guardian inventories the KILL boundary."""
import json, os, signal, sys, threading, time
from pathlib import Path
spec = json.loads(Path(sys.argv[1]).read_text())
signal.signal(signal.SIGINT, signal.SIG_IGN)

def term(*_):

    def late_births():
        time.sleep(1.95)
        for _ in range(100):
            child = os.fork()
            if child == 0:
                os.setsid()
                os.execv(sys.executable, [sys.executable, '-c', 'import signal,time;signal.signal(signal.SIGINT,signal.SIG_IGN);signal.signal(signal.SIGTERM,signal.SIG_IGN);time.sleep(120)'])
            time.sleep(0.002)
    threading.Thread(target=late_births, daemon=True).start()
signal.signal(signal.SIGTERM, term)
lock = threading.Lock()

def emit(message):
    with lock:
        print(json.dumps(message), flush=True)
emit({'type': 'hello', 'major': 1, 'minor': 0, 'identity': spec['identity'], 'role': spec['role'], 'operations': ['echo'], 'dependencies': {'runtime_lock_sha256': spec['runtime_lock_sha256']}})
while True:
    emit({'type': 'heartbeat', 'stamp': {'identity': spec['identity'], 'origin': spec['role'], 'observed_ns': time.monotonic_ns(), 'simulation_ns': None}})
    time.sleep(0.1)
