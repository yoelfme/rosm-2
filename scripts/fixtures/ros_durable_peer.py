"""Native publisher with a chosen durability for the preview durability check (#138).

It publishes `--text` once before it reports ready, then again every
`--period` seconds, or never again when the period is 0.
"""
import argparse
import json

import rclpy
from rclpy.executors import ExternalShutdownException
from rclpy.qos import DurabilityPolicy, QoSProfile
from std_msgs.msg import String

p = argparse.ArgumentParser()
p.add_argument('--name', required=True)
p.add_argument('--topic', required=True)
p.add_argument('--durability', choices=['transient_local', 'volatile'], required=True)
p.add_argument('--text', required=True)
p.add_argument('--period', type=float, default=0)
a = p.parse_args()
rclpy.init(args=[])
node = rclpy.create_node(a.name)
durability = DurabilityPolicy.TRANSIENT_LOCAL if a.durability == 'transient_local' else DurabilityPolicy.VOLATILE
publisher = node.create_publisher(String, a.topic, QoSProfile(depth=1, durability=durability))
message = String(data=a.text)
publisher.publish(message)
if a.period:
    node.create_timer(a.period, lambda: publisher.publish(message))
print(json.dumps({'ready': True, 'name': a.name}), flush=True)
try:
    rclpy.spin(node)
except (KeyboardInterrupt, ExternalShutdownException):
    pass
