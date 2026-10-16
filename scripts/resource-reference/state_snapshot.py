"""Read one complete matching ECS observation across atomic-file replacements."""
import json
import time

def wait_snapshot(path,predicate,poll,label,timeout=40):
 deadline=time.monotonic()+timeout
 while time.monotonic()<deadline:
  try:state=json.loads(path.read_text())
  except (FileNotFoundError,json.JSONDecodeError):state=None
  if state is not None and predicate(state):return state
  if poll() is not None:raise RuntimeError('engine exited while '+label)
  time.sleep(.05)
 raise RuntimeError('timeout '+label)
