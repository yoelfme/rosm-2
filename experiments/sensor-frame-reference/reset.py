#!/usr/bin/env python3
"""Verify corrected sensor frames across a real worker-stop/backend-reset cycle."""
import argparse
import json
import os
from pathlib import Path
import signal
import subprocess
import time

from verify import capture, sensor_lookups, runtime_sensor_poses, verify_static
from profile import prepare
from inspect_state import inspect
import rclpy
from rclpy.node import Node
from rclpy.qos import DurabilityPolicy, QoSProfile
from rosidl_runtime_py.convert import message_to_ordereddict
from tf2_ros import Buffer, TransformListener


class Observer(Node):
    def __init__(self, trace, stage):
        super().__init__('frame_reset_' + stage)
        self.last, self.sim = {}, 0.
        self.tf_buffer = Buffer()
        self.listener = TransformListener(self.tf_buffer, self)
        self.subscribers = []
        for topic in ('/clock', '/imu', '/scan', '/tf_static', '/robot_description'):
            qos = QoSProfile(depth=1000,
                durability=DurabilityPolicy.TRANSIENT_LOCAL
                if topic in ('/tf_static', '/robot_description') else DurabilityPolicy.VOLATILE)

            def receive(message, topic=topic):
                self.last[topic] = message
                if topic == '/clock':
                    self.sim = message.clock.sec + message.clock.nanosec / 1e9
                trace.write(topic, message_to_ordereddict(message), stage=stage)

            self.subscribers.append(self.create_subscription(capture.TOPICS[topic], topic, receive, qos))


def run(args):
    args.output.mkdir(parents=True, exist_ok=False)
    prepare(Path('/reference'), args.root)
    os.environ['GZ_SIM_RESOURCE_PATH'] = json.loads((args.root / 'assets.json').read_text())['models']
    os.environ['GZ_PARTITION'] = 'rosm2-frame-reset-' + args.output.name
    trace = capture.Trace(args.output)
    children, logs = [], []
    result = {'success': False, 'commands': {}}

    def start(label, command):
        result['commands'][label] = command
        log = open(args.output / (label + '.log'), 'w')
        logs.append(log)
        child = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        children.append(child)
        return child

    def stop(child):
        if child.poll() is None:
            os.killpg(child.pid, signal.SIGINT)
            try:
                child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                os.killpg(child.pid, signal.SIGTERM)
                child.wait(timeout=5)

    def spin(duration):
        deadline = time.monotonic() + duration
        while time.monotonic() < deadline:
            rclpy.spin_once(observer, timeout_sec=.01)

    def until(predicate, timeout=60):
        deadline = time.monotonic() + timeout
        while not predicate():
            rclpy.spin_once(observer, timeout_sec=.01)
            assert time.monotonic() < deadline, 'Observer timed out'

    def control(request):
        call = subprocess.run(['gz', 'service', '-s', '/world/obstacles/control',
            '--reqtype', 'gz.msgs.WorldControl', '--reptype', 'gz.msgs.Boolean',
            '--timeout', '5000', '--req', request], capture_output=True, text=True, timeout=10, check=True)
        assert 'data: true' in call.stdout, call.stdout + call.stderr
        trace.write('control', {'request': request, 'response': call.stdout})

    def state(label):
        target = args.output / label
        target.mkdir()
        actual = inspect('obstacles', target)
        actual['sensor_poses'] = runtime_sensor_poses(target / 'runtime-state.pbtxt.gz')
        return actual

    rclpy.init()
    observer = Observer(trace, 'before_reset')
    try:
        trial = args.motion_evidence / 'trials/obstacles-motion-101'
        start('gazebo', ['gz', 'sim', '-s', '--headless-rendering', '--seed', '101',
                        '-v', '4', str(args.root / 'worlds/obstacles.sdf')])
        start('bridge', ['ros2', 'run', 'ros_gz_bridge', 'parameter_bridge', '--ros-args',
                        '-p', 'config_file:=' + str(trial / 'bridge.yaml'), '-p', 'use_sim_time:=true'])
        start('robot-state-publisher', ['ros2', 'run', 'robot_state_publisher', 'robot_state_publisher',
              '--ros-args', '--params-file', str(trial / 'robot-state-publisher.yaml')])
        worker = start('command', ['python3', '/reference-tools/fixed_command.py'])
        until(lambda: '/tf_static' in observer.last and '/robot_description' in observer.last)
        control('pause: false')
        until(lambda: observer.sim >= 3 and '/imu' in observer.last and '/scan' in observer.last)
        control('pause: true')
        spin(.3)
        before = observer.sim
        spin(.7)
        assert worker.poll() is None and observer.sim == before
        result['pause'] = {'sim_before': before, 'sim_after': observer.sim, 'worker_alive': True}
        result['before_reset_lookups'] = sensor_lookups(observer)
        result['before_reset_state'] = state('before-reset')
        stop(worker)
        assert worker.returncode == 0
        result['worker_stopped'] = {'exit_code': worker.returncode, 'wall_monotonic': time.monotonic()}
        result['reset_requested_wall_monotonic'] = time.monotonic()
        control('pause: true reset: {all: true}')
        spin(.3)
        result['after_reset_state'] = state('after-reset')
        stats = result['after_reset_state']['stats']
        assert stats.get('paused') is True and not stats.get('sim_time', {}), stats
        # A fresh subscriber tests retained transforms after reset, avoiding
        # accidental reuse of this observer's pre-reset TF cache/sensor samples.
        observer.destroy_node()
        observer = Observer(trace, 'after_reset')
        until(lambda: '/tf_static' in observer.last and '/robot_description' in observer.last)
        result['late_after_reset'] = verify_static({topic: message_to_ordereddict(observer.last[topic])
            for topic in ('/tf_static', '/robot_description')})
        control('pause: false')
        until(lambda: observer.sim >= 1 and '/imu' in observer.last and '/scan' in observer.last)
        control('pause: true')
        spin(.3)
        result['after_resume_lookups'] = sensor_lookups(observer)
        result['after_resume_state'] = state('after-resume')
        result['new_sensor_stamps'] = {topic: message_to_ordereddict(observer.last[topic].header.stamp)
                                      for topic in ('/imu', '/scan')}
        assert all(0 <= stamp['sec'] < 3 for stamp in result['new_sensor_stamps'].values())
        assert worker.poll() is not None
        result['success'] = True
    except BaseException as error:
        result['error'] = f'{type(error).__name__}: {error}'
        raise
    finally:
        observer.destroy_node()
        rclpy.try_shutdown()
        for child in reversed(children):
            stop(child)
        result['child_exit_codes'] = [child.returncode for child in children]
        for log in logs:
            log.close()
        trace.close()
        (args.output / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
        print(json.dumps(result, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('output', type=Path)
    parser.add_argument('--motion-evidence', type=Path, required=True)
    parser.add_argument('--root', type=Path, default=Path('/frame-reference'))
    run(parser.parse_args())
