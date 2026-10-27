"""Native publisher of a LaserScan with infinite ranges on /scan (#104, #170).

It also publishes `--extra` String topics /rate_00, /rate_01 ... so the
observer can be asked for more rate subscriptions than it keeps.
"""
import argparse
import json
import math

import rclpy
from rclpy.executors import ExternalShutdownException
from sensor_msgs.msg import LaserScan
from std_msgs.msg import String

p = argparse.ArgumentParser()
p.add_argument('--name', required=True)
p.add_argument('--extra', type=int, default=0)
p.add_argument('--period', type=float, default=.1)
a = p.parse_args()
rclpy.init(args=[])
node = rclpy.create_node(a.name)
scan = node.create_publisher(LaserScan, '/scan', 10)
extras = [node.create_publisher(String, f'/rate_{i:02}', 10) for i in range(a.extra)]
message = LaserScan(angle_min=-1.5, angle_max=1.5, angle_increment=.75, range_min=.1, range_max=3.5,
                    ranges=[math.inf, 1.28, -math.inf, math.nan, math.inf])


def tick():
    scan.publish(message)
    for extra in extras:
        extra.publish(String(data='tick'))


node.create_timer(a.period, tick)
print(json.dumps({'ready': True, 'name': a.name}), flush=True)
try:
    rclpy.spin(node)
except (KeyboardInterrupt, ExternalShutdownException):
    pass
