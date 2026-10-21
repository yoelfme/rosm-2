#!/usr/bin/env python3
"""Pinned container entrypoint; complete native messages, no candidate code."""
import gzip
import hashlib
import importlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
sys.dont_write_bytecode=True
from reference_common.timing import Costs
import threading
import time
from google.protobuf.json_format import MessageToDict
from google.protobuf.text_format import Parse
from gz.msgs10.stringmsg_pb2 import StringMsg
from gz.transport13 import Node
from gz.msgs10.world_control_pb2 import WorldControl
from gz.msgs10.boolean_pb2 import Boolean
ROOT=Path('/evidence');os.chdir(ROOT);costs=Costs()
def save(name,data):(ROOT/name).write_text(json.dumps(data,indent=2)+'\n')
commands=[];exits=[]
def run(argv,log,timeout=120):
 commands.append({'argv':argv,'start_monotonic_ns':time.monotonic_ns()});save('commands-container.json',commands)
 with open(log,'wb') as stream:
  result=subprocess.run(argv,stdout=stream,stderr=subprocess.STDOUT,timeout=timeout)
 exits.append({'argv':argv,'status':result.returncode,'finish_monotonic_ns':time.monotonic_ns()});save('exits-container.json',exits);result.check_returncode()
try:
 save('host-container.json',{'os':platform.platform(),'arch':platform.machine(),'cpu':Path('/proc/cpuinfo').read_text(),'clock':time.get_clock_info('monotonic').__dict__,'environment':{k:v for k,v in os.environ.items() if k.startswith(('GZ_','ROS_','LIBGL_','GALLIUM_','CMAKE_','LD_LIBRARY_PATH','PATH'))}})
 run(['dpkg-query','-W','-f=${Package}\t${Version}\t${Architecture}\n'],'packages.lock.tsv')
 run(['cmake','-S','/source','-B','/tmp/wheeled-build','-DCMAKE_BUILD_TYPE=Release'],'configure.log')
 run(['cmake','--build','/tmp/wheeled-build','--parallel','2'],'build.log')
 shutil.copyfile('/tmp/wheeled-build/libwheeled-observer.so','observer.so')
 req=json.loads(Path('request.json').read_text());node=Node();lock=threading.Lock();counts={};callbacks=[];streams={}
 types={'/planar':('laserscan','LaserScan'),'/multi':('laserscan','LaserScan'),'/multi/points':('pointcloud_packed','PointCloudPacked'),'/imu':('imu','IMU'),'/odom':('odometry','Odometry'),'/joint':('model','Model'),'/tf':('pose_v','Pose_V'),'/world/wheeled/clock':('clock','Clock')}
 for link in ['chassis','left','right','support']:types['/contact/'+link]=('contacts','Contacts')
 for topic,(module,classname) in types.items():
  cls=getattr(importlib.import_module('gz.msgs10.'+module+'_pb2'),classname)
  stream=gzip.open(topic.strip('/').replace('/','-')+'.jsonl.gz','wt',compresslevel=6);streams[topic]=stream;counts[topic]=0
  def callback(msg,topic=topic,stream=stream):
   wall=time.monotonic_ns();data=MessageToDict(msg,preserving_proto_field_name=True,including_default_value_fields=True)
   with lock:
    counts[topic]+=1;stream.write(json.dumps({'topic':topic,'sequence':counts[topic],'wall_monotonic_ns':wall,'message':data},separators=(',',':'),allow_nan=False)+'\n')
  callback=costs.wrap(topic,callback)
  callbacks.append(callback)
  if not node.subscribe(cls,topic,callback):raise RuntimeError('subscribe failed '+topic)
 argv=['gz','sim','-s','--headless-rendering','--seed',str(req['seed']),'-v','4','--iterations',str(req['iterations']),'/evidence/world.sdf']
 commands.append({'argv':argv,'start_monotonic_ns':time.monotonic_ns()});save('commands-container.json',commands)
 with open('engine.log','wb') as log:
  process=subprocess.Popen(argv,stdout=log,stderr=subprocess.STDOUT)
  save('process.json',{'pid':process.pid,'argv':argv,'pid_namespace':'task-owned Docker reference'})
  try:
   deadline=time.monotonic()+45
   while '/world/wheeled/control' not in node.service_list():
    if process.poll() is not None:raise RuntimeError('engine exited before readiness')
    if time.monotonic()>deadline:raise RuntimeError('control readiness timeout')
    time.sleep(.1)
   sdf_call=subprocess.run(['gz','service','-s','/world/wheeled/generate_world_sdf','--reqtype','gz.msgs.SdfGeneratorConfig','--reptype','gz.msgs.StringMsg','--timeout','5000','--req',''],capture_output=True,text=True,timeout=10)
   Path('sdf-request.txt').write_text(sdf_call.stdout+sdf_call.stderr)
   expanded=Parse(sdf_call.stdout,StringMsg())
   if sdf_call.returncode or not expanded.data:raise RuntimeError('effective SDF unavailable')
   Path('effective.sdf').write_text(expanded.data)
   time.sleep(2) # declared transport connection warmup while simulation remains paused
   control=subprocess.run(['gz','service','-s','/world/wheeled/control','--reqtype','gz.msgs.WorldControl','--reptype','gz.msgs.Boolean','--timeout','5000','--req','pause: false'],capture_output=True,text=True,timeout=10)
   save('control.json',{'argv':control.args,'status':control.returncode,'stdout':control.stdout,'stderr':control.stderr,'receipt_monotonic_ns':time.monotonic_ns()})
   if control.returncode or 'data: true' not in control.stdout:raise RuntimeError('unpause rejected')
   status=process.wait(timeout=req.get('engine_wall_timeout_s',420))
  finally:
   if process.poll() is None:
    process.terminate()
    try:process.wait(timeout=5)
    except subprocess.TimeoutExpired:process.kill();process.wait()
   exits.append({'argv':argv,'status':process.returncode,'finish_monotonic_ns':time.monotonic_ns()});save('exits-container.json',exits)
 time.sleep(.5)
 for topic in types:node.unsubscribe(topic)
 with lock:
  for stream in streams.values():stream.close()
 costs.save(ROOT/'collector-cost.json')
 save('counts.json',counts)
 libraries={}
 for line in Path('loaded-maps.txt').read_text().splitlines():
  path=Path(line.split()[-1])
  if path.is_absolute() and path.is_file():libraries[str(path)]=hashlib.sha256(path.read_bytes()).hexdigest()
 save('loaded-libraries.json',libraries)
 save('capture-result.json',{'status':'completed' if status==0 else 'failed','engine_exit':status})
 if status:sys.exit(1)
except Exception as e:
 save('capture-result.json',{'status':'failed','reason':str(e)})
 raise
