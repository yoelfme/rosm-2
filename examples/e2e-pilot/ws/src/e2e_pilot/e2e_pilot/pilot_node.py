"""pilot_node: camera image in, Twist out, through an ONNX model (see README)."""
import os
import signal
import sys

import onnxruntime as ort
import rclpy
from ament_index_python.packages import get_package_share_directory
from geometry_msgs.msg import Twist
from rclpy.duration import Duration
from rclpy.node import Node
from rclpy.qos import qos_profile_sensor_data, QoSProfile, ReliabilityPolicy
from rclpy.qos_overriding_options import QoSOverridingOptions
from rclpy.signals import SignalHandlerOptions
from sensor_msgs.msg import Image

from e2e_pilot.pilot import predict


class PilotNode(Node):

    def __init__(self):
        super().__init__('pilot_node')
        default_model = os.path.join(
            get_package_share_directory('e2e_pilot'), 'models', 'pilotnet.onnx')
        image_topic = self.declare_parameter('image_topic', '/f1/camera/image_raw').value
        cmd_vel_topic = self.declare_parameter('cmd_vel_topic', '/f1/cmd_vel').value
        model_path = self.declare_parameter('model_path', default_model).value
        # 0.0 means no limit.
        self.max_v = self.declare_parameter('max_v', 0.0).value

        if not os.path.isfile(model_path):
            raise FileNotFoundError(f'model_path {model_path!r} is not a file; set model_path')
        self.session = ort.InferenceSession(model_path, providers=['CPUExecutionProvider'])
        self.get_logger().info(
            f'loaded {model_path} with onnxruntime providers {self.session.get_providers()}')

        self.cmd_vel = self.create_publisher(Twist, cmd_vel_topic, 10)
        # Depth 1: the callback blocks during inference, so frames that arrive
        # meanwhile replace each other and only the newest one is run next.
        qos = QoSProfile(
            history=qos_profile_sensor_data.history,
            depth=1,
            reliability=ReliabilityPolicy.RELIABLE,
            durability=qos_profile_sensor_data.durability)
        # Reliable, not best effort: best effort loses most 640x480 images on a
        # Mac's loopback (#214). qos_overrides parameters can still change it.
        self.create_subscription(
            Image, image_topic, self.on_image, qos,
            qos_overriding_options=QoSOverridingOptions.with_default_policies())

    def on_image(self, msg):
        try:
            v, w = predict(self.session, msg, self.max_v)
        except ValueError as error:
            self.get_logger().error(f'refusing images: {error}', once=True)
            return
        twist = Twist()
        twist.linear.x = v
        twist.angular.z = w
        self.cmd_vel.publish(twist)

    def stop(self):
        self.cmd_vel.publish(Twist())
        # Without the wait, destroy_node can drop the sample before it leaves.
        self.cmd_vel.wait_for_all_acked(Duration(seconds=1))


def main():
    # rclpy's own handlers shut the context down before we could publish the
    # zero Twist, so SIGINT and SIGTERM raise KeyboardInterrupt here instead.
    # SIGINT is set too: Python keeps it ignored when the parent ignored it.
    signal.signal(signal.SIGINT, signal.default_int_handler)
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    rclpy.init(signal_handler_options=SignalHandlerOptions.NO)
    try:
        node = PilotNode()
    except FileNotFoundError as error:
        rclpy.logging.get_logger('pilot_node').fatal(str(error))
        rclpy.try_shutdown()
        sys.exit(1)
    try:
        # A bounded wait returns to Python, so the signal handlers above can run.
        while True:
            rclpy.spin_once(node, timeout_sec=0.1)
    except KeyboardInterrupt:
        pass
    finally:
        node.stop()
        node.get_logger().info('published a zero Twist; exiting')
        node.destroy_node()
        rclpy.try_shutdown()
