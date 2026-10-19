#!/usr/bin/env python3
"""Actual native observer protocol under labeled slow-overlay I/O and mutation.
Uses an existing validated context only as native-closure input; overlay fixture,
identity, original worker and all injected latency are retained per attempt.
"""
import argparse, hashlib, json, os, queue, shutil, subprocess, sys, threading, time
from pathlib import Path

p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--case',choices=['integrity','owner-loss'],default='integrity')
p.add_argument('--context',type=Path,required=True)
p.add_argument('--output',type=Path,required=True)
p.add_argument('--worker',type=Path,default=Path(__file__).resolve().parents[1]/'workers/ros_observer.py')
a=p.parse_args();out=a.output.resolve();out.mkdir(parents=True,exist_ok=False)
overlay=out/'overlay';overlay.mkdir()
for n in range(64): (overlay/f'{n:03}.dat').write_bytes(bytes([n])*1024)
context=json.loads(a.context.read_text());prefix=Path(context['selection']['runtime_prefix'])
context['selection']['overlays']=[str(overlay)];context['selection']['domain']=87
context['effective']['overlays']=[{'prefix':str(overlay),'files':{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in overlay.iterdir()}}]
context['effective']['domain']=87
context['identity']['context_id']='ros-'+hashlib.sha256(json.dumps(context['effective'],sort_keys=True,separators=(',',':')).encode()).hexdigest()
source=out/'context.json';source.write_text(json.dumps(context,indent=2))
candidate=out/'candidate';candidate.mkdir();shutil.copyfile(a.worker,candidate/'ros_observer.py')
helper=a.worker.with_name('overlay_integrity.py')
if helper.exists(): shutil.copyfile(helper,candidate/helper.name)
wrapper=out/'slow-overlay.py'
wrapper.write_text('''import atexit,json,runpy,sys,time\nfrom pathlib import Path\nworker,context,overlay,statistics=sys.argv[1:]\noverlay=Path(overlay);original=Path.open;reads=[]\ndef delayed(self,*args,**kwargs):\n mode=args[0] if args else kwargs.get('mode','r')\n if self.is_relative_to(overlay) and 'r' in mode:\n  reads.append(str(self.relative_to(overlay)));time.sleep(.06)\n return original(self,*args,**kwargs)\nPath.open=delayed\natexit.register(lambda:Path(statistics).write_text(json.dumps({'overlay_content_opens':reads,'injected_delay_per_open_seconds':.06})))\nsys.argv=[worker,context]\nrunpy.run_path(worker,run_name='__main__')\n''')
env={'PATH':str(prefix/'bin')+':/usr/bin:/bin','DYLD_LIBRARY_PATH':str(prefix/'lib'),'AMENT_PREFIX_PATH':str(overlay)+':'+str(prefix),'ROS_DOMAIN_ID':'87','ROS_AUTOMATIC_DISCOVERY_RANGE':'LOCALHOST','RMW_IMPLEMENTATION':'rmw_fastrtps_cpp','SKIP_DEFAULT_XML':'1','PYTHONUNBUFFERED':'1','ROS_LOG_DIR':str(out/'ros-logs')}
cmd=[str(prefix/'bin/python'),'-I','-B',str(wrapper),str(candidate/'ros_observer.py'),str(source),str(overlay),str(out/'io.json')]
(out/'provenance.json').write_text(json.dumps({'command':cmd,'source_revision':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'repository_dirty':bool(subprocess.check_output(['git','status','--porcelain'],text=True).strip()),'worker_source':str(a.worker.resolve()),'source_revision_meaning':'Acquisition checkout only; executed candidate copies/hashes identify explicit baseline replays and dirty follow-ups.','candidate_sha256':{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in candidate.iterdir()},'case':a.case,'fixture':'64 unused overlay files; explicitly injected60ms latency per content open; actual rclpy/middleware/protocol','meaning':'Tests heartbeat progress during expensive overlay verification, content-read reuse, and mtime-preserving mutation rejection; not a natural filesystem benchmark.'},indent=2))
q=queue.Queue();events=[];stderr=(out/'stderr').open('wb');proc=subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=stderr,env=env)
def consume():
 with (out/'events.jsonl').open('w') as log:
  for line in proc.stdout:
   event=json.loads(line);observed={'received_seconds':time.monotonic(),'event':event};events.append(observed);log.write(json.dumps(observed)+'\n');log.flush();q.put(observed)
threading.Thread(target=consume,daemon=True).start()
def wait(kind,rid=None,seconds=15):
 deadline=time.monotonic()+seconds
 while time.monotonic()<deadline:
  try:item=q.get(timeout=.1)
  except queue.Empty:
   if proc.poll() is not None:break
   continue
  event=item['event']
  if event['type']==kind and (rid is None or event.get('request_id')==rid):return item
 raise AssertionError(f'missing {kind}/{rid}, exit={proc.poll()}; see retained stderr/events')
def send(value):proc.stdin.write((json.dumps(value)+'\n').encode());proc.stdin.flush()
result={}
try:
 wait('hello');heartbeat_start=wait('heartbeat')['received_seconds'];request_start=time.monotonic()
 for rid in ['1','2']:
  send({'type':'request','request_id':rid,'identity':context['identity'],'operation':'graph','arguments':{},'timeout_ms':10000});reply=wait('complete',rid);assert reply['event']['outcome']=='success',reply
 request_end=time.monotonic()
 # Force expensive verification of unchanged content to exercise the background
 # gate as well as the cache. This metadata-only change is not a new context.
 for artifact in overlay.iterdir(): artifact.touch()
 if a.case=='owner-loss':
  send({'type':'request','request_id':'stop-scan','identity':context['identity'],'operation':'graph','arguments':{},'timeout_ms':10000})
  wait('ack','stop-scan');wait('heartbeat')
  closed=time.monotonic();proc.stdin.close();proc.wait(timeout=2)
  close_seconds=time.monotonic()-closed
  io=json.loads((out/'io.json').read_text())
  result={'case':a.case,'owner_loss_exit_seconds':close_seconds,'worker_exit':proc.returncode,'overlay_content_opens':len(io['overlay_content_opens'])}
  assert proc.returncode==0 and close_seconds<1.5 and len(io['overlay_content_opens'])>64,result
  result['passed']=True
  sys.exit(0)
 recheck_started=time.monotonic()
 send({'type':'request','request_id':'3','identity':context['identity'],'operation':'graph','arguments':{},'timeout_ms':10000})
 send({'type':'request','request_id':'3b','identity':context['identity'],'operation':'graph','arguments':{},'timeout_ms':10000})
 replies=[wait('complete')['event'],wait('complete')['event']]
 assert {r['request_id'] for r in replies}=={'3','3b'},replies
 assert all(r['outcome']=='success' for r in replies),replies
 recheck_seconds=time.monotonic()-recheck_started;time.sleep(.25)
 heartbeats=[x['received_seconds'] for x in events if x['event']['type']=='heartbeat' and x['received_seconds']>=heartbeat_start]
 gaps=[b-a for a,b in zip(heartbeats,heartbeats[1:])];maxgap=max(gaps,default=request_end-heartbeat_start)
 file=overlay/'000.dat';old=file.stat();file.write_bytes(b'm'*1024);os.utime(file,ns=(old.st_atime_ns,old.st_mtime_ns))
 send({'type':'request','request_id':'4','identity':context['identity'],'operation':'graph','arguments':{},'timeout_ms':10000});mutation=wait('complete','4')['event'];assert mutation['outcome']=='failure' and 'context_changed' in str(mutation['detail']),mutation
 proc.stdin.close();proc.wait(timeout=5)
 io=json.loads((out/'io.json').read_text());result={'max_heartbeat_gap_seconds':maxgap,'unchanged_request_seconds':request_end-request_start,'overlay_content_opens':len(io['overlay_content_opens']),'concurrent_graph_requests_completed':True,'mutation_rejected':True,'worker_exit':proc.returncode,'heartbeat_bound_seconds':1.0,'content_opens_bound':129,'metadata_reverification_seconds':recheck_seconds}
 assert maxgap<1.0,result
 assert len(io['overlay_content_opens'])<=129,result
 assert recheck_seconds>=3.5,result
 result['passed']=True
finally:
 if proc.poll() is None:
  proc.stdin.close()
  try:proc.wait(timeout=5)
  except subprocess.TimeoutExpired:proc.terminate();proc.wait(timeout=5)
 stderr.close();(out/'result.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result,indent=2))
