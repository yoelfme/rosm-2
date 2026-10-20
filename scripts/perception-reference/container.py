#!/usr/bin/env python3
"""Pinned upstream capture; full native arrays plus observed ROS cloud/TF wire data."""
import gzip
import hashlib
import importlib
import json
import math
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
import numpy as np
from google.protobuf.json_format import MessageToDict
from google.protobuf.text_format import Parse
from gz.msgs10.stringmsg_pb2 import StringMsg
from gz.transport13 import Node
import rclpy
from rclpy.qos import QoSProfile, ReliabilityPolicy, DurabilityPolicy
from rclpy.serialization import serialize_message
from sensor_msgs.msg import PointCloud2, PointField
from geometry_msgs.msg import TransformStamped
from tf2_msgs.msg import TFMessage
from rosgraph_msgs.msg import Clock
ROOT=Path('/evidence');os.chdir(ROOT);costs=Costs()
def save(name,data):(ROOT/name).write_text(json.dumps(data,indent=2)+'\n')
def stamp_ns(stamp):return stamp.sec*1000000000+stamp.nsec
class Stream:
 def __init__(self,name):
  self.meta=gzip.open(name+'.jsonl.gz','wt',compresslevel=1);self.data=gzip.open(name+'.data.gz','wb',compresslevel=1);self.count=0;self.lock=threading.Lock()
 def write(self,metadata,data=b''):
  with self.lock:
   self.count+=1;row={'sequence':self.count,'wall_monotonic_ns':time.monotonic_ns(),'data_bytes':len(data),'data_sha256':hashlib.sha256(data).hexdigest(),**metadata}
   self.data.write(data);self.meta.write(json.dumps(row,separators=(',',':'),allow_nan=False)+'\n');return row
 def close(self):
  with self.lock:self.meta.close();self.data.close()
commands=[];exits=[];streams={};process=None

def run(argv,log,timeout=120):
 commands.append({'argv':argv,'start_monotonic_ns':time.monotonic_ns()});save('commands-container.json',commands)
 with open(log,'wb') as stream:result=subprocess.run(argv,stdout=stream,stderr=subprocess.STDOUT,timeout=timeout)
 exits.append({'argv':argv,'status':result.returncode,'finish_monotonic_ns':time.monotonic_ns()});save('exits-container.json',exits);result.check_returncode()
try:
 save('host-container.json',{'os':platform.platform(),'arch':platform.machine(),'cpu':Path('/proc/cpuinfo').read_text(),'clock':time.get_clock_info('monotonic').__dict__,'environment':{k:v for k,v in os.environ.items() if k.startswith(('GZ_','ROS_','LIBGL_','GALLIUM_','CMAKE_','LD_LIBRARY_PATH','PATH'))}})
 run(['dpkg-query','-W','-f=${Package}\t${Version}\t${Architecture}\n'],'packages.lock.tsv')
 run(['cmake','-S','/source','-B','/tmp/perception-build','-DCMAKE_BUILD_TYPE=Release'],'configure.log')
 run(['cmake','--build','/tmp/perception-build','--parallel','2'],'build.log')
 shutil.copyfile('/tmp/perception-build/libperception-observer.so','observer.so')
 request=json.loads(Path('request.json').read_text());profile=json.loads(Path('profile.json').read_text())
 width,height=profile['dimensions'];focal=width/(2*math.tan(profile['horizontal_fov_rad']/2))
 # Conversion uses observed CameraInfo intrinsics, checked before first cloud.
 camera_k=None;depth_frames=[];last_cloud_grid=0;last_clock_grid=0;state_lock=threading.RLock()
 rclpy.init();ros=rclpy.create_node('perception_reference_adapter');consumer=rclpy.create_node('perception_reference_observer')
 qos=QoSProfile(depth=100,reliability=ReliabilityPolicy.RELIABLE)
 transient=QoSProfile(depth=10,reliability=ReliabilityPolicy.RELIABLE,durability=DurabilityPolicy.TRANSIENT_LOCAL)
 pub=ros.create_publisher(PointCloud2,'/perception/cloud',qos);tfpub=ros.create_publisher(TFMessage,'/tf_static',transient);clockpub=ros.create_publisher(Clock,'/clock',qos)
 for name in ['cloud-published','cloud-received','tf-received','ros-clock'] :streams[name]=Stream(name)
 def cloud_received(msg):
  streams['cloud-received'].write({'message':{'header':{'sec':msg.header.stamp.sec,'nanosec':msg.header.stamp.nanosec,'frame_id':msg.header.frame_id},'height':msg.height,'width':msg.width,'fields':[{'name':f.name,'offset':f.offset,'datatype':f.datatype,'count':f.count} for f in msg.fields],'is_bigendian':msg.is_bigendian,'point_step':msg.point_step,'row_step':msg.row_step,'is_dense':msg.is_dense},'encoding':'ROS 2 CDR serialized sensor_msgs/PointCloud2'},serialize_message(msg))
 def tf_received(msg):streams['tf-received'].write({'encoding':'ROS 2 CDR serialized tf2_msgs/TFMessage'},serialize_message(msg))
 def ros_clock_received(msg):streams['ros-clock'].write({'sim_ns':msg.clock.sec*1000000000+msg.clock.nanosec},serialize_message(msg))
 cloud_received=costs.wrap("cloud_received",cloud_received)
 tf_received=costs.wrap("tf_received",tf_received)
 ros_clock_received=costs.wrap("ros_clock_received",ros_clock_received)
 subscriptions=[consumer.create_subscription(PointCloud2,'/perception/cloud',cloud_received,qos),consumer.create_subscription(TFMessage,'/tf_static',tf_received,transient),consumer.create_subscription(Clock,'/clock',ros_clock_received,qos)]
 stop=threading.Event()
 def spin():
  while not stop.is_set():rclpy.spin_once(consumer,timeout_sec=.05)
 thread=threading.Thread(target=spin);thread.start()
 body=TransformStamped();body.header.frame_id='world';body.child_frame_id='camera_body';body.transform.translation.x=profile['sensor_pose_xyz_rpy'][0];body.transform.translation.y=profile['sensor_pose_xyz_rpy'][1];body.transform.translation.z=profile['sensor_pose_xyz_rpy'][2];yaw=profile['sensor_pose_xyz_rpy'][5];body.transform.rotation.z=math.sin(yaw/2);body.transform.rotation.w=math.cos(yaw/2)
 optical=TransformStamped();optical.header.frame_id='camera_body';optical.child_frame_id='camera_optical'
 optical.transform.rotation.x=-.5;optical.transform.rotation.y=.5;optical.transform.rotation.z=-.5;optical.transform.rotation.w=.5
 tfpub.publish(TFMessage(transforms=[body,optical]))
 node=Node();callbacks=[]
 types={'rgb':('image','Image'), 'depth':('image','Image'),'rgb-info':('camera_info','CameraInfo'),'depth-info':('camera_info','CameraInfo'),'native-clock':('clock','Clock')}
 topics={'rgb':'/rgb','depth':'/depth/image','rgb-info':'/rgb/info','depth-info':'/depth/camera_info','native-clock':'/world/perception/clock'}
 for name,(module,classname) in types.items():
  cls=getattr(importlib.import_module('gz.msgs10.'+module+'_pb2'),classname);streams[name]=Stream(name)
  def callback(msg,name=name):
   global camera_k,last_cloud_grid,last_clock_grid
   # Every field is retained; large native data bytes are stored losslessly beside metadata.
   data=bytes(msg.data) if name in ['rgb','depth'] else b''
   copied=type(msg)();copied.CopyFrom(msg)
   if data:copied.ClearField('data')
   metadata=MessageToDict(copied,preserving_proto_field_name=True,including_default_value_fields=True)
   with state_lock:
    row=streams[name].write({'message':metadata,'topic':topics[name],'protobuf_type':msg.DESCRIPTOR.full_name},data)
    if name=='depth-info':camera_k=list(msg.intrinsics.k)
    if name=='depth':
     depth_frames.append((stamp_ns(msg.header.stamp),row,data));depth_frames[:]=depth_frames[-8:]
    if name=='native-clock':
     now=stamp_ns(msg.sim);clock_grid=now//10000000
     if clock_grid>last_clock_grid:
      clock=Clock();clock.clock.sec=now//1000000000;clock.clock.nanosec=now%1000000000;clockpub.publish(clock);last_clock_grid=clock_grid
     cloud_grid=now//100000000
     if cloud_grid<=last_cloud_grid:return
     eligible=[x for x in depth_frames if x[0]<=now]
     if not eligible or camera_k is None:return
     with costs.measure("cloud-conversion-publication"):
      acquired,source,buffer=max(eligible,key=lambda x:x[0]);z=np.frombuffer(buffer,dtype='<f4').reshape(height,width)
      u=np.arange(width,dtype=np.float64)[None,:];v=np.arange(height,dtype=np.float64)[:,None]
      xyz=np.empty((height,width,3),dtype='<f4')
      with np.errstate(invalid='ignore'):
       xyz[:,:,0]=(u+.5-camera_k[2])*z/camera_k[0];xyz[:,:,1]=(v+.5-camera_k[5])*z/camera_k[4];xyz[:,:,2]=z
      xyz[~np.isfinite(z),:]=np.nan
      cloud=PointCloud2();cloud.header.stamp.sec=acquired//1000000000;cloud.header.stamp.nanosec=acquired%1000000000;cloud.header.frame_id='camera_optical';cloud.width=width;cloud.height=height;cloud.is_bigendian=False;cloud.point_step=12;cloud.row_step=width*12;cloud.is_dense=bool(np.isfinite(xyz).all());cloud.fields=[PointField(name=axis,offset=i*4,datatype=PointField.FLOAT32,count=1) for i,axis in enumerate('xyz')];cloud.data=xyz.tobytes()
      streams['cloud-published'].write({'publication_sim_ns':now,'scheduled_grid_ns':cloud_grid*100000000,'source_sim_ns':acquired,'source_sequence':source['sequence'],'source_sha256':source['data_sha256'],'source_receipt_monotonic_ns':source['wall_monotonic_ns'],'point_bytes_sha256':hashlib.sha256(bytes(cloud.data)).hexdigest(),'encoding':'ROS 2 CDR serialized sensor_msgs/PointCloud2'},serialize_message(cloud));pub.publish(cloud);last_cloud_grid=cloud_grid
  callback=costs.wrap(name,callback)
  callbacks.append(callback)
  if not node.subscribe(cls,topics[name],callback):raise RuntimeError('subscription failed '+name)
 argv=['gz','sim','-s','--headless-rendering','--seed',str(request['seed']),'-v','4','--iterations',str(request['iterations']),'/evidence/world.sdf']
 commands.append({'argv':argv,'start_monotonic_ns':time.monotonic_ns()});save('commands-container.json',commands)
 with open('engine.log','wb') as log:
  process=subprocess.Popen(argv,stdout=log,stderr=subprocess.STDOUT);save('process.json',{'pid':process.pid,'argv':argv,'pid_namespace':'task-owned Docker reference'})
  try:
   deadline=time.monotonic()+60
   while '/world/perception/control' not in node.service_list():
    if process.poll() is not None:raise RuntimeError('engine exited before readiness')
    if time.monotonic()>deadline:raise RuntimeError('control readiness timeout')
    time.sleep(.1)
   expanded=subprocess.run(['gz','service','-s','/world/perception/generate_world_sdf','--reqtype','gz.msgs.SdfGeneratorConfig','--reptype','gz.msgs.StringMsg','--timeout','5000','--req',''],capture_output=True,text=True,timeout=10);Path('sdf-request.txt').write_text(expanded.stdout+expanded.stderr);sdf=Parse(expanded.stdout,StringMsg())
   if expanded.returncode or not sdf.data:raise RuntimeError('expanded SDF unavailable')
   Path('effective.sdf').write_text(sdf.data);time.sleep(2)
   control=subprocess.run(['gz','service','-s','/world/perception/control','--reqtype','gz.msgs.WorldControl','--reptype','gz.msgs.Boolean','--timeout','5000','--req','pause: false'],capture_output=True,text=True,timeout=10);save('control.json',{'argv':control.args,'status':control.returncode,'stdout':control.stdout,'stderr':control.stderr,'wall_monotonic_ns':time.monotonic_ns()})
   if control.returncode or 'data: true' not in control.stdout:raise RuntimeError('unpause failed')
   status=process.wait(timeout=request.get('engine_wall_timeout_s',420))
  finally:
   if process.poll() is None:
    process.terminate()
    try:process.wait(timeout=5)
    except subprocess.TimeoutExpired:process.kill();process.wait()
   exits.append({'argv':argv,'status':process.returncode,'finish_monotonic_ns':time.monotonic_ns()});save('exits-container.json',exits)
 time.sleep(2)
 for topic in topics.values():node.unsubscribe(topic)
 stop.set();thread.join();ros.destroy_node();consumer.destroy_node();rclpy.shutdown()
 with state_lock:
  for stream in streams.values():stream.close()
 costs.save(ROOT/'collector-cost.json')
 save('counts.json',{name:stream.count for name,stream in streams.items()})
 libraries={}
 for line in Path('loaded-maps.txt').read_text().splitlines():
  path=Path(line.split()[-1])
  if path.is_absolute() and path.is_file():libraries[str(path)]=hashlib.sha256(path.read_bytes()).hexdigest()
 save('loaded-libraries.json',libraries)
 save('capture-result.json',{'status':'completed' if status==0 else 'failed','engine_exit':status})
 if status:sys.exit(1)
except Exception as error:
 save('capture-result.json',{'status':'failed','reason':str(error)})
 for stream in streams.values():
  try:stream.close()
  except Exception:pass
 raise
