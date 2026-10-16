"""Disposable adapter, running only in the independently validated ROS environment."""
import json
import queue
import sys
import threading
import time

import rclpy
from rclpy.node import Node
from rclpy.qos import qos_profile_sensor_data, QoSProfile, ReliabilityPolicy
from sensor_msgs.msg import LaserScan, JointState
from rosgraph_msgs.msg import Clock
from std_msgs.msg import Float64

def main():
    rclpy.init(args=[])
    node = Node('rosm_disposable_bridge')
    scan_pub = node.create_publisher(LaserScan, '/probe/scan', qos_profile_sensor_data)
    clock_pub = node.create_publisher(Clock, '/clock', QoSProfile(depth=1, reliability=ReliabilityPolicy.BEST_EFFORT))
    joint_pub = node.create_publisher(JointState, '/probe/joint_states', qos_profile_sensor_data)
    def command(msg): print(json.dumps({'data': msg.data}), flush=True)
    node.create_subscription(Float64, '/probe/joint_velocity', command, 10)
    incoming = queue.Queue(maxsize=512)
    def read():
        try:
            for line in sys.stdin:
                incoming.put(json.loads(line), timeout=2)
        finally:
            incoming.put(None, timeout=2)
    threading.Thread(target=read, daemon=True).start()
    print(json.dumps({'kind':'ready'}), file=sys.stderr, flush=True)
    deadline = time.monotonic()+(float(sys.argv[1]) if len(sys.argv)>1 else 60)
    alive = True
    try:
        while alive and time.monotonic()<deadline and rclpy.ok():
            rclpy.spin_once(node, timeout_sec=0.001)
            for _ in range(128):
                try: item = incoming.get_nowait()
                except queue.Empty: break
                if item is None:
                    alive = False
                    break
                kind = item.get('kind')
                if kind == 'clock':
                    msg = Clock()
                    msg.clock.sec, msg.clock.nanosec = item['sec'], item['nsec']
                    clock_pub.publish(msg)
                elif kind == 'scan':
                    msg = LaserScan()
                    msg.header.stamp.sec, msg.header.stamp.nanosec = item['sec'], item['nsec']
                    msg.header.frame_id = 'probe_lidar'
                    msg.angle_min, msg.angle_max, msg.angle_increment = item['angle_min'], item['angle_max'], item['angle_step']
                    msg.range_min, msg.range_max = item['range_min'], item['range_max']
                    msg.scan_time = 0.1
                    msg.time_increment = 0.0
                    msg.ranges = [float(v) if v is not None else float('inf') for v in item['ranges']]
                    msg.intensities = [float(v) if v is not None else 0.0 for v in item['intensities']]
                    scan_pub.publish(msg)
                elif kind == 'joint':
                    msg = JointState()
                    msg.header.stamp.sec, msg.header.stamp.nanosec = item['sec'], item['nsec']
                    msg.name, msg.position, msg.velocity = ['hinge'], [item['position']], [item['velocity']]
                    joint_pub.publish(msg)
    finally:
        node.destroy_node()
        rclpy.shutdown()

if __name__ == '__main__': main()
