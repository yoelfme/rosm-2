#!/usr/bin/env python3
"""Ordinary external ROS node beside the lab's Burger (#209): receives the
bridged /odom and measures its rate from the simulation stamps.
argv: <the bridge.json 'resolved' object as a file> <output dir>"""
import json
from pathlib import Path
import sys
import time
source=json.loads(Path(sys.argv[1]).read_text());prefix=Path(source['selection']['runtime_prefix'])
sys.path[:0]=[str(prefix/'lib/python3.12/site-packages')]
import rclpy
from rclpy.executors import SingleThreadedExecutor
from rclpy.qos import QoSProfile,ReliabilityPolicy
from nav_msgs.msg import Odometry
out=Path(sys.argv[2]);out.mkdir()
ros=rclpy.Context();rclpy.init(args=[],context=ros,domain_id=source['selection']['domain'])
node=rclpy.create_node('rosm_lab_bridge_check',context=ros)
seen=[]
node.create_subscription(Odometry,'/odom',seen.append,QoSProfile(depth=16,reliability=ReliabilityPolicy.BEST_EFFORT))
executor=SingleThreadedExecutor(context=ros);executor.add_node(node)
deadline=time.monotonic()+60
try:
    while len(seen)<101 and time.monotonic()<deadline:executor.spin_once(timeout_sec=.1)
finally:
    executor.shutdown();node.destroy_node();rclpy.shutdown(context=ros)
stamps=[m.header.stamp.sec*1_000_000_000+m.header.stamp.nanosec for m in seen]
result={'received':len(seen),
 'hz':(len(stamps)-1)*1e9/(stamps[-1]-stamps[0]) if len(stamps)>1 and stamps[-1]>stamps[0] else None,
 'monotonic':all(b>a for a,b in zip(stamps,stamps[1:])),
 'frames':sorted({(m.header.frame_id,m.child_frame_id) for m in seen}),
 'covariances_zero':all(not any(m.pose.covariance) and not any(m.twist.covariance) for m in seen),
 'first':None if not seen else {'stamp_ns':stamps[0],'position':[seen[0].pose.pose.position.x,seen[0].pose.pose.position.y,seen[0].pose.pose.position.z],
   'orientation':[seen[0].pose.pose.orientation.x,seen[0].pose.pose.orientation.y,seen[0].pose.pose.orientation.z,seen[0].pose.pose.orientation.w]}}
(out/'result.json').write_text(json.dumps(result,indent=2))
