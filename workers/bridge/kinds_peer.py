#!/usr/bin/env python3
"""Ordinary external ROS node for the #322 kinds: receives CameraInfo, PointCloud2, NavSatFix and Imu,
whose mappings declare no frame_id, and a Gazebo Int32 (#330), and publishes TwistStamped, Int32 and String to Gazebo."""
import json
import math
from pathlib import Path
import signal
import struct
import sys
import time
source=json.loads(Path(sys.argv[1]).read_text());prefix=Path(source['selection']['runtime_prefix'])
sys.path[:0]=[str(prefix/'lib/python3.12/site-packages')]
import rclpy
from rclpy.executors import SingleThreadedExecutor
from geometry_msgs.msg import PoseStamped,TwistStamped
from sensor_msgs.msg import CameraInfo,Imu,NavSatFix,PointCloud2
from std_msgs.msg import Int32,String
from rclpy.qos import QoSProfile,ReliabilityPolicy
out=Path(sys.argv[2]);out.mkdir()
ros=rclpy.Context();rclpy.init(args=[],context=ros,domain_id=source['selection']['domain'])
node=rclpy.create_node('rosm_external_kinds_check',context=ros)
qos=QoSProfile(depth=16,reliability=ReliabilityPolicy.BEST_EFFORT)
received={'info':[],'points':[],'fix':[],'imu':[],'pose':[]};buttons=[];stop=False
def ns(msg):return msg.header.stamp.sec*1_000_000_000+msg.header.stamp.nanosec
def record(kind,msg):
 if len(received[kind])>=200:received[kind].pop(0)
 value={'ns':ns(msg),'frame_id':msg.header.frame_id}
 if kind=='info':value.update(width=msg.width,height=msg.height,distortion_model=msg.distortion_model,d=list(msg.d),k=list(msg.k),r=list(msg.r),p=list(msg.p))
 elif kind=='points':
  x=next(f.offset for f in msg.fields if f.name=='x')
  xs=[struct.unpack_from('<f',bytes(msg.data),i*msg.point_step+x)[0] for i in range(msg.width*msg.height)]
  value.update(width=msg.width,height=msg.height,point_step=msg.point_step,row_step=msg.row_step,fields=[[f.name,f.offset,f.datatype,f.count] for f in msg.fields],bytes=len(msg.data),finite=sum(1 for v in xs if math.isfinite(v)))
 elif kind=='fix':value.update(latitude=msg.latitude,longitude=msg.longitude,altitude=msg.altitude,status=msg.status.status,service=msg.status.service)
 elif kind=='pose':value.update(position=[msg.pose.position.x,msg.pose.position.y,msg.pose.position.z])
 received[kind].append(value)
subscriptions=[node.create_subscription(CameraInfo,'/camera/camera_info',lambda m:record('info',m),qos),node.create_subscription(PointCloud2,'/points',lambda m:record('points',m),qos),
 node.create_subscription(NavSatFix,'/fix',lambda m:record('fix',m),qos),node.create_subscription(Imu,'/bridge/imu',lambda m:record('imu',m),qos),
 node.create_subscription(PoseStamped,'/bridge/pose',lambda m:record('pose',m),qos),
 # Int32 has no header (#330): its values are kept apart from the stamped kinds.
 node.create_subscription(Int32,'/bridge/button',lambda m:buttons.append(m.data),10)]
twist=node.create_publisher(TwistStamped,'/cmd_vel',16);number=node.create_publisher(Int32,'/bridge/int32',10);text=node.create_publisher(String,'/bridge/string',10)
started=time.monotonic();last=0;sent=0
for sig in (signal.SIGINT,signal.SIGTERM):signal.signal(sig,lambda *_:globals().__setitem__('stop',True))
executor=SingleThreadedExecutor(context=ros);executor.add_node(node)
try:
 while not stop and time.monotonic()-started<30:
  executor.spin_once(timeout_sec=.01)
  now=time.monotonic()
  if now-last>.1:
   if all(p.get_subscription_count()>0 for p in (twist,number,text)):
    message=TwistStamped();message.header.frame_id='base_link';message.twist.linear.x=.5;message.twist.angular.z=.25;twist.publish(message)
    number.publish(Int32(data=322+sent));text.publish(String(data=f'rosm-322 {sent}'));sent+=1
   last=now
   (out/'heartbeat.json').write_text(json.dumps({'elapsed':now-started,'sent':sent,'received':{k:len(v) for k,v in received.items()},'buttons':len(buttons)}))
  if now-started>8 and not (out/'result.json').exists():
   errors=[]
   if not all(len(v)>=3 for v in received.values()):errors.append('missing repeated camera info/point cloud/fix/imu/pose observations')
   # check.py publishes 330, 331, ... on the Gazebo topic (a publish before discovery is lost): they arrive in order.
   if len(buttons)<3 or buttons[0]<330 or any(b<=v for v,b in zip(buttons,buttons[1:])):errors.append(f'Gazebo Int32 values did not reach ROS in order: {buttons[:20]}')
   # Each mapping but pose declares no frame_id: the received frame is the one the Gazebo sensor wrote in its header.
   for kind in ('info','points','fix','imu'):
    if any(not v['frame_id'] for v in received[kind]):errors.append(f'{kind} frame was not copied from the Gazebo header')
   # The camera: 320x240, horizontal_fov 1.2, so fx = 160/tan(0.6).
   if any(v['width']!=320 or v['height']!=240 or abs(v['k'][0]-160/math.tan(.6))>.01 or v['k'][8]!=1 or v['distortion_model']!='plumb_bob' for v in received['info']):errors.append('camera info values differ from the camera')
   # The lidar: 360 samples in one row, x/y/z float32 (datatype 7), and the moving body in range.
   if any(v['width']!=360 or v['height']!=1 or v['fields'][0][:3]!=['x',0,7] or v['bytes']!=v['row_step'] for v in received['points']) or not any(v['finite'] for v in received['points']):errors.append('point cloud values differ from the lidar')
   # The fix: the world's spherical coordinates at the body, 1 m up, a GPS fix.
   if any(abs(v['latitude']+22.986687)>1e-4 or abs(v['longitude']+43.202501)>1e-3 or abs(v['altitude']-1)>.01 or (v['status'],v['service'])!=(0,1) for v in received['fix']):errors.append('fix values differ from the world')
   # The body starts at (0, 0, 1) and the world has no other force on it.
   if received['pose'] and math.dist(received['pose'][-1]['position'],[0,0,1])<.3:errors.append('TwistStamped did not move the body')
   for values in received.values():
    if any(b['ns']<a['ns'] for a,b in zip(values,values[1:])):errors.append('backwards native simulation time')
   result={'status':'failed' if errors else 'passed','errors':errors,'sent':sent,'received':{k:v[-3:] for k,v in received.items()},'counts':{k:len(v) for k,v in received.items()},'buttons':buttons,
           'pose_from_start_m':math.dist(received['pose'][-1]['position'],[0,0,1]) if received['pose'] else None}
   (out/'result.json').write_text(json.dumps(result,indent=2))
finally:
 executor.shutdown();node.destroy_node();rclpy.shutdown(context=ros)
