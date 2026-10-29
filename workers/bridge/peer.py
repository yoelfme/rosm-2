#!/usr/bin/env python3
"""Ordinary external ROS node: commands native model and observes actual bridged sensor/state."""
import json
import math
from pathlib import Path
import signal
import sys
import time
source=json.loads(Path(sys.argv[1]).read_text());prefix=Path(source['selection']['runtime_prefix'])
sys.path[:0]=[str(prefix/'lib/python3.12/site-packages')]
import rclpy
from rclpy.executors import SingleThreadedExecutor
from geometry_msgs.msg import Twist,PoseStamped
from sensor_msgs.msg import Imu,LaserScan
from rosgraph_msgs.msg import Clock
from rclpy.qos import QoSProfile,ReliabilityPolicy
out=Path(sys.argv[2]);out.mkdir()
ros=rclpy.Context();rclpy.init(args=[],context=ros,domain_id=source['selection']['domain'])
node=rclpy.create_node('rosm_external_bridge_check',context=ros)
qos=QoSProfile(depth=16,reliability=ReliabilityPolicy.BEST_EFFORT)
received={'clock':[],'pose':[],'imu':[],'scan':[]};stop=False

def record(kind,msg):
 if len(received[kind])>=1000:received[kind].pop(0)
 if kind=='clock':value={'ns':msg.clock.sec*1_000_000_000+msg.clock.nanosec}
 elif kind=='scan':value={'ns':msg.header.stamp.sec*1_000_000_000+msg.header.stamp.nanosec,'frame_id':msg.header.frame_id,'count':len(msg.ranges),'infinite':sum(1 for r in msg.ranges if math.isinf(r)),'finite':[r for r in msg.ranges if math.isfinite(r)][:4],'range_max':msg.range_max}
 elif kind=='pose':value={'ns':msg.header.stamp.sec*1_000_000_000+msg.header.stamp.nanosec,'frame_id':msg.header.frame_id,'position':[msg.pose.position.x,msg.pose.position.y,msg.pose.position.z]}
 else:value={'ns':msg.header.stamp.sec*1_000_000_000+msg.header.stamp.nanosec,'frame_id':msg.header.frame_id,'angular':[msg.angular_velocity.x,msg.angular_velocity.y,msg.angular_velocity.z],'acceleration':[msg.linear_acceleration.x,msg.linear_acceleration.y,msg.linear_acceleration.z],'orientation':[msg.orientation.x,msg.orientation.y,msg.orientation.z,msg.orientation.w],'orientation_covariance':list(msg.orientation_covariance)}
 received[kind].append(value)

subscriptions=[node.create_subscription(Clock,'/clock',lambda m:record('clock',m),qos),node.create_subscription(PoseStamped,'/bridge/pose',lambda m:record('pose',m),qos),node.create_subscription(Imu,'/bridge/imu',lambda m:record('imu',m),qos),node.create_subscription(LaserScan,'/scan',lambda m:record('scan',m),qos)]
publisher=node.create_publisher(Twist,'/bridge/cmd_vel',16)
started=time.monotonic();last=0;sent=0
for sig in (signal.SIGINT,signal.SIGTERM):signal.signal(sig,lambda *_:globals().__setitem__('stop',True))
executor=SingleThreadedExecutor(context=ros);executor.add_node(node)
try:
 while not stop and time.monotonic()-started<30:
  executor.spin_once(timeout_sec=.01)
  now=time.monotonic()
  if now-last>.1:
   if publisher.get_subscription_count()>0:
    message=Twist();message.linear.x=.5;message.angular.z=.25;publisher.publish(message);sent+=1
   last=now
   (out/'heartbeat.json').write_text(json.dumps({'elapsed':now-started,'sent':sent,'received':{k:len(v) for k,v in received.items()}}))
  if now-started>5 and not (out/'result.json').exists():
   errors=[]
   if not all(len(v)>=5 for v in received.values()):errors.append('missing repeated native clock/pose/IMU/scan observations')
   # The bulk ring (#213): 360 float32 ranges per scan, infinite where nothing is hit (the moving body is the only thing in range), at the lidar's 5 Hz on the stamps.
   scans=received['scan']
   if len(scans)<15 or any(s['count']!=360 or s['infinite']<300 or s['frame_id']!='lidar_post/lidar' or s['range_max']!=8 for s in scans):errors.append('scans are not 360 ranges, mostly infinite, in the mapping frame')
   if not any(s['finite'] for s in scans):errors.append('no scan ray hit the moving body')
   # The steady state: the three buffers leased in the first ROS exchange wait for rclpy to initialize, and the native counts the scans it drops meanwhile.
   tail=scans[-15:]
   if len(tail)==15 and not .18<=(tail[-1]['ns']-tail[0]['ns'])/1e9/14<=.22:errors.append('scans did not arrive at 5 Hz on the stamps')
   if received['pose'] and max(p['position'][0] for p in received['pose'])-min(p['position'][0] for p in received['pose'])<.3:errors.append('command did not move actual native body')
   if received['imu'] and not any(abs(i['angular'][2]-.25)<.02 for i in received['imu']):errors.append('native IMU did not observe commanded angular velocity')
   if any(p['frame_id']!='world' for p in received['pose']) or any(i['frame_id']!='moving_body/imu' for i in received['imu']):errors.append('frame identity changed')
   for values in received.values():
    if any(b['ns']<a['ns'] for a,b in zip(values,values[1:])):errors.append('backwards native simulation time')
   result={'status':'failed' if errors else 'passed','errors':errors,'sent':sent,'received':received}
   (out/'result.json').write_text(json.dumps(result,indent=2))
finally:
 executor.shutdown();node.destroy_node();rclpy.shutdown(context=ros)
