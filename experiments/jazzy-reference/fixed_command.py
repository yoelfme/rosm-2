#!/usr/bin/env python3
"""Fixed stimulus for process/reset observations. No sensor-driven control logic."""
import rclpy
from rclpy.node import Node
from rclpy.parameter import Parameter
from geometry_msgs.msg import Twist

rclpy.init()
node = Node('fixed_reference_command', parameter_overrides=[Parameter('use_sim_time', value=True)])
publisher = node.create_publisher(Twist, '/cmd_vel', 10)
command = Twist()
command.linear.x = .15
timer = node.create_timer(.1, lambda: publisher.publish(command))
try:
    rclpy.spin(node)
except KeyboardInterrupt:
    pass
finally:
    # Intentionally no final zero command: observe what reset itself does.
    node.destroy_node()
    rclpy.try_shutdown()
