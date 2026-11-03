#!/usr/bin/env python3
"""Ordinary external ROS node beside the lab's Burger (#209, #211, #212):
receives the bridged /odom and measures its rate from the simulation stamps;
with the flag `joint_state` also receives /joint_states and the wheel
transforms robot_state_publisher derives from it on /tf; with `seven` (#212)
also receives /clock, /burger/pose, /imu and /tf at their rates and drives
/cmd_vel at 10 Hz, every count and rate under `kinds` in the result; with
`laser_scan` (#216) only receives the bridged /scan through the bulk ring and
reports its rate, ray count, infinite rays and frame under `laser_scan`; with
`path` (#239) only receives /odom until the odometry's path length reaches one
metre and reports it under `path_m` with the `last` position.
argv: <the bridge.json 'resolved' object as a file> <output dir> [joint_state] [seven] [laser_scan] [path]"""
import json
from pathlib import Path
import sys
import time
source=json.loads(Path(sys.argv[1]).read_text());prefix=Path(source['selection']['runtime_prefix'])
sys.path[:0]=[str(prefix/'lib/python3.12/site-packages')]
import rclpy
from rclpy.executors import SingleThreadedExecutor
from rclpy.qos import QoSProfile,ReliabilityPolicy
from geometry_msgs.msg import PoseStamped,Twist
from nav_msgs.msg import Odometry
from rosgraph_msgs.msg import Clock
from sensor_msgs.msg import Imu,JointState,LaserScan
from tf2_msgs.msg import TFMessage
out=Path(sys.argv[2]);out.mkdir()
ros=rclpy.Context();rclpy.init(args=[],context=ros,domain_id=source['selection']['domain'])
node=rclpy.create_node('rosm_lab_bridge_check',context=ros)
seen=[]
node.create_subscription(Odometry,'/odom',seen.append,QoSProfile(depth=16,reliability=ReliabilityPolicy.BEST_EFFORT))
joints=[];transforms=[]
want_joints='joint_state' in sys.argv[3:];seven='seven' in sys.argv[3:];want_scan='laser_scan' in sys.argv[3:];want_path='path' in sys.argv[3:]
import math
def path():return sum(math.hypot(b.pose.pose.position.x-a.pose.pose.position.x,b.pose.pose.position.y-a.pose.pose.position.y) for a,b in zip(seen,seen[1:]))
scans=[]
best_effort=lambda depth:QoSProfile(depth=depth,reliability=ReliabilityPolicy.BEST_EFFORT)
reliable=QoSProfile(depth=100,reliability=ReliabilityPolicy.RELIABLE)
kinds={'clock':[],'pose':[],'imu':[]}
if seven:  # with joint_state, which subscribes /tf and /joint_states
    node.create_subscription(Clock,'/clock',kinds['clock'].append,best_effort(64))
    node.create_subscription(PoseStamped,'/burger/pose',kinds['pose'].append,best_effort(64))
    node.create_subscription(Imu,'/imu',kinds['imu'].append,best_effort(64))
    drive=node.create_publisher(Twist,'/cmd_vel',reliable)
    command=Twist();command.linear.x=0.2;command.angular.z=0.3
    node.create_timer(0.1,lambda:drive.publish(command))
if want_scan:
    node.create_subscription(LaserScan,'/scan',scans.append,QoSProfile(depth=4,reliability=ReliabilityPolicy.BEST_EFFORT))
if want_joints:
    node.create_subscription(JointState,'/joint_states',joints.append,QoSProfile(depth=64,reliability=ReliabilityPolicy.BEST_EFFORT))
    node.create_subscription(TFMessage,'/tf',lambda m:transforms.extend(m.transforms),reliable)
def wheels():return sorted({(t.header.frame_id,t.child_frame_id) for t in transforms if 'wheel' in t.child_frame_id})
# The seven-kind run observes a fixed 8 s window so every rate covers the
# same span and a faulted bridge costs no wait; the others stop at their counts.
start=time.monotonic()
def done():
    if seven:return time.monotonic()-start>=8
    if want_scan:return len(scans)>=26  # 5 s of the lidar's 5 Hz
    if want_path:return path()>1.0
    return len(seen)>=101 and (not want_joints or len(joints)>=101 and len(wheels())>=2)
executor=SingleThreadedExecutor(context=ros);executor.add_node(node)
deadline=time.monotonic()+(100 if want_path else 60)  # the avoider's first metre is ~10 s of driving
try:
    while not done() and time.monotonic()<deadline:executor.spin_once(timeout_sec=.1)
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
if want_path:
    result['path_m']=path()
    result['last']=None if not seen else {'stamp_ns':stamps[-1],'position':[seen[-1].pose.pose.position.x,seen[-1].pose.pose.position.y,seen[-1].pose.pose.position.z]}
if want_joints:
    js=[m.header.stamp.sec*1_000_000_000+m.header.stamp.nanosec for m in joints]
    result['joint_state']={'received':len(joints),
     'hz':(len(js)-1)*1e9/(js[-1]-js[0]) if len(js)>1 and js[-1]>js[0] else None,
     'monotonic':all(b>a for a,b in zip(js,js[1:])),
     'names':sorted({tuple(m.name) for m in joints}),
     'efforts_empty':all(not m.effort for m in joints),
     'first':None if not joints else {'stamp_ns':js[0],'position':list(joints[0].position),'velocity':list(joints[0].velocity)},
     'wheel_transforms':wheels(),'transforms_received':len(transforms)}
def rate(messages,stamp=lambda m:m.header.stamp):
    ns=[stamp(m).sec*1_000_000_000+stamp(m).nanosec for m in messages]
    return {'received':len(ns),'hz':(len(ns)-1)*1e9/(ns[-1]-ns[0]) if len(ns)>1 and ns[-1]>ns[0] else None,'monotonic':all(b>=a for a,b in zip(ns,ns[1:]))}
if want_scan:
    result['laser_scan']={**rate(scans),'ray_counts':sorted({len(m.ranges) for m in scans}),'frames':sorted({m.header.frame_id for m in scans}),
     'infinite':[sum(1 for r in m.ranges if math.isinf(r)) for m in scans],
     'finite_span':(lambda finite:[min(finite),max(finite)] if finite else None)([r for m in scans for r in m.ranges if math.isfinite(r)]),
     'range_limits':None if not scans else [scans[0].range_min,scans[0].range_max]}
if seven:
    result['kinds']={'odometry':rate(seen),'joint_state':rate(joints),'clock':rate(kinds['clock'],lambda m:m.clock),
     'pose':rate(kinds['pose']),'imu':rate(kinds['imu']),'tf':rate([t for t in transforms if t.child_frame_id=='base_footprint'])}
    result['kinds']['pose']['frames']=sorted({m.header.frame_id for m in kinds['pose']})
    result['kinds']['tf']['frames']=sorted({(t.header.frame_id,t.child_frame_id) for t in transforms})
    result['kinds']['tf']['wheel_transforms']=wheels()
(out/'result.json').write_text(json.dumps(result,indent=2))
