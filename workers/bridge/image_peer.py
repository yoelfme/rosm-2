#!/usr/bin/env python3
"""Ordinary external ROS node for the image soak (#214): receives the bridged
camera on /camera/image_raw for the given seconds and writes what it saw."""
import json
from pathlib import Path
import signal
import sys
import time
source=json.loads(Path(sys.argv[1]).read_text());prefix=Path(source['selection']['runtime_prefix'])
sys.path[:0]=[str(prefix/'lib/python3.12/site-packages')]
import rclpy
from rclpy.executors import SingleThreadedExecutor
from rclpy.qos import QoSProfile,ReliabilityPolicy
from sensor_msgs.msg import Image
out=Path(sys.argv[2]);out.mkdir();seconds=float(sys.argv[3])
ros=rclpy.Context();rclpy.init(args=[],context=ros,domain_id=source['selection']['domain'])
node=rclpy.create_node('rosm_external_image_check',context=ros)
frames=[];stop=False
def record(msg):
 # The shape and a sparse brightness sample; the bytes themselves stay out of the record.
 frames.append({'ns':msg.header.stamp.sec*1_000_000_000+msg.header.stamp.nanosec,'frame_id':msg.header.frame_id,'width':msg.width,'height':msg.height,'step':msg.step,'encoding':msg.encoding,'is_bigendian':msg.is_bigendian,'bytes':len(msg.data),'bright':max(msg.data[::997]),'wall':time.monotonic(),'clock_monotonic_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC)})
subscription=node.create_subscription(Image,'/camera/image_raw',record,QoSProfile(depth=4,reliability=ReliabilityPolicy.RELIABLE))  # best effort loses most 921,600-byte images on this Mac's loopback (UDP fragments)
for sig in (signal.SIGINT,signal.SIGTERM):signal.signal(sig,lambda *_:globals().__setitem__('stop',True))
executor=SingleThreadedExecutor(context=ros);executor.add_node(node)
started=time.monotonic();last=0
try:
 while not stop and time.monotonic()-started<seconds:
  executor.spin_once(timeout_sec=.01)
  if time.monotonic()-last>.5:
   last=time.monotonic();(out/'heartbeat.json').write_text(json.dumps({'elapsed':last-started,'frames':len(frames)}))
 errors=[]
 if len(frames)<10:errors.append('fewer than 10 frames')
 else:
  if any((f['width'],f['height'],f['encoding'],f['step'],f['bytes'],f['is_bigendian'],f['frame_id'])!=(640,480,'rgb8',1920,921600,0,'lidar_post/camera') for f in frames):errors.append('a frame is not 640x480 rgb8 with step 1920 in the mapping frame')
  if not any(f['bright']>0 for f in frames):errors.append('every frame is black')
  if any(b['ns']<=a['ns'] for a,b in zip(frames,frames[1:])):errors.append('image stamps are not strictly increasing')
  # The camera's rate on the simulation stamps over everything after the first second of frames (the ring's startup drops), and the wall-clock count.
  tail=[f for f in frames if f['ns']>=frames[0]['ns']+1_000_000_000]
  hz=(len(tail)-1)/((tail[-1]['ns']-tail[0]['ns'])/1e9) if len(tail)>1 else 0
  if not 14<=hz<=16:errors.append(f'images did not arrive at 15 Hz on the stamps: {hz:.2f}')
 result={'status':'failed' if errors else 'passed','errors':errors,'frames':len(frames),'seconds':time.monotonic()-started,'stamp_hz':hz if len(frames)>=10 else None,
         'wall_hz':(len(frames)-1)/(frames[-1]['wall']-frames[0]['wall']) if len(frames)>1 else None,'first_ns':frames[0]['ns'] if frames else None,'last_ns':frames[-1]['ns'] if frames else None,
         'largest_gap_ns':max((b['ns']-a['ns'] for a,b in zip(frames,frames[1:])),default=None),'sample':frames[:3]}
 # Arrival times on CLOCK_MONOTONIC, the guardians' journal clock, for the check's delivery budget (#247).
 (out/'frames.json').write_text(json.dumps([{'ns':f['ns'],'clock_monotonic_ns':f['clock_monotonic_ns']} for f in frames]))
 (out/'result.json').write_text(json.dumps(result,indent=2))
finally:
 executor.shutdown();node.destroy_node();rclpy.shutdown(context=ros)
