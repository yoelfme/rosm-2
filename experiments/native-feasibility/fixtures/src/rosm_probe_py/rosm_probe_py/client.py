import sys
import time
import traceback

import rclpy
from action_msgs.msg import GoalStatus
from rclpy.action import ActionClient
from rclpy.node import Node

from rosm_probe_interfaces.action import Accumulate
from rosm_probe_interfaces.msg import Packet
from rosm_probe_interfaces.srv import Correlate

from .payloads import emit, expected_packet, make_packet, packet_dict


class ProbeClient(Node):
    def __init__(self):
        super().__init__('probe_client')
        self.deadline = time.monotonic() + 30
        self.received = {}
        self.feedback = []
        self.publisher = self.create_publisher(Packet, 'input', 50)
        self.subscription = self.create_subscription(Packet, 'echo', self.receive, 50)
        self.service = self.create_client(Correlate, 'correlate')
        self.action = ActionClient(self, Accumulate, 'accumulate')

    def until(self, predicate, stage):
        deadline = min(self.deadline, time.monotonic() + 8)
        while not predicate():
            if time.monotonic() >= deadline:
                raise TimeoutError(f'{stage} watchdog expired')
            rclpy.spin_once(self, timeout_sec=0.05)

    def receive(self, packet):
        actual = packet_dict(packet)
        if not 1 <= packet.sequence <= 20 or actual != expected_packet(packet.sequence):
            raise ValueError(f'Packet field mismatch: {actual!r}')
        if packet.sequence in self.received:
            raise ValueError(f'Duplicate packet sequence: {packet.sequence}')
        self.received[packet.sequence] = actual
        emit('client_packet', actual=actual)

    def action_feedback(self, wrapped):
        feedback = wrapped.feedback
        actual = {'request_id': feedback.request_id, 'completed': feedback.completed,
                  'subtotal': feedback.subtotal}
        self.feedback.append(actual)
        emit('client_action_feedback', actual=actual)

    def run(self):
        self.until(lambda: self.publisher.get_subscription_count() >= 1
                   and self.count_publishers('echo') >= 1
                   and self.service.service_is_ready()
                   and self.action.server_is_ready(), 'discovery')
        emit('client_discovered', node=self.get_fully_qualified_name(),
             input_subscribers=self.publisher.get_subscription_count(),
             echo_publishers=self.count_publishers('echo'))
        for sequence in range(1, 21):
            self.publisher.publish(make_packet(sequence))
            rclpy.spin_once(self, timeout_sec=0.02)
        self.until(lambda: len(self.received) == 20, 'messages')
        emit('messages_pass', count=20, sequences=sorted(self.received))

        requests = []
        for request_id in range(101, 106):
            values = [request_id, -7, 3]
            future = self.service.call_async(Correlate.Request(
                request_id=request_id, values=values))
            requests.append((request_id, values, future))
        self.until(lambda: all(future.done() for _, _, future in requests), 'services')
        for request_id, values, future in requests:
            response = future.result()
            actual = {'request_id': response.request_id, 'total': response.total,
                      'echoed_values': list(response.echoed_values)}
            expected = {'request_id': request_id, 'total': request_id - 4,
                        'echoed_values': values}
            if actual != expected:
                raise ValueError(f'Service mismatch: {actual!r}, expected {expected!r}')
            emit('client_service', actual=actual)
        emit('services_pass', count=5)

        future = self.action.send_goal_async(
            Accumulate.Goal(request_id=701, steps=4),
            feedback_callback=self.action_feedback)
        self.until(future.done, 'action_acceptance')
        handle = future.result()
        if not handle.accepted:
            raise ValueError('Action goal rejected')
        result_future = handle.get_result_async()
        self.until(lambda: result_future.done() and len(self.feedback) >= 4, 'action_result')
        wrapped = result_future.result()
        result = wrapped.result
        expected_feedback = [
            {'request_id': 701, 'completed': i, 'subtotal': subtotal}
            for i, subtotal in enumerate([1, 3, 6, 10], 1)]
        if self.feedback != expected_feedback:
            raise ValueError(f'Action feedback mismatch: {self.feedback!r}')
        if (wrapped.status, result.request_id, result.total) != (GoalStatus.STATUS_SUCCEEDED, 701, 10):
            raise ValueError('Action result/status mismatch')
        emit('action_pass', status=wrapped.status, request_id=result.request_id,
             total=result.total, feedback=self.feedback)
        emit('custom_probe_pass', messages=20, services=5, actions=1)


def main(args=None):
    rclpy.init(args=args)
    node = ProbeClient()
    code = 0
    try:
        node.run()
    except Exception as error:
        emit('custom_probe_failure', error=repr(error))
        traceback.print_exc()
        code = 1
    finally:
        node.action.destroy()
        node.destroy_node()
        if rclpy.ok():
            rclpy.shutdown()
    sys.exit(code)
