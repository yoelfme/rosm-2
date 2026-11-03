"""Native publisher of a 640x480 rgb8 Image on /camera/image_raw at 20 Hz,
volatile like a camera, and a String on /text at 10 Hz (#227)."""
import argparse
import json

import rclpy
from rclpy.executors import ExternalShutdownException
from sensor_msgs.msg import Image
from std_msgs.msg import String

p = argparse.ArgumentParser()
p.add_argument('--name', required=True)
a = p.parse_args()
rclpy.init(args=[])
node = rclpy.create_node(a.name)
camera = node.create_publisher(Image, '/camera/image_raw', 10)
text = node.create_publisher(String, '/text', 10)
# Every pixel is r=200, g=100, b=50, so a swapped channel shows.
image = Image(height=480, width=640, encoding='rgb8', step=640*3, data=bytes([200, 100, 50])*(640*480))
image.header.frame_id = 'camera'


def frame():
    image.header.stamp = node.get_clock().now().to_msg()
    camera.publish(image)


node.create_timer(.05, frame)
node.create_timer(.1, lambda: text.publish(String(data='tick')))
print(json.dumps({'ready': True, 'name': a.name}), flush=True)
try:
    rclpy.spin(node)
except (KeyboardInterrupt, ExternalShutdownException):
    pass
