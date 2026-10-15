#!/usr/bin/env python3
"""Observe backend pause/process-stop/reset; this does not test a nonexistent app."""
import argparse
import gzip
import json
import os
from pathlib import Path
import signal
import subprocess
import time

from google.protobuf.text_format import Parse
from gz.msgs10.serialized_map_pb2 import SerializedStepMap
import rclpy
from rclpy.node import Node
from rosgraph_msgs.msg import Clock
from inspect_state import component_id, inspect


def run(output):
    output.mkdir(parents=True, exist_ok=False)
    os.environ['GZ_PARTITION'] = 'rosm2-lifecycle-' + output.name
    os.environ['GZ_SIM_RESOURCE_PATH'] = json.loads(Path('/reference/assets.json').read_text())['models']
    children, logs = [], []
    result = dict(success=False)

    def start(label, command):
        log = open(output / f'{label}.log', 'w')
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

    def control(request):
        call = subprocess.run(['gz', 'service', '-s', '/world/obstacles/control',
            '--reqtype', 'gz.msgs.WorldControl', '--reptype', 'gz.msgs.Boolean',
            '--timeout', '5000', '--req', request], capture_output=True, text=True, timeout=10, check=True)
        assert 'data: true' in call.stdout, call.stdout + call.stderr

    def state(label):
        target = output / label
        target.mkdir()
        actual = inspect('obstacles', target)
        msg = Parse(gzip.open(target / 'runtime-state.pbtxt.gz', 'rt').read(), SerializedStepMap())
        for entity in msg.state.entities.values():
            components = {c.type:c.component for c in entity.components.values()}
            if components.get(component_id('Name')) == b'turtlebot3_burger':
                actual['robot_pose'] = [float(v) for v in components[component_id('Pose')].decode().split()]
        actual['wall_monotonic'] = time.monotonic()
        return actual

    def spin_for(duration):
        until = time.monotonic() + duration
        while time.monotonic() < until:
            rclpy.spin_once(monitor, timeout_sec=.01)

    rclpy.init()
    monitor = Node('reference_lifecycle_observer')
    clocks = []
    sub = monitor.create_subscription(Clock, '/clock',
        lambda msg: clocks.append(msg.clock.sec + msg.clock.nanosec / 1e9), 10)
    try:
        start('gazebo', ['gz','sim','-s','--headless-rendering','--seed','42','-v','4','/reference/worlds/obstacles.sdf'])
        start('bridge', ['ros2','run','ros_gz_bridge','parameter_bridge',
            '/clock@rosgraph_msgs/msg/Clock[gz.msgs.Clock',
            '/cmd_vel@geometry_msgs/msg/Twist]gz.msgs.Twist',
            '/scan@sensor_msgs/msg/LaserScan[gz.msgs.LaserScan'])
        worker = start('command', ['python3',str(Path(__file__).with_name('fixed_command.py'))])
        spin_for(3)
        control('pause: false')
        deadline = time.monotonic()+60
        while not clocks or clocks[-1] < 5:
            rclpy.spin_once(monitor, timeout_sec=.01)
            assert time.monotonic()<deadline, 'No clock progression'
            assert worker.poll() is None, 'Command worker exited'
        control('pause: true')
        spin_for(.3)
        before = clocks[-1]
        spin_for(.7)
        result['pause'] = dict(before=before, after=clocks[-1], worker_alive=worker.poll() is None)
        assert before == clocks[-1] and result['pause']['worker_alive']
        result['before_reset'] = state('before-reset')
        stop(worker)
        result['worker_stopped'] = dict(exit_code=worker.returncode, wall_monotonic=time.monotonic())
        control('pause: true reset: {all: true}')
        spin_for(.5)
        result['after_reset'] = state('after-reset')
        stats = result['after_reset']['stats']
        assert stats.get('paused') is True and not stats.get('sim_time',{}), stats
        assert result['after_reset']['robot_pose'] == [0,0,.01,0,0,0]
        assert worker.poll() is not None
        # Observe velocity reset with no replacement command publisher.
        control('pause: false')
        deadline=time.monotonic()+30
        clocks.clear()
        while not clocks or clocks[-1] < 1:
            rclpy.spin_once(monitor, timeout_sec=.01)
            assert time.monotonic()<deadline
        control('pause: true')
        result['one_second_without_worker'] = state('after-resume')
        result['success'] = True
    except BaseException as error:
        result['error'] = f'{type(error).__name__}: {error}'
        raise
    finally:
        for child in reversed(children):
            stop(child)
        monitor.destroy_node()
        rclpy.try_shutdown()
        for log in logs:
            log.close()
        (output/'result.json').write_text(json.dumps(result,indent=2)+'\n')
        print(json.dumps(result,indent=2))


if __name__ == '__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('output',type=Path)
    run(parser.parse_args().output)
