"""Resource state observation seam: an unavailable file never proves removal."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest
sys.dont_write_bytecode=True
HERE=Path(__file__).resolve().parent
class Snapshot(unittest.TestCase):
 def test_waits_for_complete_absence_observation_after_unavailable_state(self):
  from state_snapshot import wait_snapshot
  with tempfile.TemporaryDirectory() as tmp:
   path=Path(tmp)/'state.json';stop=threading.Event()
   def writer():
    time.sleep(.04);path.write_text('{');time.sleep(.04)
    swap=path.with_suffix('.tmp');swap.write_text(json.dumps({'iteration':80,'entities':[]}));swap.replace(path)
   thread=threading.Thread(target=writer);thread.start()
   observed=wait_snapshot(path,lambda state:not state['entities'],lambda:None,'removal',timeout=1)
   thread.join();self.assertEqual(observed,{'iteration':80,'entities':[]})
 def test_exited_process_without_state_is_failed_not_removed(self):
  from state_snapshot import wait_snapshot
  with tempfile.TemporaryDirectory() as tmp:
   with self.assertRaisesRegex(RuntimeError,'exited'):
    wait_snapshot(Path(tmp)/'absent',lambda state:not state['entities'],lambda:0,'removal',timeout=.1)
if __name__=='__main__':unittest.main()
