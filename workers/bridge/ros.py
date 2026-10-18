#!/usr/bin/env python3
"""Actual Jazzy message adapter. This process imports no Gazebo library."""
from collections import deque
import hashlib
import json
from pathlib import Path
import queue
import sys
import time

source=json.loads(Path(sys.argv[1]).read_text())
config=source['config'];resolved=source['resolved'];selection=resolved['selection']
prefix=Path(selection['runtime_prefix'])
sys.path.insert(0,str(Path(__file__).resolve().parent))
sys.path[:0]=[str(Path(p)/'lib/python3.12/site-packages') for p in selection['overlays']]+[str(prefix/'lib/python3.12/site-packages')]
from common import Protocol,MAX_BATCH
for relative,expected in resolved['effective']['runtime_artifacts'].items():
    if hashlib.sha256((prefix/relative).read_bytes()).hexdigest()!=expected:
        raise ValueError('selected native ROS artifact changed: '+relative)
# Hello declares the selected closure; operational readiness requires an exchange.
protocol=Protocol(source,'bridge_ros',{'runtime_lock_sha256':resolved['runtime_lock_sha256'],
    'python':sys.version.split()[0],'selected_prefix':str(prefix),
    'bridge_schema':'1;SI;clock,pose,imu,twist'})
import rclpy
from rclpy.executors import SingleThreadedExecutor
from rclpy.context import Context
from rclpy.qos import QoSProfile,ReliabilityPolicy,HistoryPolicy,DurabilityPolicy
from rclpy.utilities import get_rmw_implementation_identifier
from geometry_msgs.msg import PoseStamped,Twist
from sensor_msgs.msg import Imu
from rosgraph_msgs.msg import Clock
if not Path(rclpy.__file__).resolve().is_relative_to(prefix):
    raise ValueError('rclpy shadowed outside selected ROS closure')
ros=Context();rclpy.init(args=[],context=ros,domain_id=selection['domain'])
node=rclpy.create_node('rosm_bridge_'+resolved['identity']['context_id'][4:16],context=ros,use_global_arguments=False,enable_rosout=False)
if get_rmw_implementation_identifier()!='rmw_fastrtps_cpp':
    raise ValueError('bridge requires selected Fast DDS middleware')
queues={m['id']:deque() for m in config['mappings']['mappings']}
counters={m['id']:{'received':0,'published':0,'dropped':0,'pending':0,'capacity':m['qos']['depth'],'reliability':m['qos']['reliability']} for m in config['mappings']['mappings']}
publishers={};subscriptions=[]
failure=None

def callback(mapping,message):
    global failure
    key=mapping['id'];stat=counters[key];stat['received']+=1
    values={'linear':[message.linear.x,message.linear.y,message.linear.z],
            'angular':[message.angular.x,message.angular.y,message.angular.z]}
    packet=protocol.packet({'mapping':key,'sequence':stat['received'],'stamp_ns':None,'data':values})
    if len(queues[key])>=mapping['qos']['depth']:
        # Command paths are reliable. Saturation is a fault, never a silent preview-style drop.
        failure='reliable ROS command queue saturated: '+key
        return
    queues[key].append(packet)

for mapping in config['mappings']['mappings']:
    qos=QoSProfile(history=HistoryPolicy.KEEP_LAST,depth=mapping['qos']['depth'],
                   reliability=ReliabilityPolicy.RELIABLE if mapping['qos']['reliability']=='reliable' else ReliabilityPolicy.BEST_EFFORT,
                   durability=DurabilityPolicy.VOLATILE)
    if mapping['kind']=='twist':
        subscriptions.append(node.create_subscription(Twist,mapping['ros_topic'],lambda msg,m=mapping:callback(m,msg),qos))
    else:
        cls={'clock':Clock,'pose':PoseStamped,'imu':Imu}[mapping['kind']]
        publishers[mapping['id']]=node.create_publisher(cls,mapping['ros_topic'],qos)

def vector(target,values):
    target.x,target.y,target.z=map(float,values)
def quaternion(target,values):
    target.x,target.y,target.z,target.w=map(float,values)

def publish(packet):
    mapping=protocol.validate(packet,('clock','pose','imu'));kind=mapping['kind'];data=packet['data']
    message={'clock':Clock,'pose':PoseStamped,'imu':Imu}[kind]()
    stamp=message.clock if kind=='clock' else message.header.stamp
    stamp.sec,stamp.nanosec=divmod(packet['stamp_ns'],1_000_000_000)
    if kind!='clock':message.header.frame_id=mapping['frame_id']
    if kind=='pose':vector(message.pose.position,data['position']);quaternion(message.pose.orientation,data['orientation'])
    if kind=='imu':
        quaternion(message.orientation,data['orientation']);vector(message.angular_velocity,data['angular_velocity']);vector(message.linear_acceleration,data['linear_acceleration'])
        # Native Gazebo IMU message has no covariance. ROS all-zero covariance means unknown.
    publishers[mapping['id']].publish(message);counters[mapping['id']]['published']+=1

executor=SingleThreadedExecutor(context=ros);executor.add_node(node)
try:
    while not protocol.stopped.is_set():
        executor.spin_once(timeout_sec=.001)
        if failure:raise RuntimeError(failure)
        try:request=protocol.commands.get_nowait()
        except queue.Empty:continue
        for packet in protocol.exchange(request):publish(packet)
        outgoing=[]
        while len(outgoing)<MAX_BATCH:
            found=False
            for messages in queues.values():
                if messages and len(outgoing)<MAX_BATCH:outgoing.append(messages.popleft());found=True
            if not found:break
        for key in queues:counters[key]['pending']=len(queues[key])
        protocol.complete(request,{'packets':outgoing,'counters':counters,'state':'connected','pid':__import__('os').getpid()})
finally:
    protocol.stopped.set();executor.shutdown();node.destroy_node();rclpy.shutdown(context=ros)
