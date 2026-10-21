"""Finalize received image evidence on success or failure; reject late callbacks."""
import gzip
import json
import struct
import threading
class ImageCapture:
 def __init__(self,native,node):
  self.native=native;self.node=node;self.lock=threading.Lock();self.closed=False
  self.counts={'obj':0,'stl':0}
  self.streams={name:gzip.open(native/(name+'-images.pb.gz'),'wb',compresslevel=6) for name in self.counts}
  self.metadata=gzip.open(native/'images.jsonl.gz','wt')
 def __enter__(self):return self
 def write(self,name,blob,entry):
  with self.lock:
   if self.closed:return False
   self.counts[name]+=1;entry=dict(entry,sequence=self.counts[name])
   self.streams[name].write(struct.pack('<I',len(blob))+blob)
   self.metadata.write(json.dumps(entry,separators=(',',':'))+'\n')
   return True
 def __exit__(self,typ,value,traceback):
  # Lock orders an in-flight write before closure. Queued callbacks become no-ops
  # before unsubscribe, whose transport-specific callback-drain behavior is unknown.
  with self.lock:self.closed=True
  errors=[]
  for name in self.counts:
   try:self.node.unsubscribe('/resource/'+name)
   except Exception as error:errors.append(str(error))
  with self.lock:
   for stream in [*self.streams.values(),self.metadata]:
    try:stream.close()
    except Exception as error:errors.append(str(error))
   (self.native.parent/'counts.json').write_text(json.dumps(self.counts,indent=2)+'\n')
   (self.native.parent/'image-finalization.json').write_text(json.dumps({'received_counts':self.counts,'streams_closed':not errors,'errors':errors,'original_failure':None if value is None else str(value)},indent=2)+'\n')
  if errors and value is None:raise RuntimeError('image finalization: '+'; '.join(errors))
  return False
