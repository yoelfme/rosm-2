"""Ordinary native ROS program: no ROSM protocol or supervision logic."""
import json
import rclpy
from rclpy.executors import ExternalShutdownException
from std_msgs.msg import String

rclpy.init(args=[])
node = rclpy.create_node('reset_owned_program')
publisher = node.create_publisher(String, '/reset_probe/data', 10)
command = 'none'
count = 0

def receive(message):
    global command
    if command == 'none': print('native external command received '+message.data,flush=True)
    command = message.data

def publish():
    global count
    count += 1
    publisher.publish(String(data=json.dumps({'sample':count,'command':command})))

node.create_subscription(String, '/reset_probe/command', receive, 10)
node.create_timer(.05, publish)
print('native ROS user program ready', flush=True)
try:
    rclpy.spin(node)
except (KeyboardInterrupt, ExternalShutdownException):
    pass
finally:
    node.destroy_node()
    if rclpy.ok(): rclpy.shutdown()
