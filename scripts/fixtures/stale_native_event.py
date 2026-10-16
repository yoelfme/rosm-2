"""Fault injection: duplicate one real worker response with an old generation.

The underlying worker imports rclpy, observes the real graph, and produces every
response. This shim only changes the copied protocol stamp; it provides no ROS data.
"""
import copy
import json
import subprocess
import sys
import threading

child = subprocess.Popen(sys.argv[1:], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
def forward():
    try:
        for line in sys.stdin.buffer:
            child.stdin.write(line); child.stdin.flush()
    finally:
        child.stdin.close()
threading.Thread(target=forward, daemon=True).start()
injected = False
try:
    for line in child.stdout:
        frame = json.loads(line)
        if frame['type'] == 'complete' and not injected:
            stale = copy.deepcopy(frame)
            stale['stamp']['identity']['context_generation'] -= 1
            print(json.dumps(stale), flush=True)
            injected = True
        sys.stdout.buffer.write(line); sys.stdout.buffer.flush()
    child.wait()
except KeyboardInterrupt:
    child.wait(timeout=5)
sys.exit(child.returncode)
