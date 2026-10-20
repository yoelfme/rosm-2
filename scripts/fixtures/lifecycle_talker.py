#!/usr/bin/env python3
"""The first-release lifecycle fixture `lifecycle_py lifecycle_talker`, started through its Python entry point (#81).

The bundled launcher of `lifecycle_py` selects the C++ talker, so the check
imports the package's own `talker.main` instead. The pinned runtime lock does
not install `lifecycle_py`. When the import fails, the upstream talker source
below runs unchanged. The ready line records which one ran, so the fixture
result preserves that adaptation as the release gate C12 requires. The source
is the pinned upstream file:
https://github.com/ros2/demos/blob/37e25e0dece32f972b3cc8677b6aab3e891a9365/lifecycle_py/lifecycle_py/talker.py
Remapping such as `--ros-args -r __node:=other` passes through `rclpy.init()`.
"""
import json
import sys

try:
    from lifecycle_py.talker import main
    SOURCE = 'lifecycle_py.talker'
except ImportError:
    SOURCE = 'vendored upstream talker.py'

    # Copyright 2022 Open Source Robotics Foundation, Inc.
    #
    # Licensed under the Apache License, Version 2.0 (the "License");
    # you may not use this file except in compliance with the License.
    # You may obtain a copy of the License at
    #
    #     http://www.apache.org/licenses/LICENSE-2.0
    #
    # Unless required by applicable law or agreed to in writing, software
    # distributed under the License is distributed on an "AS IS" BASIS,
    # WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
    # See the License for the specific language governing permissions and
    # limitations under the License.
    from typing import Optional

    import rclpy
    from rclpy.executors import ExternalShutdownException
    from rclpy.lifecycle import Node
    from rclpy.lifecycle import Publisher
    from rclpy.lifecycle import State
    from rclpy.lifecycle import TransitionCallbackReturn
    from rclpy.timer import Timer
    import std_msgs.msg

    class LifecycleTalker(Node):
        """Our lifecycle talker node."""

        def __init__(self, node_name, **kwargs):
            """Construct the node."""
            self._count: int = 0
            self._pub: Optional[Publisher] = None
            self._timer: Optional[Timer] = None
            super().__init__(node_name, **kwargs)

        def publish(self):
            """Publish a new message when enabled."""
            msg = std_msgs.msg.String()
            msg.data = 'Lifecycle HelloWorld #' + str(self._count)
            self._count += 1

            # Print the current state for demo purposes
            if self._pub is None or not self._pub.is_activated:
                self.get_logger().info('Lifecycle publisher is currently inactive. Messages are not published.')
            else:
                self.get_logger().info(f'Lifecycle publisher is active. Publishing: [{msg.data}]')

            # We independently from the current state call publish on the lifecycle
            # publisher.
            # Only if the publisher is in an active state, the message transfer is
            # enabled and the message actually published.
            if self._pub is not None:
                self._pub.publish(msg)

        def on_configure(self, state: State) -> TransitionCallbackReturn:
            """
            Configure the node, after a configuring transition is requested.

            on_configure callback is being called when the lifecycle node
            enters the "configuring" state.

            :return: The state machine either invokes a transition to the "inactive" state or stays
                in "unconfigured" depending on the return value.
                TransitionCallbackReturn.SUCCESS transitions to "inactive".
                TransitionCallbackReturn.FAILURE transitions to "unconfigured".
                TransitionCallbackReturn.ERROR or any uncaught exceptions to "errorprocessing"
            """
            # Create the lifecycle publisher
            self._pub = self.create_lifecycle_publisher(std_msgs.msg.String, 'lifecycle_chatter', 10)
            self._timer = self.create_timer(1.0, self.publish)

            self.get_logger().info('on_configure() is called.')
            return TransitionCallbackReturn.SUCCESS

        def on_activate(self, state: State) -> TransitionCallbackReturn:
            # Log, only for demo purposes
            self.get_logger().info('on_activate() is called.')
            # The default LifecycleNode callback is the one transitioning
            # LifecyclePublisher entities from inactive to enabled.
            # If you override on_activate(), don't forget to call the parent class method as well!!
            return super().on_activate(state)

        def on_deactivate(self, state: State) -> TransitionCallbackReturn:
            # Log, only for demo purposes
            self.get_logger().info('on_deactivate() is called.')
            # Same reasong here, the default LifecycleNode callback is the one transitioning
            # LifecyclePublisher entities from enabled to inactive.
            return super().on_deactivate(state)

        def on_cleanup(self, state: State) -> TransitionCallbackReturn:
            """
            Cleanup the node, after a cleaning-up transition is requested.

            on_cleanup callback is being called when the lifecycle node
            enters the "cleaning up" state.

            :return: The state machine either invokes a transition to the "unconfigured" state or
                stays in "inactive" depending on the return value.
                TransitionCallbackReturn.SUCCESS transitions to "unconfigured".
                TransitionCallbackReturn.FAILURE transitions to "inactive".
                TransitionCallbackReturn.ERROR or any uncaught exceptions to "errorprocessing"
            """
            self.destroy_timer(self._timer)
            self.destroy_publisher(self._pub)

            self.get_logger().info('on_cleanup() is called.')
            return TransitionCallbackReturn.SUCCESS

        def on_shutdown(self, state: State) -> TransitionCallbackReturn:
            """
            Shutdown the node, after a shutting-down transition is requested.

            on_shutdown callback is being called when the lifecycle node
            enters the "shutting down" state.

            :return: The state machine either invokes a transition to the "finalized" state or stays
                in the current state depending on the return value.
                TransitionCallbackReturn.SUCCESS transitions to "unconfigured".
                TransitionCallbackReturn.FAILURE transitions to "inactive".
                TransitionCallbackReturn.ERROR or any uncaught exceptions to "errorprocessing"
            """
            self.destroy_timer(self._timer)
            self.destroy_publisher(self._pub)

            self.get_logger().info('on_shutdown() is called.')
            return TransitionCallbackReturn.SUCCESS

    # A lifecycle node has the same node API
    # as a regular node. This means we can spawn a
    # node, give it a name and add it to the executor.
    def main():
        rclpy.init()

        executor = rclpy.executors.SingleThreadedExecutor()
        lc_node = LifecycleTalker('lc_talker')
        executor.add_node(lc_node)
        try:
            executor.spin()
        except (KeyboardInterrupt, ExternalShutdownException):
            lc_node.destroy_node()


if __name__ == '__main__':
    print(json.dumps({'ready': True, 'talker_source': SOURCE}), flush=True)
    main()
