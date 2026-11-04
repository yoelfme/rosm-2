"""Independent native ROS node with declared parameters and a validation callback; no ROSM protocol.

With --silent the node never spins, so its parameter services are in the graph
but never answer (#304)."""
import argparse
import json
import time

from rcl_interfaces.msg import SetParametersResult
import rclpy
from rclpy.executors import ExternalShutdownException
from rclpy.parameter import Parameter

p = argparse.ArgumentParser()
p.add_argument('--name', default='rosm_parameter_peer')
p.add_argument('--silent', action='store_true')
a = p.parse_args()
rclpy.init(args=[])
node = rclpy.create_node(a.name)
node.declare_parameter('count', 2)
node.declare_parameter('label', 'idle')
# Forty elements exceed the worker's bounded preview of thirty-two.
node.declare_parameter('gains', [float(i) for i in range(40)])
node.declare_parameter('enabled', True)


def validate(parameters):
    for parameter in parameters:
        if parameter.name == 'count' and parameter.type_ == Parameter.Type.INTEGER and parameter.value % 2:
            return SetParametersResult(successful=False, reason='count must be even')
    return SetParametersResult(successful=True)


node.add_on_set_parameters_callback(validate)
print(json.dumps({'ready': True, 'name': a.name}), flush=True)
try:
    while a.silent:
        time.sleep(1)
    rclpy.spin(node)
except (KeyboardInterrupt, ExternalShutdownException):
    pass
finally:
    node.destroy_node()
    if rclpy.ok():
        rclpy.shutdown()
