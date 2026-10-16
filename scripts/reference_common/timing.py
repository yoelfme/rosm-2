"""Collector callback CPU observations. Nested regions overlap intentionally."""
import contextlib
import json
import threading
import time
class Costs:
 def __init__(self):self.streams={};self.lock=threading.Lock()
 @contextlib.contextmanager
 def measure(self,name):
  start=time.thread_time_ns();wall_start=time.monotonic_ns()
  try:yield
  finally:
   elapsed=time.thread_time_ns()-start
   with self.lock:
    row=self.streams.setdefault(name,{'count':0,'cpu_ns':0,'first_callback_wall_ns':wall_start});row['count']+=1;row['cpu_ns']+=elapsed;row['last_callback_wall_ns']=time.monotonic_ns()
 def wrap(self,name,callback):
  def measured(*args,**kwargs):
   with self.measure(name):return callback(*args,**kwargs)
  return measured
 def save(self,path):
  with self.lock:path.write_text(json.dumps({'clock':'Linux thread CPU via time.thread_time_ns; callback body including serialization/compression','scope':'cloud-conversion-publication is nested in native-clock; categories cannot be added as exclusive CPU cost; collector windows include startup/paused callbacks and late drain when received; final stream close excluded; per-stream first/last callback wall stamps identify actual windows','streams':self.streams},indent=2)+'\n')
