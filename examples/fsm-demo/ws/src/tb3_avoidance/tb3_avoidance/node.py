"""tb3_avoidance_node: the lab's three-state obstacle avoider, complete.

Mirrors robotica-PIA `fsm_demo/fsm_demo/fsm_demo_node.py` (commit 9d5f4d9):
the same states, constants, topics, 10 Hz timer and transition rules, so a
student can compare it with their own file line by line. Written fresh for
ROSM-2; the two deliberate differences are the /scan subscription, which
uses sensor-data QoS because ROSM-2's bridge publishes the scan best effort,
and the shutdown path, which handles SIGINT and SIGTERM itself so the zero
twist is published before rclpy shuts the context down.

        FORWARD --obstacle--> BACK --BACK_DURATION--> LEFT
           ^                                            |
           +----------------- TURN_DURATION ------------+

Subscribes  /scan     sensor_msgs/LaserScan
Publishes   /cmd_vel  geometry_msgs/Twist
"""
import signal
import time
from enum import Enum, auto

import rclpy
from geometry_msgs.msg import Twist
from rclpy.node import Node
from rclpy.qos import qos_profile_sensor_data
from rclpy.signals import SignalHandlerOptions
from sensor_msgs.msg import LaserScan

from tb3_avoidance.sector import min_forward_range


class State(Enum):
    FORWARD = auto()  # drive straight ahead (the initial state)
    BACK = auto()  # reverse for BACK_DURATION seconds
    LEFT = auto()  # rotate left for TURN_DURATION seconds


# The lab's constants. Units: m, m/s, rad/s, s.
FORWARD_SPEED = 0.15  # linear.x while going forward
BACK_SPEED = 0.10  # linear.x magnitude while reversing (published negative)
TURN_SPEED = 0.50  # angular.z while rotating left
BACK_DURATION = 2.0  # time in BACK
TURN_DURATION = 2.0  # time in LEFT
OBSTACLE_THRESHOLD = 0.50  # FORWARD -> BACK when the forward sector is nearer


class AvoidanceNode(Node):
    def __init__(self):
        super().__init__('tb3_avoidance_node')
        self._cmd_pub = self.create_publisher(Twist, '/cmd_vel', 10)
        # Sensor-data QoS (best effort): ROSM-2's bridge publishes /scan best
        # effort, and a reliable subscription would never match it.
        self.create_subscription(
            LaserScan, '/scan', self._scan_callback, qos_profile_sensor_data)
        self._state = State.FORWARD
        self._latest_scan = None
        # Timers and these stamps follow the node clock, so with
        # `use_sim_time:=true` the durations run on the simulation's /clock.
        self._state_start_time = self.get_clock().now()
        self.create_timer(0.1, self._timer_callback)
        self.get_logger().info('tb3_avoidance_node ready, waiting for the first /scan')

    def _scan_callback(self, msg):
        self._latest_scan = msg

    def _timer_callback(self):
        if self._latest_scan is None:
            return
        min_front = min_forward_range(self._latest_scan.ranges)
        if self._state == State.FORWARD:
            if min_front < OBSTACLE_THRESHOLD:
                self.stop()
                self._transition_to(State.BACK, min_front)
            else:
                self._publish_velocity(FORWARD_SPEED, 0.0)
        elif self._state == State.BACK:
            self._publish_velocity(-BACK_SPEED, 0.0)
            if self._elapsed() >= BACK_DURATION:
                self._transition_to(State.LEFT, min_front)
        elif self._state == State.LEFT:
            self._publish_velocity(0.0, TURN_SPEED)
            if self._elapsed() >= TURN_DURATION:
                self._transition_to(State.FORWARD, min_front)

    def _elapsed(self):
        return (self.get_clock().now() - self._state_start_time).nanoseconds * 1e-9

    def _publish_velocity(self, linear_x, angular_z):
        msg = Twist()
        msg.linear.x = float(linear_x)
        msg.angular.z = float(angular_z)
        self._cmd_pub.publish(msg)

    def stop(self):
        """Publish the zero twist: the robot stays where it is."""
        self._publish_velocity(0.0, 0.0)

    def _transition_to(self, new_state, min_front):
        self.get_logger().info(
            f'{self._state.name} -> {new_state.name} (min {min_front:.2f} m)')
        self._state = new_state
        self._state_start_time = self.get_clock().now()


def main(args=None):
    # rclpy's own handler would shut the context down before the zero twist
    # could go out, so the signals only end the spin loop here. ROSM-2's Stop
    # sends SIGINT, then SIGTERM.
    rclpy.init(args=args, signal_handler_options=SignalHandlerOptions.NO)
    running = True

    def end(_signum, _frame):
        nonlocal running
        running = False

    signal.signal(signal.SIGINT, end)
    signal.signal(signal.SIGTERM, end)
    node = AvoidanceNode()
    try:
        while running and rclpy.ok():
            rclpy.spin_once(node, timeout_sec=0.1)
    finally:
        node.stop()
        # rmw_fastrtps publishes asynchronously: give the sample time to leave
        # before the publisher is destroyed with the node.
        time.sleep(0.2)
        node.get_logger().info('stopped: zero twist published')
        node.destroy_node()
        rclpy.shutdown()


if __name__ == '__main__':
    main()
