#!/usr/bin/env python3
"""Disposable reference experiment, not a student FSM or application implementation.

Run inside the prepared Linux image after sourcing /opt/ros/jazzy/setup.bash.
Commands depend only on simulation time, never on lidar or obstacle detection.
"""
import argparse
from collections import Counter
import gzip
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import signal
import subprocess
import threading
import time

from google.protobuf.json_format import MessageToDict
from google.protobuf.text_format import MessageToString, Parse
from gz.msgs10.boolean_pb2 import Boolean
from gz.msgs10.pose_v_pb2 import Pose_V
from gz.msgs10.stringmsg_pb2 import StringMsg
from gz.msgs10.world_control_pb2 import WorldControl
from gz.msgs10.world_stats_pb2 import WorldStatistics
from gz.transport13 import Node as GzNode
import rclpy
from rclpy.node import Node
from rclpy.parameter import Parameter
from rclpy.qos import DurabilityPolicy, QoSProfile, ReliabilityPolicy
from rosidl_runtime_py.convert import message_to_ordereddict
from geometry_msgs.msg import Twist
from nav_msgs.msg import Odometry
from rcl_interfaces.msg import Log, ParameterEvent
from rosgraph_msgs.msg import Clock
from sensor_msgs.msg import Imu, JointState, LaserScan
from std_msgs.msg import String
from tf2_msgs.msg import TFMessage
import yaml


TOPICS = {
    '/scan': LaserScan, '/imu': Imu, '/odom': Odometry,
    '/joint_states': JointState, '/tf': TFMessage, '/clock': Clock,
    '/tf_static': TFMessage, '/robot_description': String,
    '/rosout': Log, '/parameter_events': ParameterEvent, '/cmd_vel': Twist,
}
RETAINED = {'/tf_static', '/robot_description', '/rosout'}


def clean(value):
    if isinstance(value, float) and not math.isfinite(value):
        return 'NaN' if math.isnan(value) else ('Infinity' if value > 0 else '-Infinity')
    if isinstance(value, dict):
        return {key: clean(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [clean(item) for item in value]
    return value


class Trace:
    def __init__(self, output):
        self.file = gzip.open(output / 'trace.jsonl.gz', 'wt')
        self.lock = threading.Lock()
        self.start = time.monotonic()
        self.counts = Counter()

    def write(self, channel, message, **extra):
        with self.lock:
            self.counts[channel] += 1
            self.file.write(json.dumps(clean(dict(channel=channel,
                wall_seconds=time.monotonic() - self.start, message=message,
                **extra)), allow_nan=False, separators=(',', ':')) + '\n')

    def close(self):
        with self.lock:
            self.file.close()


class Probe(Node):
    def __init__(self, trace, mode):
        super().__init__('reference_probe', parameter_overrides=[Parameter('use_sim_time', value=True)])
        self.trace, self.mode = trace, mode
        self.sim = 0.0
        self.samples = Counter()
        self.last = {}
        self.command_phase = None
        self.timer_count = 0
        self.tf_edges = set()
        self.publisher = self.create_publisher(Twist, '/cmd_vel', 10)
        self.readers = []
        for topic, message_type in TOPICS.items():
            qos = QoSProfile(depth=1000,
                reliability=ReliabilityPolicy.RELIABLE,
                durability=DurabilityPolicy.TRANSIENT_LOCAL if topic in RETAINED else DurabilityPolicy.VOLATILE)
            self.readers.append(self.create_subscription(message_type, topic,
                lambda message, topic=topic: self.receive(topic, message), qos))
        self.timer = self.create_timer(0.1, self.tick)
        self.declare_parameter('reference_trial', 'initialized')

    def receive(self, topic, message):
        self.samples[topic] += 1
        self.last[topic] = message
        if topic in ('/tf', '/tf_static'):
            self.tf_edges.update((t.header.frame_id, t.child_frame_id) for t in message.transforms)
        if topic == '/clock':
            self.sim = message.clock.sec + message.clock.nanosec / 1e9
        self.trace.write(topic, message_to_ordereddict(message), received_sim=self.sim)

    def tick(self):
        self.timer_count += 1
        now = self.get_clock().now().nanoseconds / 1e9
        self.trace.write('timer', {'sim': now})
        if self.mode == 'contact':
            phase, x, z = ('settle', 0., 0.) if now < 2 else (
                ('contact_push', .15, 0.) if now < 7 else ('stop', 0., 0.))
        else:
            phase, x, z = next((label, x, z) for end, label, x, z in [
                (2, 'settle', 0., 0.), (4, 'forward', .15, 0.),
                (5, 'stop', 0., 0.), (6, 'reverse', -.1, 0.),
                (8, 'turn', 0., .5), (10, 'held_command', .1, 0.),
                (float('inf'), 'stop_final', 0., 0.)] if now < end)
        # Deliberately stop publishing after the first held-command message.
        if phase != 'held_command' or phase != self.command_phase:
            self.publish(x, z, phase)
        self.command_phase = phase

    def publish(self, x, z, phase):
        command = Twist()
        command.linear.x, command.angular.z = x, z
        self.publisher.publish(command)
        self.trace.write('command_sent', {'sim': self.sim, 'phase': phase, 'x': x, 'z': z})

    def graph(self):
        result = {}
        for topic, types in self.get_topic_names_and_types():
            endpoints = []
            for info in self.get_publishers_info_by_topic(topic):
                qos = info.qos_profile
                endpoints.append(dict(node=info.node_name, namespace=info.node_namespace,
                    type=info.topic_type, reliability=qos.reliability.name,
                    durability=qos.durability.name, history=qos.history.name, depth=qos.depth,
                    lifespan_ns=qos.lifespan.nanoseconds, deadline_ns=qos.deadline.nanoseconds))
            result[topic] = dict(types=types, publishers=endpoints)
        return result


def capture(args):
    output = args.output
    output.mkdir(parents=True, exist_ok=False)
    assets = json.loads((args.root / 'assets.json').read_text())
    os.environ['GZ_SIM_RESOURCE_PATH'] = assets['models']
    # Unique transport partition prevents a previous run from contaminating this one.
    os.environ['GZ_PARTITION'] = 'rosm2-' + output.name
    world_file = output / 'world.sdf'
    world_text = (args.root / 'worlds' / f'{args.world}.sdf').read_text()
    initial_x = 0.0
    if args.mode == 'contact':
        initial_x = {'obstacles': 1.0, 'corridor': 4.75}[args.world]
        world_text = world_text.replace('<pose>0 0 0.01 0 0 0</pose>',
                                        f'<pose>{initial_x} 0 0.01 0 0 0</pose>')
    world_file.write_text(world_text)
    trace = Trace(output)
    processes = []
    logs = []
    result = dict(world=args.world, seed=args.seed, mode=args.mode,
        initial_pose=[initial_x, 0, .01, 0, 0, 0],
        world_sha256=hashlib.sha256(world_file.read_bytes()).hexdigest(),
        probe_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        success=False, errors=[])

    def start(label, command):
        result.setdefault('commands', {})[label] = command
        log = open(output / f'{label}.log', 'w')
        logs.append(log)
        process = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        processes.append(process)
        return process

    gz = GzNode()

    def control(**kwargs):
        request = WorldControl(**kwargs)
        call = subprocess.run(['gz', 'service', '-s', f'/world/{args.world}/control',
            '--reqtype', 'gz.msgs.WorldControl', '--reptype', 'gz.msgs.Boolean',
            '--timeout', '5000', '--req', MessageToString(request)],
            capture_output=True, text=True, timeout=10)
        response = Parse(call.stdout, Boolean())
        ok = call.returncode == 0
        trace.write('control', dict(request=MessageToDict(request), ok=ok, response=response.data))
        if not ok or not response.data:
            raise RuntimeError(f'World control failed: {kwargs}')

    probe = None
    late = None
    rclpy.init()
    try:
        start('gazebo', ['gz', 'sim', '-s', '--headless-rendering', '--seed', str(args.seed),
                         '-v', '4', str(world_file)])
        for label, message_type, topic in [
            ('world_pose', Pose_V, f'/world/{args.world}/dynamic_pose/info'),
            ('world_stats', WorldStatistics, f'/world/{args.world}/stats')]:
            assert gz.subscribe(message_type, topic,
                lambda message, label=label: trace.write(label, MessageToDict(message, preserving_proto_field_name=True)))

        bridge = []
        for topic, ros_type, gz_type, direction in [
            ('clock', 'rosgraph_msgs/msg/Clock', 'Clock', 'GZ_TO_ROS'),
            ('cmd_vel', 'geometry_msgs/msg/Twist', 'Twist', 'ROS_TO_GZ'),
            ('scan', 'sensor_msgs/msg/LaserScan', 'LaserScan', 'GZ_TO_ROS'),
            ('odom', 'nav_msgs/msg/Odometry', 'Odometry', 'GZ_TO_ROS'),
            ('tf', 'tf2_msgs/msg/TFMessage', 'Pose_V', 'GZ_TO_ROS'),
            ('joint_states', 'sensor_msgs/msg/JointState', 'Model', 'GZ_TO_ROS'),
            ('imu', 'sensor_msgs/msg/Imu', 'IMU', 'GZ_TO_ROS')]:
            bridge.append(dict(ros_topic_name='/' + topic, gz_topic_name='/' + topic,
                ros_type_name=ros_type, gz_type_name='gz.msgs.' + gz_type,
                direction=direction, publisher_queue=10, subscriber_queue=10))
        bridge_file = output / 'bridge.yaml'
        bridge_file.write_text(yaml.safe_dump(bridge))
        start('bridge', ['ros2', 'run', 'ros_gz_bridge', 'parameter_bridge', '--ros-args',
                        '-p', f'config_file:={bridge_file}', '-p', 'use_sim_time:=true'])
        params_file = output / 'robot-state-publisher.yaml'
        params_file.write_text(yaml.safe_dump({'robot_state_publisher': {'ros__parameters': {
            'robot_description': (args.root / 'burger.urdf').read_text(), 'use_sim_time': True}}}))
        start('robot-state-publisher', ['ros2', 'run', 'robot_state_publisher', 'robot_state_publisher',
                                       '--ros-args', '--params-file', str(params_file)])
        probe = Probe(trace, args.mode)
        deadline = time.monotonic() + 40
        while not all(probe.samples[topic] for topic in ('/tf_static', '/robot_description')):
            rclpy.spin_once(probe, timeout_sec=.05)
            if time.monotonic() > deadline:
                raise RuntimeError('Timed out waiting for robot-state-publisher snapshots')
        # A genuinely later reader must receive both retained snapshots while paused.
        late = Node('reference_late_reader')
        retained = {}
        late_subs = []
        for topic in ('/tf_static', '/robot_description'):
            late_subs.append(late.create_subscription(TOPICS[topic], topic,
                lambda message, topic=topic: retained.update({topic: message_to_ordereddict(message)}),
                QoSProfile(depth=1, durability=DurabilityPolicy.TRANSIENT_LOCAL)))
        deadline = time.monotonic() + 10
        while len(retained) < 2 and time.monotonic() < deadline:
            rclpy.spin_once(late, timeout_sec=.05)
        result['late_join_snapshots'] = retained
        assert len(retained) == 2, 'Missing late-join snapshot'
        assert '${namespace}' not in retained['/robot_description']['data'], 'Unexpanded Xacro description'
        late.destroy_node()
        late = None
        # Save live service/type information and the effective generated SDF.
        for command, name in [(['gz', 'service', '-l'], 'services.txt'),
            (['gz', 'service', '-i', '-s', f'/world/{args.world}/generate_world_sdf'], 'sdf-service.txt')]:
            completed = subprocess.run(command, capture_output=True, text=True, timeout=10)
            (output / name).write_text(completed.stdout + completed.stderr)
        probe.get_logger().info('ROSM reference probe: real logging event')
        probe.set_parameters([Parameter('reference_trial', value=output.name)])
        control(pause=False)
        deadline = time.monotonic() + 180
        paused = False
        while probe.sim < (9 if args.mode == 'contact' else 12):
            rclpy.spin_once(probe, timeout_sec=.01)
            if any(process.poll() is not None for process in processes):
                raise RuntimeError('A reference child process exited unexpectedly')
            if time.monotonic() > deadline:
                raise RuntimeError('Simulation or ROS clock did not progress before timeout')
            if not paused and probe.sim >= 4.5:
                control(pause=True)
                # Drain messages already in flight before measuring the paused interval.
                until = time.monotonic() + .3
                while time.monotonic() < until:
                    rclpy.spin_once(probe, timeout_sec=.01)
                before = dict(sim=probe.sim, timer_count=probe.timer_count)
                until = time.monotonic() + .7
                while time.monotonic() < until:
                    rclpy.spin_once(probe, timeout_sec=.01)
                result['pause'] = dict(before=before, after=dict(sim=probe.sim, timer_count=probe.timer_count),
                                       python_alive=True)
                control(pause=False)
                paused = True
        probe.publish(0., 0., 'cleanup_stop')
        control(pause=True)
        until = time.monotonic() + .3
        while time.monotonic() < until:
            rclpy.spin_once(probe, timeout_sec=.01)
        result['topics'] = probe.graph()
        result['tf_edges'] = sorted(probe.tf_edges)
        assert {('base_link', 'wheel_left_link'), ('base_link', 'wheel_right_link'),
                ('odom', 'base_footprint')} <= probe.tf_edges, 'Missing animated wheel or odom transforms'
        assert len(probe.last['/scan'].ranges) == 360, 'Unexpected lidar ray count'
        subprocess.run(['python3', str(Path(__file__).with_name('inspect_state.py')),
                        args.world, str(output)], check=True, timeout=15,
                       stdout=subprocess.DEVNULL)
        # The synchronous Python transport request can block callback progress for
        # this service. A separate CLI client avoids holding the collector's GIL.
        sdf_request = subprocess.run(['gz', 'service', '-s',
            f'/world/{args.world}/generate_world_sdf', '--reqtype', 'gz.msgs.SdfGeneratorConfig',
            '--reptype', 'gz.msgs.StringMsg', '--timeout', '5000', '--req', ''],
            capture_output=True, text=True, timeout=10)
        (output / 'sdf-request.txt').write_text(sdf_request.stdout + sdf_request.stderr)
        effective_sdf = Parse(sdf_request.stdout, StringMsg())
        assert sdf_request.returncode == 0 and effective_sdf.data, 'No generated runtime SDF'
        (output / 'effective.sdf').write_text(effective_sdf.data)
        result['received'] = dict(probe.samples)
        result['final_sim'] = probe.sim
        required = set(TOPICS)
        missing = required - {topic for topic, count in probe.samples.items() if count}
        if missing:
            raise RuntimeError(f'Missing reference messages: {sorted(missing)}')
        assert result['pause']['before'] == result['pause']['after'], 'Simulation timer advanced while paused'
        result['success'] = True
    except BaseException as error:
        result['errors'].append(f'{type(error).__name__}: {error}')
        raise
    finally:
        if probe is not None:
            probe.destroy_node()
        if late is not None:
            late.destroy_node()
        rclpy.try_shutdown()
        for process in reversed(processes):
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGINT)
                try:
                    process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, signal.SIGTERM)
                    process.wait(timeout=5)
        for log in logs:
            log.close()
        for topic in (f'/world/{args.world}/dynamic_pose/info', f'/world/{args.world}/stats'):
            gz.unsubscribe(topic)
        trace.close()
        result['trace_counts'] = dict(trace.counts)
        renderer_log = Path.home() / '.gz/rendering/ogre2.log'
        if renderer_log.exists():
            shutil.copyfile(renderer_log, output / 'ogre2.log')
        (output / 'result.json').write_text(json.dumps(clean(result), indent=2, allow_nan=False) + '\n')
        print(json.dumps({key: value for key, value in result.items()
                          if key in ('world', 'seed', 'mode', 'success', 'errors', 'received', 'pause')}, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--root', type=Path, default=Path('/reference'))
    parser.add_argument('--world', choices=['empty', 'obstacles', 'corridor'], required=True)
    parser.add_argument('--seed', type=int, default=42)
    parser.add_argument('--mode', choices=['motion', 'contact'], default='motion')
    parser.add_argument('--output', type=Path, required=True)
    capture(parser.parse_args())
