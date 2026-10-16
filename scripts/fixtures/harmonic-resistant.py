#!/usr/bin/env python3
"""Native-boundary shutdown fixture: a real child resisting INT and TERM."""
import json
import os
import signal
import time

log = open(os.environ['ROSM_SHUTDOWN_RECEIPTS'], 'x', buffering=1)


def record(kind, **values):
    log.write(json.dumps({'kind': kind, 'pid': os.getpid(),
                          'monotonic_ns': time.monotonic_ns(), **values})+'\n')
    log.flush()


for sig in (signal.SIGINT, signal.SIGTERM):
    signal.signal(sig, lambda received, _: record('signal', signal=received))
record('ready')
# This declares the injected boundary, never actual Gazebo headers or clocks.
print(json.dumps({'kind': 'ready', 'transport': 'shutdown-fault-fixture',
                  'msgs': 'shutdown-fault-fixture'}), flush=True)
while True:
    time.sleep(.05)
