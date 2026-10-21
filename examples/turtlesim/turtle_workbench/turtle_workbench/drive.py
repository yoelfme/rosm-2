import rclpy
from geometry_msgs.msg import Twist
from rcl_interfaces.msg import SetParametersResult
from rclpy.node import Node


class TurtleDriver(Node):
    def __init__(self):
        super().__init__('turtle_driver')
        self.declare_parameter('turtle', 'turtle1')
        self.declare_parameter('linear', 1.0)
        self.declare_parameter('angular', 0.8)
        self.publisher = None
        self.attach(self.get_parameter('turtle').value)
        self.add_on_set_parameters_callback(self.on_set)
        self.create_timer(0.1, self.tick)

    def attach(self, turtle):
        if self.publisher is not None:
            self.destroy_publisher(self.publisher)
        self.publisher = self.create_publisher(Twist, f'{turtle}/cmd_vel', 10)
        self.get_logger().info(f'driving {turtle}')

    def on_set(self, params):
        for param in params:
            if param.name == 'turtle':
                if not param.value:
                    return SetParametersResult(successful=False, reason='turtle must not be empty')
                self.attach(param.value)
        return SetParametersResult(successful=True)

    def tick(self):
        msg = Twist()
        msg.linear.x = float(self.get_parameter('linear').value)
        msg.angular.z = float(self.get_parameter('angular').value)
        self.publisher.publish(msg)


def main():
    rclpy.init()
    node = TurtleDriver()
    try:
        rclpy.spin(node)
    except KeyboardInterrupt:
        pass
    finally:
        node.destroy_node()
        rclpy.try_shutdown()
