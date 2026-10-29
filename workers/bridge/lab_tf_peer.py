#!/usr/bin/env python3
"""Ordinary external ROS node beside the lab's Burger (#210): drives /cmd_vel,
receives the bridged /tf and measures its rate from the simulation stamps,
then looks odom up to base_scan with tf2_echo, the prefix's tf2_ros buffer and
listener (it has no tf2_ros Python), which joins the bridged odom to
base_footprint transform with the helper robot_state_publisher's /tf_static.
argv: <the bridge.json 'resolved' object as a file> <output dir>"""
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import time
source=json.loads(Path(sys.argv[1]).read_text());prefix=Path(source['selection']['runtime_prefix'])
sys.path[:0]=[str(prefix/'lib/python3.12/site-packages')]
import rclpy
from rclpy.executors import SingleThreadedExecutor
from rclpy.qos import QoSProfile,ReliabilityPolicy
from geometry_msgs.msg import Twist
from tf2_msgs.msg import TFMessage
out=Path(sys.argv[2]);out.mkdir()
ros=rclpy.Context();rclpy.init(args=[],context=ros,domain_id=source['selection']['domain'])
node=rclpy.create_node('rosm_lab_tf_check',context=ros)
reliable=QoSProfile(depth=16,reliability=ReliabilityPolicy.RELIABLE)
seen=[]
node.create_subscription(TFMessage,'/tf',seen.append,reliable)
drive=node.create_publisher(Twist,'/cmd_vel',reliable)
command=Twist();command.linear.x=0.2;command.angular.z=0.3
node.create_timer(0.1,lambda:drive.publish(command))
executor=SingleThreadedExecutor(context=ros);executor.add_node(node)
deadline=time.monotonic()+60
lookup=None
try:
    while len(seen)<151 and time.monotonic()<deadline:executor.spin_once(timeout_sec=.1)
    # tf2_echo prints "- Translation: [x, y, z]" per lookup, fully buffered behind a pipe,
    # so it runs for a fixed window and is interrupted; the exit flushes what it printed.
    echo=subprocess.Popen([str(prefix/'lib/tf2_ros/tf2_echo'),'odom','base_scan','-r','5'],stdout=subprocess.PIPE,stderr=(out/'tf2_echo.stderr').open('w'),text=True,env=os.environ)
    stop=time.monotonic()+10
    while time.monotonic()<stop:executor.spin_once(timeout_sec=.05)
    echo.send_signal(signal.SIGINT)
    try:text=echo.communicate(timeout=15)[0]
    except subprocess.TimeoutExpired:echo.kill();text=echo.communicate()[0]
    (out/'tf2_echo.txt').write_text(text)
    found=re.findall(r'Translation: \[([-\d.e]+), ([-\d.e]+), ([-\d.e]+)\]',text)
    if found:lookup={'translation':[float(v) for v in found[-1]],'lookups':len(found)}
finally:
    executor.shutdown();node.destroy_node();rclpy.shutdown(context=ros)
entries=[t for m in seen for t in m.transforms]
stamps=[t.header.stamp.sec*1_000_000_000+t.header.stamp.nanosec for t in entries]
translation=lambda t:[t.transform.translation.x,t.transform.translation.y,t.transform.translation.z]
result={'received':len(seen),'entries':len(entries),
 'hz':(len(stamps)-1)*1e9/(stamps[-1]-stamps[0]) if len(stamps)>1 and stamps[-1]>stamps[0] else None,
 'monotonic':all(b>a for a,b in zip(stamps,stamps[1:])),
 'frames':sorted({(t.header.frame_id,t.child_frame_id) for t in entries}),
 'first':None if not entries else {'stamp_ns':stamps[0],'translation':translation(entries[0])},
 'last':None if not entries else {'stamp_ns':stamps[-1],'translation':translation(entries[-1])},
 'lookup':lookup}
(out/'result.json').write_text(json.dumps(result,indent=2))
