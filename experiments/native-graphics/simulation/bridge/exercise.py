"""Ordinary rclpy command/sensor exercise. It knows no Gazebo APIs or pipe protocol."""
from pathlib import Path
import json
import sys
import time

import rclpy
from rclpy.node import Node
from rclpy.parameter import Parameter
from rclpy.qos import qos_profile_sensor_data, QoSProfile, ReliabilityPolicy
from sensor_msgs.msg import LaserScan, JointState
from rosgraph_msgs.msg import Clock
from std_msgs.msg import Float64

def main():
    output = Path(sys.argv[1])
    rclpy.init(args=[])
    node = Node('rosm_ordinary_python_exercise', parameter_overrides=[Parameter('use_sim_time',value=True)])
    publisher = node.create_publisher(Float64, '/probe/joint_velocity', 10)
    data = {'commands': [], 'scans': [], 'joints': [], 'clocks': [], 'timer_times': []}
    def timestamp(t): return t.sec+t.nanosec*1e-9
    def scan(msg):
        data['scans'].append({'time':timestamp(msg.header.stamp), 'frame':msg.header.frame_id,
            'count':len(msg.ranges), 'center':msg.ranges[len(msg.ranges)//2], 'angle_min':msg.angle_min,
            'angle_max':msg.angle_max, 'angle_increment':msg.angle_increment, 'scan_time':msg.scan_time,
            'range_min':msg.range_min, 'range_max':msg.range_max})
    def joint(msg):
        data['joints'].append({'time':timestamp(msg.header.stamp), 'position':msg.position[0],
                              'velocity':msg.velocity[0], 'node_time':node.get_clock().now().nanoseconds*1e-9})
    def clock(msg): data['clocks'].append(timestamp(msg.clock))
    def tick():
        now = node.get_clock().now().nanoseconds*1e-9
        value = 0.75 if 1 <= now < 3 else (-0.5 if 3 <= now < 5 else 0.0)
        publisher.publish(Float64(data=value))
        data['commands'].append({'time':now,'value':value})
        data['timer_times'].append(now)
    node.create_subscription(LaserScan, '/probe/scan', scan, qos_profile_sensor_data)
    node.create_subscription(JointState, '/probe/joint_states', joint, qos_profile_sensor_data)
    node.create_subscription(Clock, '/clock', clock, QoSProfile(depth=1, reliability=ReliabilityPolicy.BEST_EFFORT))
    node.create_timer(0.05,tick)
    print('READY',flush=True)
    deadline = time.monotonic()+(float(sys.argv[2]) if len(sys.argv)>2 else 50)
    try:
        while rclpy.ok() and time.monotonic()<deadline:
            rclpy.spin_once(node,timeout_sec=0.05)
            if data['clocks'] and data['clocks'][-1] >= 7.5: break
    finally:
        data['use_sim_time'] = node.get_parameter('use_sim_time').value
        data['final_node_time'] = node.get_clock().now().nanoseconds*1e-9
        output.write_text(json.dumps(data,indent=2,allow_nan=False)+'\n')
        node.destroy_node()
        rclpy.shutdown()

if __name__ == '__main__': main()
