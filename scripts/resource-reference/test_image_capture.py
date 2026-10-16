"""Error teardown retains complete streams and ignores already queued callbacks."""
import gzip
import json
from pathlib import Path
import tempfile
import threading
import unittest
import sys
sys.dont_write_bytecode=True
class CaptureFailure(unittest.TestCase):
 def test_exception_finalizes_received_messages_and_prevents_late_writes(self):
  from image_capture import ImageCapture
  with tempfile.TemporaryDirectory() as temp:
   root=Path(temp);native=root/'native';native.mkdir();late=[]
   class Node:
    def unsubscribe(self,topic):
     thread=threading.Thread(target=lambda: late.append(capture.write('obj',b'queued',{'camera':'obj'})))
     thread.start();thread.join();return True
   with self.assertRaisesRegex(RuntimeError,'original native failure'):
    with ImageCapture(native,Node()) as capture:
     capture.write('obj',b'one',{'camera':'obj'});capture.write('stl',b'two',{'camera':'stl'})
     raise RuntimeError('original native failure')
   counts=json.loads((root/'counts.json').read_text())
   self.assertEqual(counts,{'obj':1,'stl':1})
   self.assertEqual(late,[False,False])
   self.assertFalse(capture.write('obj',b'late',{}))
   self.assertEqual(len(gzip.open(native/'images.jsonl.gz','rt').readlines()),2)
   self.assertEqual(gzip.open(native/'obj-images.pb.gz','rb').read(),b'\x03\x00\x00\x00one')
   self.assertEqual(gzip.open(native/'stl-images.pb.gz','rb').read(),b'\x03\x00\x00\x00two')
if __name__=='__main__':unittest.main()
