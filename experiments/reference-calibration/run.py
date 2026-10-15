#!/usr/bin/env python3
"""Reference-only seeded calibration; commands never depend on sensor readings."""
import argparse
from collections import Counter
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

sys.path.insert(0, '/reference-tools')
sys.path.insert(0, '/frame-tools')
from profile import prepare
from capture import TOPICS, RETAINED, Trace, clean
from inspect_state import inspect
import rclpy
from rclpy.node import Node
from rclpy.parameter import Parameter
from rclpy.qos import DurabilityPolicy, QoSProfile
from rosidl_runtime_py.convert import message_to_ordereddict
from geometry_msgs.msg import Twist
import yaml


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def provenance(root, plugin):
    return {
        'runner_sha256': digest(Path(__file__)), 'observer_binary_sha256': digest(plugin),
        'observer_source_sha256': digest(Path(__file__).with_name('observer.cc')),
        'profile_manifest_sha256': digest(root / 'assets.json'),
        'corrected_urdf_sha256': digest(root / 'burger.urdf'),
    }


def stop_child(child):
    """Reap an owned process, tolerating exit races; report forced shutdown."""
    if child.poll() is not None:
        return False
    for sig, timeout in ((signal.SIGINT, 12), (signal.SIGTERM, 5), (signal.SIGKILL, 5)):
        try:
            os.killpg(child.pid, sig)
        except ProcessLookupError:
            # The process can exit between poll() and signalling its group.
            pass
        try:
            child.wait(timeout=timeout)
            return sig != signal.SIGINT
        except subprocess.TimeoutExpired:
            if sig == signal.SIGKILL:
                raise


def geometry(world):
    boxes = []
    for model in world.findall('model'):
        size = model.find('./link/visual/geometry/box/size')
        if size is None:
            continue
        pose = [float(v) for v in model.findtext('pose', '0 0 0 0 0 0').split()]
        assert pose[3:] == [0, 0, 0], 'Expected axis-aligned course geometry'
        dims = [float(v) for v in size.text.split()]
        boxes.append({'name': model.get('name'),
            'min': [pose[i] - dims[i]/2 for i in range(3)],
            'max': [pose[i] + dims[i]/2 for i in range(3)]})
    return boxes


class Probe(Node):
    def __init__(self, trace, condition):
        super().__init__('calibration_probe', parameter_overrides=[Parameter('use_sim_time', value=True)])
        self.trace, self.condition = trace, condition
        self.sim, self.start_ns = 0., None
        self.last, self.samples, self.stamps = {}, Counter(), {}
        self.phase, self.commands = None, []
        self.publisher = self.create_publisher(Twist, '/cmd_vel', 10)
        self.readers = []
        for topic, message_type in TOPICS.items():
            qos = QoSProfile(depth=1000,
                durability=DurabilityPolicy.TRANSIENT_LOCAL if topic in RETAINED else DurabilityPolicy.VOLATILE)
            self.readers.append(self.create_subscription(message_type, topic,
                lambda msg, topic=topic: self.receive(topic, msg), qos))
        self.timer = self.create_timer(.1, self.tick)

    def receive(self, topic, message):
        self.last[topic] = message
        self.samples[topic] += 1
        if topic == '/clock':
            stamp = message.clock
            self.sim = stamp.sec + stamp.nanosec/1e9
        else:
            stamp = message.header.stamp if hasattr(message, 'header') else None
        if stamp is not None:
            self.stamps.setdefault(topic, set()).add(stamp.sec * 1_000_000_000 + stamp.nanosec)
        # All producers run at their original rates. Keep full sensor/odometry
        # observations; step instrumentation supplies wheel/clock ground truth.
        if topic in ('/scan', '/imu', '/odom', '/tf_static', '/robot_description',
                     '/rosout', '/parameter_events'):
            self.trace.write(topic, message_to_ordereddict(message), received_sim=self.sim)

    def tick(self):
        now_ns = self.get_clock().now().nanoseconds
        elapsed = (now_ns-self.start_ns)/1e9 if self.start_ns is not None else -1.
        mode = self.condition['mode']
        phase, x, z, once = 'settle', 0., 0., False
        if elapsed >= 0:
            if mode == 'stationary':
                phase = 'stationary'
            elif mode == 'motion':
                phase, x, z, once = next((p, x, z, once) for end, p, x, z, once in [
                    (2, 'forward', .15, 0., False), (3, 'stop', 0., 0., False),
                    (4, 'reverse', -.1, 0., False), (6, 'turn', 0., .5, False),
                    (8, 'held_command', .1, 0., True), (float('inf'), 'stop_final', 0., 0., False)]
                    if elapsed < end)
            elif mode == 'contact':
                phase, x = ('contact_push', .15) if elapsed < 7 else ('contact_release', 0.)
        if not once or self.phase != phase:
            command = Twist()
            command.linear.x, command.angular.z = x, z
            self.publisher.publish(command)
            item = {'sim_ns': now_ns, 'sim': now_ns/1e9, 'phase': phase,
                    'linear_x': x, 'angular_z': z, 'publish_once': once}
            self.commands.append(item)
            self.trace.write('command_sent', item)
        self.phase = phase


def run_one(spec, plan, root, output, plugin):
    started_wall = time.monotonic()
    output.mkdir(parents=True, exist_ok=False)
    condition = plan['conditions'][spec['condition_id']]
    result = {**spec, 'condition': condition, 'world': condition['world'],
        'frame_profile': plan['frame_profile'], 'plan_sha256': plan['_sha256'],
        'success': False, 'errors': [], 'window': None}
    result['provenance'] = provenance(root, plugin)
    source_world = root / 'worlds' / (condition['world'] + '.sdf')
    tree = ET.parse(source_world)
    world = tree.getroot().find('world')
    world.find('./include/pose').text = ' '.join(map(str, condition['initial_pose']))
    pacing = plan.get('requested_real_time_factor', 1)
    result['requested_real_time_factor'] = pacing
    if pacing != 1:
        assert world.find('physics') is None, 'Reconcile explicit upstream physics before changing pacing'
        physics = ET.SubElement(world, 'physics', name='calibration_wall_pacing', type='ignored')
        ET.SubElement(physics, 'max_step_size').text = '0.001'
        ET.SubElement(physics, 'real_time_factor').text = str(pacing)
    observer = ET.SubElement(world, 'plugin', filename=str(plugin), name='rosm2::CalibrationObserver')
    status_file = Path('/tmp') / (spec['run_id'] + '-status.json')
    result['instrumentation'] = {'truth_period_ns': 1000000 if condition['mode'] in ('motion', 'contact') else 5000000,
                                 'record_contacts': condition['mode'] == 'contact',
                                 'full_rate_after_ns': plan.get('full_rate_after_ns', 0)}
    assert plan['settling']['minimum_sim_seconds'] * 1e9 >= result['instrumentation']['full_rate_after_ns']
    for key, value in [('output_path', output / 'steps.jsonl.gz'), ('status_path', status_file),
                       ('model_name', 'turtlebot3_burger'), ('imu_link_name', 'imu_link'),
                       ('sample_period_ns', result['instrumentation']['truth_period_ns']),
                       ('full_rate_after_ns', result['instrumentation']['full_rate_after_ns']),
                       ('record_contacts', str(result['instrumentation']['record_contacts']).lower())]:
        ET.SubElement(observer, key).text = str(value)
    # Pacing, when explicitly requested, changes the wall-time target only.
    # Physics timestep, sensor rates/noise and model SDF are unchanged.
    world_file = output / 'world.sdf'
    tree.write(world_file, encoding='unicode', xml_declaration=True)
    result['expected'] = {'boxes': geometry(world), 'gravity_world_m_s2': [0., 0., -9.8],
        'ground_plane': {'z_m': 0, 'min_xy_m': [-50, -50], 'max_xy_m': [50, 50]},
        'lidar': {'threshold_m': .5, 'ray_indices': condition.get('ray_indices', [0]), 'angle_min_rad': 0., 'angle_max_rad': 6.28, 'samples': 360}}
    if 'nominal_front_range_m' in condition:
        result['expected']['lidar']['nominal_front_range_m'] = condition['nominal_front_range_m']
    model_path = Path(json.loads((root / 'assets.json').read_text())['models']) / 'turtlebot3_burger/model.sdf'
    drive = ET.parse(model_path).find(".//plugin[@name='gz::sim::systems::DiffDrive']")
    assert drive is not None
    result['expected']['drive'] = {
        'wheel_radius_m': float(drive.findtext('wheel_radius')),
        'wheel_separation_m': float(drive.findtext('wheel_separation')),
        'max_linear_acceleration_m_s2': float(drive.findtext('max_linear_acceleration')),
        'source_sha256': digest(model_path),
    }
    result['world_sha256'] = digest(world_file)
    os.environ['GZ_PARTITION'] = 'rosm2-calibration-' + spec['run_id']
    os.environ['GZ_SIM_RESOURCE_PATH'] = json.loads((root / 'assets.json').read_text())['models']
    trace = Trace(output)
    children, logs = [], []
    probe = None

    def start(name, cmd):
        result.setdefault('process_commands', {})[name] = cmd
        log = open(output / (name + '.log'), 'w'); logs.append(log)
        child = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        children.append(child)
        return child

    def control(request):
        call = subprocess.run(['gz', 'service', '-s', f"/world/{condition['world']}/control",
            '--reqtype', 'gz.msgs.WorldControl', '--reptype', 'gz.msgs.Boolean',
            '--timeout', '5000', '--req', request], capture_output=True, text=True, timeout=10, check=True)
        assert 'data: true' in call.stdout, call.stdout + call.stderr
        trace.write('control', {'request': request, 'response': call.stdout})

    def spin_until(predicate, timeout):
        deadline = time.monotonic() + timeout
        while not predicate():
            rclpy.spin_once(probe, timeout_sec=.01)
            assert not any(child.poll() is not None for child in children), 'Owned child exited unexpectedly'
            assert time.monotonic() < deadline, 'Calibration timeout'

    try:
        # A previous run with this ID may have used a different evidence root.
        # Only this launch may supply the settling status.
        status_file.unlink(missing_ok=True)
        rclpy.init()
        start('gazebo', ['gz', 'sim', '-s', '--headless-rendering', '--seed', str(spec['seed']),
                         '-v', '3', str(world_file)])
        bridges = []
        for topic, ros_type, gz_type, direction in [
            ('clock', 'rosgraph_msgs/msg/Clock', 'Clock', 'GZ_TO_ROS'),
            ('cmd_vel', 'geometry_msgs/msg/Twist', 'Twist', 'ROS_TO_GZ'),
            ('scan', 'sensor_msgs/msg/LaserScan', 'LaserScan', 'GZ_TO_ROS'),
            ('odom', 'nav_msgs/msg/Odometry', 'Odometry', 'GZ_TO_ROS'),
            ('tf', 'tf2_msgs/msg/TFMessage', 'Pose_V', 'GZ_TO_ROS'),
            ('joint_states', 'sensor_msgs/msg/JointState', 'Model', 'GZ_TO_ROS'),
            ('imu', 'sensor_msgs/msg/Imu', 'IMU', 'GZ_TO_ROS')]:
            bridges.append(dict(ros_topic_name='/' + topic, gz_topic_name='/' + topic,
                ros_type_name=ros_type, gz_type_name='gz.msgs.' + gz_type,
                direction=direction, publisher_queue=10, subscriber_queue=10))
        bridge_file = output / 'bridge.yaml'
        bridge_file.write_text(yaml.safe_dump(bridges))
        start('bridge', ['ros2', 'run', 'ros_gz_bridge', 'parameter_bridge', '--ros-args',
                        '-p', f'config_file:={bridge_file}', '-p', 'use_sim_time:=true'])
        params = output / 'robot-state-publisher.yaml'
        params.write_text(yaml.safe_dump({'robot_state_publisher': {'ros__parameters': {
            'robot_description': (root / 'burger.urdf').read_text(), 'use_sim_time': True}}}))
        start('robot-state-publisher', ['ros2', 'run', 'robot_state_publisher', 'robot_state_publisher',
                                     '--ros-args', '--params-file', str(params)])
        probe = Probe(trace, condition)
        spin_until(lambda: '/tf_static' in probe.last and '/robot_description' in probe.last, 45)
        control('pause: false')
        unpaused_wall = time.monotonic()
        settle = plan['settling']
        stable_since, last_status_ns = None, -1
        settle_observations = []
        deadline = time.monotonic() + settle['maximum_sim_seconds'] * 3 + 30
        while probe.start_ns is None:
            rclpy.spin_once(probe, timeout_sec=.01)
            assert time.monotonic() < deadline, 'Settling wall timeout'
            assert not any(child.poll() is not None for child in children), 'Owned child exited during settling'
            try:
                status = json.loads(status_file.read_text())
            except FileNotFoundError:
                # First status is published after 100 steps. Keep this channel
                # on container-local storage, outside VirtioFS rename races.
                continue
            now_ns = status['sim_ns']
            if now_ns == last_status_ns:
                continue
            last_status_ns = now_ns
            # Status fields are numerical world velocities from physics, not IMU noise.
            body = status.get('base', {})
            lv, av = body.get('linear_velocity_world_m_s'), body.get('angular_velocity_world_rad_s')
            assert lv is not None and av is not None, status
            speed = math.sqrt(sum(v*v for v in lv))
            angular = math.sqrt(sum(v*v for v in av))
            stable = speed <= settle['max_linear_speed_m_s'] and angular <= settle['max_angular_speed_rad_s']
            stable_since = now_ns if stable and stable_since is None else (stable_since if stable else None)
            settle_observations.append({'sim_ns': now_ns, 'speed_m_s': speed, 'angular_speed_rad_s': angular})
            if now_ns >= settle['minimum_sim_seconds'] * 1e9 and stable_since is not None and (
                    now_ns-stable_since >= settle['stable_seconds'] * 1e9):
                assert '/imu' in probe.last and '/scan' in probe.last, 'Missing actual sensors'
                # Start on a future command-timer grid after both observed
                # physical settling and the node's current simulation clock.
                newest_ns = max(now_ns, probe.get_clock().now().nanoseconds)
                probe.start_ns = (newest_ns // 100_000_000 + 1) * 100_000_000
            assert now_ns <= settle['maximum_sim_seconds'] * 1e9, 'Robot did not meet settling criterion'
            assert time.monotonic() < deadline, 'Settling wall timeout'
        result['settling_observations'] = settle_observations
        result['window'] = {'start_ns': probe.start_ns,
                            'end_ns': probe.start_ns + int(condition['seconds'] * 1e9)}
        trace.write('collection_window', result['window'])
        spin_until(lambda: probe.sim * 1e9 >= result['window']['end_ns'], condition['seconds'] * 3 + 30)
        probe.timer.cancel()
        probe.publisher.publish(Twist())
        control('pause: true')
        until = time.monotonic() + .3
        while time.monotonic() < until:
            rclpy.spin_once(probe, timeout_sec=.01)
        result['final_sim'] = probe.sim
        result['unpaused_wall_seconds'] = time.monotonic() - unpaused_wall
        result['observed_collection_rtf'] = probe.sim / result['unpaused_wall_seconds']
        result['commands'] = probe.commands
        result['received_counts'] = dict(probe.samples)
        result['cadence'] = {}
        for topic, values in probe.stamps.items():
            stamps = sorted(values)
            if len(stamps) > 1:
                result['cadence'][topic] = {'unique_stamps': len(stamps),
                    'observed_hz': (len(stamps)-1)*1e9/(stamps[-1]-stamps[0])}
        result['physics'] = inspect(condition['world'], output)
        assert result['physics']['PhysicsEnginePlugin'] == 'gz-physics-dartsim-plugin'
        assert len(probe.last['/scan'].ranges) == 360
        assert probe.last['/imu'].header.frame_id == 'turtlebot3_burger/imu_link/tb3_imu'
        result['success'] = True
    except BaseException as error:
        result['errors'].append(f'{type(error).__name__}: {error}')
        raise
    finally:
        error_in_flight = sys.exc_info()[0] is not None

        def cleanup(label, action):
            try:
                return action()
            except BaseException as error:
                result['success'] = False
                result['errors'].append(f'Cleanup {label}: {type(error).__name__}: {error}')
                return None

        if probe is not None:
            cleanup('probe', probe.destroy_node)
        cleanup('ROS context', rclpy.try_shutdown)
        for child in reversed(children):
            if cleanup(f'child {child.pid}', lambda child=child: stop_child(child)):
                result['success'] = False
                result['errors'].append(f'Cleanup child {child.pid}: forced shutdown; evidence may be incomplete')
        result['child_exit_codes'] = [child.returncode for child in children]
        for index, log in enumerate(logs):
            cleanup(f'log {index}', log.close)
        cleanup('trace', trace.close)

        def copy_status():
            try:
                shutil.copyfile(status_file, output / 'status.json')
            except FileNotFoundError:
                pass

        cleanup('status', copy_status)
        result['storage_bytes'], result['files_sha256'] = 0, {}
        paths = cleanup('evidence listing', lambda: sorted(output.rglob('*'))) or []
        for path in paths:
            def record_file(path=path):
                if path.is_file():
                    result['storage_bytes'] += path.stat().st_size
                    result['files_sha256'][str(path.relative_to(output))] = digest(path)
            cleanup(f'evidence {path.name}', record_file)
        result['total_wall_seconds'] = time.monotonic() - started_wall
        (output / 'result.json').write_text(json.dumps(clean(result), indent=2, allow_nan=False) + '\n')
        print(json.dumps({key: result.get(key) for key in ('run_id', 'success', 'errors', 'window', 'storage_bytes')}), flush=True)
        if not result['success'] and not error_in_flight:
            raise RuntimeError('Run cleanup failed; failure details preserved in result.json')


def main(args):
    plan = json.loads(args.plan.read_text())
    plan['_sha256'] = digest(args.plan)
    if not args.root.exists():
        prepare(Path('/reference'), args.root)
    args.output.mkdir(parents=True, exist_ok=True)
    saved_plan = args.output / 'plan.json'
    if saved_plan.exists():
        assert digest(saved_plan) == plan['_sha256'], 'Existing evidence has a different plan; it is preserved'
    else:
        assert not any(args.output.iterdir()), 'Existing evidence has no plan; it is preserved'
    current = provenance(args.root, args.plugin)
    for key, expected in plan.get('collector_sha256', {}).items():
        assert current[key] == expected, 'Frozen collector changed: ' + key
    run_ids = [spec['run_id'] for spec in plan['runs']]
    assert len(run_ids) == len(set(run_ids)), 'Duplicate run IDs'
    assert not args.only or set(args.only) <= set(run_ids), 'Unknown selected run'
    for target in args.output.iterdir():
        if not target.is_dir():
            continue
        assert target.name in run_ids and (target / 'result.json').exists(), 'Unknown/incomplete prior run: ' + str(target)
        prior = json.loads((target / 'result.json').read_text())
        assert prior.get('success') and prior.get('plan_sha256') == plan['_sha256'], 'Prior incomplete/different run: ' + str(target)
        assert prior.get('provenance') == current, 'Prior run used different collector or profile: ' + str(target)
        hashes = prior.get('files_sha256')
        assert hashes and {'trace.jsonl.gz', 'steps.jsonl.gz', 'world.sdf'} <= hashes.keys(), 'Missing evidence hashes'
        for name, expected in hashes.items():
            path = target / name
            assert path.is_file() and digest(path) == expected, 'Missing/changed evidence: ' + str(path)
    if not saved_plan.exists():
        shutil.copyfile(args.plan, saved_plan)
    for spec in plan['runs']:
        if args.only and spec['run_id'] not in args.only:
            continue
        target = args.output / spec['run_id']
        if target.exists():
            continue
        free = shutil.disk_usage(args.output).free
        assert free >= plan['storage']['minimum_free_bytes'], f'Insufficient disk reserve: {free}'
        run_one(spec, plan, args.root, target, args.plugin)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--plan', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--root', type=Path, default=Path('/frame-reference'))
    parser.add_argument('--plugin', type=Path, default=Path('/calibration-build/libcalibration-observer.so'))
    parser.add_argument('--only', nargs='*')
    main(parser.parse_args())
