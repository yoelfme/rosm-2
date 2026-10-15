import time

import rclpy
from rclpy.action import ActionServer
from rclpy.node import Node

from rosm_probe_interfaces.action import Accumulate
from rosm_probe_interfaces.msg import Packet
from rosm_probe_interfaces.srv import Correlate

from .payloads import emit, expected_packet, packet_dict


class ProbeServer(Node):
    def __init__(self):
        super().__init__('probe_server')
        self.echo = self.create_publisher(Packet, 'echo', 50)
        self.subscription = self.create_subscription(Packet, 'input', self.receive, 50)
        self.service = self.create_service(Correlate, 'correlate', self.correlate)
        self.action = ActionServer(self, Accumulate, 'accumulate', self.accumulate)
        emit('server_ready', node=self.get_fully_qualified_name())

    def receive(self, message):
        actual = packet_dict(message)
        if not 1 <= message.sequence <= 20 or actual != expected_packet(message.sequence):
            emit('server_failure', stage='messages', actual=actual)
            raise ValueError('Unexpected packet fields')
        emit('server_packet', actual=actual)
        self.echo.publish(message)

    def correlate(self, request, response):
        response.request_id = request.request_id
        response.total = sum(request.values)
        response.echoed_values = request.values
        emit('server_service', request_id=request.request_id,
             values=list(request.values), total=response.total)
        return response

    def accumulate(self, goal_handle):
        request = goal_handle.request
        total = 0
        for step in range(1, request.steps + 1):
            total += step
            goal_handle.publish_feedback(Accumulate.Feedback(
                request_id=request.request_id, completed=step, subtotal=total))
            time.sleep(0.05)
        goal_handle.succeed()
        emit('server_action', request_id=request.request_id, steps=request.steps, total=total)
        return Accumulate.Result(request_id=request.request_id, total=total)


def main(args=None):
    rclpy.init(args=args)
    node = ProbeServer()
    try:
        rclpy.spin(node)
    except KeyboardInterrupt:
        pass
    finally:
        node.action.destroy()
        node.destroy_node()
        if rclpy.ok():
            rclpy.shutdown()
