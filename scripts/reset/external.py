"""Ordinary independent native ROS publisher used only by the real reset check."""
import json
import os
import sys
import time
import rclpy
from rclpy.executors import ExternalShutdownException
from std_msgs.msg import String

rclpy.init(args=[])
node = rclpy.create_node('independent_reset_peer')
publisher = node.create_publisher(String, sys.argv[1], 10)
sequence = 0

def publish():
    global sequence
    sequence += 1
    publisher.publish(String(data=json.dumps({'pid':os.getpid(),'sequence':sequence,'wall_ns':time.time_ns()})))
node.create_timer(.05,publish)
print(json.dumps({'ready':True,'pid':os.getpid()}),flush=True)
try:
    rclpy.spin(node)
except (KeyboardInterrupt,ExternalShutdownException):
    pass
finally:
    node.destroy_node()
    if rclpy.ok(): rclpy.shutdown()
