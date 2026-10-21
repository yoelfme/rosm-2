"""Disposable stand-in for a UI process that owns the supervisor's control pipe."""
import json, subprocess, sys, threading
child = subprocess.Popen(sys.argv[1:], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
print(json.dumps({'type':'owner_started','supervisor_pid':child.pid}), flush=True)
def commands():
    try:
        for line in sys.stdin.buffer:
            child.stdin.write(line)
            child.stdin.flush()
    except BrokenPipeError:
        pass
    finally:
        child.stdin.close()
threading.Thread(target=commands,daemon=True).start()
for line in child.stdout:
    sys.stdout.buffer.write(line)
    sys.stdout.buffer.flush()
sys.exit(child.wait())
