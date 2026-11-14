#!/usr/bin/env python3
"""Actual Jazzy message adapter. This process imports no Gazebo library."""
from collections import deque
import hashlib
import json
import os
from pathlib import Path
import queue
import sys
import time

source=json.loads(Path(sys.argv[1]).read_text())
config=source['config'];resolved=source['resolved'];selection=resolved['selection']
prefix=Path(selection['runtime_prefix'])
policy=source.get('adapter_policy')
expected_policy={'ros_publication_mode':'ASYNCHRONOUS','published_counter':'native_api_accepted'}
# The shared-memory segment of the bridge's own profile (#247): at least 1 MiB, so a 640x480 rgb8 frame fits.
segment=policy.get('shm_segment_bytes') if isinstance(policy,dict) else None
if type(segment) is not int or segment<1<<20 or {k:v for k,v in policy.items() if k!='shm_segment_bytes'}!=expected_policy or os.environ.get('RMW_FASTRTPS_PUBLICATION_MODE')!=policy['ros_publication_mode']:
    raise ValueError('bridge ROS publication policy mismatch')
# The selected context is sanitized; reject manual launch overrides that can
# change the effective middleware policy behind its retained provenance.
if os.environ.get('SKIP_DEFAULT_XML')!='1' or os.environ.get('RMW_FASTRTPS_USE_QOS_FROM_XML','0') not in ('','0') or any(os.environ.get(key) for key in ('FASTRTPS_DEFAULT_PROFILES_FILE','FASTDDS_DEFAULT_PROFILES_FILE','FASTDDS_ENVIRONMENT_FILE','FASTDDS_BUILTIN_TRANSPORTS')):
    raise ValueError('bridge ROS publication policy rejects middleware profile overrides')
# Only after that check: the bridge's own profile, Fast DDS's default transports (shared memory, then UDPv4)
# with a segment the policy sizes. The default 512 KiB segment cannot hold a 921,600-byte image, which then
# crosses as UDP fragments: about 24 ms to a subscriber instead of 6, and the gaps of #247.
profile=Path(config['evidence'])/'ros-profile.xml'
profile.write_text(f'''<?xml version="1.0" encoding="UTF-8"?>
<profiles xmlns="http://www.eprosima.com/XMLSchemas/fastRTPS_Profiles">
 <transport_descriptors>
  <transport_descriptor><transport_id>bridge_shm</transport_id><type>SHM</type><segment_size>{segment}</segment_size></transport_descriptor>
  <transport_descriptor><transport_id>bridge_udp</transport_id><type>UDPv4</type></transport_descriptor>
 </transport_descriptors>
 <participant profile_name="rosm_bridge" is_default_profile="true"><rtps>
  <userTransports><transport_id>bridge_shm</transport_id><transport_id>bridge_udp</transport_id></userTransports>
  <useBuiltinTransports>false</useBuiltinTransports>
 </rtps></participant>
</profiles>
''')
os.environ['FASTRTPS_DEFAULT_PROFILES_FILE']=str(profile)  # the name Fast DDS 2.x reads
sys.path.insert(0,str(Path(__file__).resolve().parent))
sys.path[:0]=[str(Path(p)/'lib/python3.12/site-packages') for p in selection['overlays']]+[str(prefix/'lib/python3.12/site-packages')]
from common import Protocol,MAX_BATCH,BULK_KINDS,COMMAND_KINDS,DropLog,keep_last
import bulk
import convert
for relative,expected in resolved['effective']['runtime_artifacts'].items():
    if hashlib.sha256((prefix/relative).read_bytes()).hexdigest()!=expected:
        raise ValueError('selected native ROS artifact changed: '+relative)
import rclpy
from rclpy.executors import SingleThreadedExecutor
from rclpy.context import Context
from rclpy.qos import QoSProfile,ReliabilityPolicy,HistoryPolicy,DurabilityPolicy
from rclpy.utilities import get_rmw_implementation_identifier
from geometry_msgs.msg import PoseStamped,Twist,TwistStamped
from sensor_msgs.msg import CameraInfo,Image,Imu,JointState,LaserScan,NavSatFix,PointCloud2
from std_msgs.msg import Int32,String
from rosgraph_msgs.msg import Clock
from nav_msgs.msg import Odometry
from tf2_msgs.msg import TFMessage
from rosidl_runtime_py import set_message_fields
MESSAGES={'clock':Clock,'pose':PoseStamped,'imu':Imu,'odometry':Odometry,'tf':TFMessage,'joint_state':JointState,'laser_scan':LaserScan,'image':Image,
          'camera_info':CameraInfo,'point_cloud2':PointCloud2,'nav_sat_fix':NavSatFix,'twist':Twist,'twist_stamped':TwistStamped,'int32':Int32,'string':String,'int32_to_ros':Int32}
if not Path(rclpy.__file__).resolve().is_relative_to(prefix):
    raise ValueError('rclpy shadowed outside selected ROS closure')
ros=Context();rclpy.init(args=[],context=ros,domain_id=selection['domain'])
node=rclpy.create_node('rosm_bridge_'+resolved['identity']['context_id'][4:16],context=ros,use_global_arguments=False,enable_rosout=False)
if get_rmw_implementation_identifier()!='rmw_fastrtps_cpp':
    raise ValueError('bridge requires selected Fast DDS middleware')
queues={m['id']:deque() for m in config['mappings']['mappings']}
counters={m['id']:{'received':0,'published':0,'dropped':0,'pending':0,'capacity':m['qos']['depth'],'reliability':m['qos']['reliability'],**({'historical':0} if m['kind'] in BULK_KINDS else {})} for m in config['mappings']['mappings']}
publishers={};subscriptions=[]
# The rings the session created (#213); it unlinks them after the first exchange is answered, so they are mapped here, before the loop.
rings={m['id']:bulk.Ring(source['rings'][m['id']],m) for m in config['mappings']['mappings'] if m['kind'] in BULK_KINDS}
drops=DropLog()

def callback(mapping,message):
    key=mapping['id'];stat=counters[key];stat['received']+=1
    if mapping['kind'] in ('int32','string'):values={'data':message.data}
    else:
        twist=message.twist if mapping['kind']=='twist_stamped' else message
        values={'linear':[twist.linear.x,twist.linear.y,twist.linear.z],
                'angular':[twist.angular.x,twist.angular.y,twist.angular.z]}
    packet=protocol.packet({'mapping':key,'sequence':stat['received'],'stamp_ns':None,'data':values})
    # Command paths are reliable; a full queue drops its oldest command, counted and logged (#311).
    if keep_last(queues[key],packet,mapping['qos']['depth']):
        stat['dropped']+=1;drops.drop(key,mapping['qos']['depth'],stat['dropped'])

for mapping in config['mappings']['mappings']:
    qos=QoSProfile(history=HistoryPolicy.KEEP_LAST,depth=mapping['qos']['depth'],
                   reliability=ReliabilityPolicy.RELIABLE if mapping['qos']['reliability']=='reliable' else ReliabilityPolicy.BEST_EFFORT,
                   durability=DurabilityPolicy.VOLATILE)
    if mapping['kind'] in COMMAND_KINDS:
        subscriptions.append(node.create_subscription(MESSAGES[mapping['kind']],mapping['ros_topic'],lambda msg,m=mapping:callback(m,msg),qos))
    else:
        publishers[mapping['id']]=node.create_publisher(MESSAGES[mapping['kind']],mapping['ros_topic'],qos)

def vector(target,values):
    target.x,target.y,target.z=map(float,values)
def quaternion(target,values):
    target.x,target.y,target.z,target.w=map(float,values)

def message(mapping,packet):
    kind=mapping['kind'];data=packet['data'];msg=MESSAGES[kind]()
    if kind=='laser_scan':set_message_fields(msg,convert.laser_scan(mapping,packet,rings[mapping['id']].read(data)))
    elif kind=='image':set_message_fields(msg,convert.image(mapping,packet,rings[mapping['id']].read(data)))
    elif kind=='odometry':set_message_fields(msg,convert.odometry(mapping,packet))
    elif kind=='tf':set_message_fields(msg,convert.tf(mapping,packet))
    elif kind=='joint_state':set_message_fields(msg,convert.joint_state(mapping,packet))
    elif kind=='point_cloud2':set_message_fields(msg,convert.point_cloud2(mapping,packet,rings[mapping['id']].read(data)))
    elif kind=='camera_info':set_message_fields(msg,convert.camera_info(mapping,packet))
    elif kind=='nav_sat_fix':set_message_fields(msg,convert.nav_sat_fix(mapping,packet))
    elif kind=='int32_to_ros':msg.data=data['data']  # std_msgs/Int32 has no header (#330)
    else:
        stamp=msg.clock if kind=='clock' else msg.header.stamp
        stamp.sec,stamp.nanosec=divmod(packet['stamp_ns'],1_000_000_000)
        if kind!='clock':msg.header.frame_id=convert.frame(mapping,packet)
        if kind=='pose':vector(msg.pose.position,data['position']);quaternion(msg.pose.orientation,data['orientation'])
        if kind=='imu':
            quaternion(msg.orientation,data['orientation']);vector(msg.angular_velocity,data['angular_velocity']);vector(msg.linear_acceleration,data['linear_acceleration'])
            # Native Gazebo IMU message has no covariance. ROS all-zero covariance means unknown.
    return msg

def publish(packet):
    mapping=protocol.validate(packet,('clock','pose','imu','odometry','tf','joint_state','laser_scan','image','camera_info','point_cloud2','nav_sat_fix','int32_to_ros'));key=mapping['id']
    if mapping['kind'] in BULK_KINDS:
        # Published or historical (#216), the lease goes back on the next exchange.
        queues[key].append(protocol.packet(bulk.consume(packet,protocol.identity['run']['generation'],counters[key],lambda sample:publishers[key].publish(message(mapping,sample)))));return
    publishers[key].publish(message(mapping,packet));counters[key]['published']+=1

executor=SingleThreadedExecutor(context=ros);executor.add_node(node)
# Hello comes after the rclpy import and init, inside the owner's startup budget (#224), so the
# heartbeats start once the GIL-holding native loading is over; readiness still requires an exchange.
protocol=Protocol(config,'bridge_ros',{'runtime_lock_sha256':resolved['runtime_lock_sha256'],
    'python':sys.version.split()[0],'selected_prefix':str(prefix),
    'bridge_schema':'1;SI;clock,pose,imu,twist,odometry,tf,joint_state,laser_scan,image,twist_stamped,camera_info,point_cloud2,int32,string,nav_sat_fix,int32_to_ros',
    'ros_publication_mode':os.environ['RMW_FASTRTPS_PUBLICATION_MODE'],
    'published_counter':policy['published_counter'],'shm_segment_bytes':str(segment)})
try:
    while not protocol.stopped.is_set():
        executor.spin_once(timeout_sec=.001)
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
        protocol.complete(request,{'packets':outgoing,'counters':counters,'state':'connected','pid':os.getpid(),'publication_mode':os.environ['RMW_FASTRTPS_PUBLICATION_MODE'],'published_counter':policy['published_counter']})
finally:
    protocol.stopped.set();executor.shutdown();node.destroy_node();rclpy.shutdown(context=ros)
