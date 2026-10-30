"""follower: steer on the red line's centroid, stop after one lap (lap gate, #231)."""
import math
import signal
import sys

import numpy as np
import rclpy
from geometry_msgs.msg import Twist
from nav_msgs.msg import Odometry
from rclpy.duration import Duration
from rclpy.node import Node
from rclpy.qos import qos_profile_sensor_data, QoSProfile, ReliabilityPolicy
from rclpy.signals import SignalHandlerOptions
from sensor_msgs.msg import Image

V_MIN, W_MAX = 4.0, 2.5  # the dataset's range (#231)
A_MAX = 8.0  # lateral v*|w| limit: run 1 rolled the car over at kp 3 (#231)
BAND = slice(250, 330)  # rows just under the horizon (~240): look ahead


class Follower(Node):

    def __init__(self):
        super().__init__('line_follower')
        self.kp = self.declare_parameter('kp', 1.5).value
        self.kd = self.declare_parameter('kd', 0.5).value
        self.max_sim = self.declare_parameter('max_sim_s', 600.0).value
        # 5, not the dataset's 7: at 7 the car overshoots Montmelo's first hairpin (#231).
        self.v_max = self.declare_parameter('v_max', 5.0).value
        self.cmd = self.create_publisher(Twist, '/f1/cmd_vel', 10)
        image_qos = QoSProfile(history=qos_profile_sensor_data.history, depth=1,
                               reliability=ReliabilityPolicy.RELIABLE,
                               durability=qos_profile_sensor_data.durability)
        self.create_subscription(Image, '/f1/camera/image_raw', self.on_image, image_qos)
        self.create_subscription(Odometry, '/f1/odom', self.on_odom, qos_profile_sensor_data)
        self.w, self.err, self.done = 0.0, 0.0, None
        self.start = self.last = self.t0 = None
        self.path, self.left, self.misses = 0.0, False, 0
        self.check = None  # (sim time, path) of the last stuck check
        self.logged = 0.0

    def on_image(self, msg):
        if self.done is not None:
            return
        rows = np.frombuffer(bytes(msg.data), np.uint8).reshape(msg.height, msg.step)
        px = rows[BAND, :msg.width * 3].reshape(-1, msg.width, 3).astype(np.int16)
        r, g, b = (px[..., 0], px[..., 1], px[..., 2]) if msg.encoding == 'rgb8' else (px[..., 2], px[..., 1], px[..., 0])
        cols = np.nonzero((r > 150) & (g < 80) & (b < 80))[1]
        if cols.size:
            err = (cols.mean() - msg.width / 2) / (msg.width / 2)
            # Line right of center -> turn right (negative z).
            v = float(np.clip(self.v_max - 6.0 * abs(err), V_MIN, self.v_max))
            w_max = min(W_MAX, A_MAX / v)
            self.w = float(np.clip(-self.kp * err - self.kd * (err - self.err), -w_max, w_max))
            self.err = err
        else:
            # Line lost: keep turning the same way, slowly.
            self.misses += 1
            v = V_MIN
        self.publish(v, self.w)

    def on_odom(self, msg):
        if self.done is not None:
            return
        t = msg.header.stamp.sec + msg.header.stamp.nanosec * 1e-9
        p = (msg.pose.pose.position.x, msg.pose.pose.position.y)
        if self.start is None:
            self.start, self.last, self.t0, self.check = p, p, t, (t, 0.0)
            self.get_logger().info(f'start x={p[0]:.2f} y={p[1]:.2f} sim={t:.2f}')
            return
        self.path += math.dist(p, self.last)
        self.last = p
        home = math.dist(p, self.start)
        q = msg.pose.pose.orientation
        roll = math.atan2(2 * (q.w * q.x + q.y * q.z), 1 - 2 * (q.x * q.x + q.y * q.y))
        if t - self.logged > 5.0:
            self.logged = t
            self.get_logger().info(f'at x={p[0]:.1f} y={p[1]:.1f} sim={t - self.t0:.1f}s path={self.path:.1f}m roll={roll:.2f} w={self.w:.2f}')
        self.left = self.left or home > 10.0
        if abs(roll) > 0.6:
            self.finish(2, f'ROLLED at x={p[0]:.1f} y={p[1]:.1f} sim={t - self.t0:.1f}s path={self.path:.1f}m roll={roll:.2f}')
        elif self.left and home < 3.0 and self.path > 50.0:
            self.finish(0, f'LAP sim={t - self.t0:.2f}s path={self.path:.1f}m lost_frames={self.misses}')
        elif t - self.t0 > self.max_sim:
            self.finish(2, f'NO LAP after sim={t - self.t0:.0f}s at x={p[0]:.1f} y={p[1]:.1f} path={self.path:.1f}m')
        elif t - self.check[0] > 8.0:
            if t - self.t0 > 3.0 and self.path - self.check[1] < 0.3 * 8.0:
                self.finish(2, f'STUCK at x={p[0]:.1f} y={p[1]:.1f} sim={t - self.t0:.1f}s path={self.path:.1f}m')
            self.check = (t, self.path)

    def publish(self, v, w):
        twist = Twist()
        twist.linear.x, twist.angular.z = v, w
        self.cmd.publish(twist)

    def finish(self, code, line):
        self.done = code
        (self.get_logger().info if code == 0 else self.get_logger().error)(line)
        self.stop()

    def stop(self):
        self.publish(0.0, 0.0)
        self.cmd.wait_for_all_acked(Duration(seconds=1))


def main():
    # As in e2e_pilot's pilot_node: Ctrl-C/Stop publish a zero Twist before exit.
    signal.signal(signal.SIGINT, signal.default_int_handler)
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    rclpy.init(signal_handler_options=SignalHandlerOptions.NO)
    node = Follower()
    try:
        while node.done is None:
            rclpy.spin_once(node, timeout_sec=0.1)
    except KeyboardInterrupt:
        node.stop()
    code = node.done or 0
    node.destroy_node()
    rclpy.try_shutdown()
    sys.exit(code)
