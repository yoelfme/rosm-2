"""Native publisher of a 640x480 rgb8 Image on /camera/image_raw at 20 Hz,
volatile like a camera, and a String on /text at 10 Hz (#227). With
--stop-after the camera stops publishing that many seconds after its first
subscriber and keeps its endpoint, a publisher that has stopped (#230). With
--cloud it also publishes a 2048-point PointCloud2 on /points at 10 Hz, whose
64 KiB of bytes exceed the observer's channel (#322)."""
import argparse
import json
import time

import rclpy
from rclpy.executors import ExternalShutdownException
from sensor_msgs.msg import Image, PointCloud2, PointField
from std_msgs.msg import String

p = argparse.ArgumentParser()
p.add_argument('--name', required=True)
p.add_argument('--stop-after', type=float)
p.add_argument('--cloud', action='store_true')
a = p.parse_args()
rclpy.init(args=[])
node = rclpy.create_node(a.name)
camera = node.create_publisher(Image, '/camera/image_raw', 10)
text = node.create_publisher(String, '/text', 10)
# Every pixel is r=200, g=100, b=50, so a swapped channel shows.
image = Image(height=480, width=640, encoding='rgb8', step=640*3, data=bytes([200, 100, 50])*(640*480))
image.header.frame_id = 'camera'


stop_at = None


def frame():
    global stop_at
    if a.stop_after is not None and camera.get_subscription_count():
        stop_at = stop_at or time.monotonic()+a.stop_after
    if stop_at is not None and time.monotonic() >= stop_at:
        return
    image.header.stamp = node.get_clock().now().to_msg()
    camera.publish(image)


node.create_timer(.05, frame)
node.create_timer(.1, lambda: text.publish(String(data='tick')))
if a.cloud:
    points = node.create_publisher(PointCloud2, '/points', 10)
    cloud = PointCloud2(height=1, width=2048, point_step=32, row_step=2048*32, is_dense=True, data=bytes(2048*32),
                        fields=[PointField(name=n, offset=o, datatype=PointField.FLOAT32, count=1) for n, o in (('x', 0), ('y', 4), ('z', 8))])
    cloud.header.frame_id = 'lidar'

    def publish_cloud():
        cloud.header.stamp = node.get_clock().now().to_msg()
        points.publish(cloud)
    node.create_timer(.1, publish_cloud)
print(json.dumps({'ready': True, 'name': a.name}), flush=True)
try:
    rclpy.spin(node)
except (KeyboardInterrupt, ExternalShutdownException):
    pass
