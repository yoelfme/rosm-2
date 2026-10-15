#!/usr/bin/env python3
"""Exercise actual Jazzy TF consumers against a description-only reference profile."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import shutil
import sys

sys.path.insert(0, '/reference-tools')
import capture
from inspect_state import component_id
from google.protobuf.text_format import Parse
from gz.msgs10.serialized_map_pb2 import SerializedStepMap
from rclpy.time import Time
from tf2_ros import Buffer, TransformListener
from profile import EXPECTED, IMU_FRAME, prepare


def xyz(transform):
    v = transform.transform.translation
    return [v.x, v.y, v.z]


def assert_close(actual, expected, tolerance=1e-9):
    assert len(actual) == len(expected) and all(abs(a-b) <= tolerance
        for a, b in zip(actual, expected)), (actual, expected)


def sensor_lookups(node):
    found = {}
    for topic, expected in [('/imu', IMU_FRAME), ('/scan', 'base_scan')]:
        message = node.last[topic]
        assert message.header.frame_id == expected, (topic, message.header.frame_id)
        t = node.tf_buffer.lookup_transform('base_link', expected, Time())
        assert_close(xyz(t), EXPECTED[expected])
        q = t.transform.rotation
        assert_close([q.x, q.y, q.z, q.w], [0, 0, 0, 1])
        found[topic] = {'header_frame': expected, 'base_link_translation_m': xyz(t),
                       'rotation_xyzw': [q.x, q.y, q.z, q.w]}
    return found


class FrameProbe(capture.Probe):
    def __init__(self, trace, mode):
        super().__init__(trace, mode)
        self.tf_buffer = Buffer()
        self.tf_listener = TransformListener(self.tf_buffer, self)

    def graph(self):
        graph = super().graph()
        assert len(graph['/tf_static']['publishers']) == 1, graph['/tf_static']
        self.trace.write('sensor_frame_checks', sensor_lookups(self))
        return graph


def verify_static(snapshot):
    transforms = snapshot['/tf_static']['transforms']
    by_child = {}
    for t in transforms:
        assert t['child_frame_id'] not in by_child, 'Duplicate static child'
        by_child[t['child_frame_id']] = t
    for child, parent, expected in [('imu_link', 'base_link', EXPECTED['imu_link']),
                                    ('base_scan', 'base_link', EXPECTED['base_scan']),
                                    (IMU_FRAME, 'imu_link', [0., 0., 0.])]:
        t = by_child[child]
        assert t['header']['frame_id'] == parent
        assert_close(list(t['transform']['translation'].values()), expected)
        assert_close(list(t['transform']['rotation'].values()), [0, 0, 0, 1])
    return {'retained_static_edges': len(transforms), 'measurement_edges_correct': True}


def runtime_sensor_poses(path):
    msg = Parse(gzip.open(path, 'rt').read(), SerializedStepMap())
    by_name = {}
    for entity in msg.state.entities.values():
        cs = {c.type: c.component for c in entity.components.values()}
        name = cs.get(component_id('Name'), b'').decode()
        if name in ('base_link', 'imu_link', 'base_scan', 'tb3_imu', 'hls_lfcd_lds'):
            assert name not in by_name, 'Ambiguous entity: ' + name
            by_name[name] = {'pose': [float(v) for v in cs[component_id('Pose')].decode().split()],
                             'parent': cs.get(component_id('ParentEntity'), b'').decode()}
    # The links share a model-frame origin. Compare numerical runtime poses,
    # allowing serialization roundoff, before using sensor-local coordinates.
    for name in ('imu_link', 'base_scan'):
        assert_close(by_name[name]['pose'], by_name['base_link']['pose'])
    assert_close(by_name['tb3_imu']['pose'], [0, 0, 0, 0, 0, 0])
    assert_close(by_name['hls_lfcd_lds']['pose'], [-.032, 0, .171, 0, 0, 0])
    return by_name


def verify_trace(path):
    stamps = {'/scan': [], '/imu': [], '/odom': [], '/joint_states': [], '/clock': []}
    parents = {}
    lookups = []
    imu_values = []
    with gzip.open(path, 'rt') as src:
        for line in src:
            event = json.loads(line)
            topic, msg = event['channel'], event['message']
            if topic in stamps:
                stamp = msg['clock'] if topic == '/clock' else msg['header']['stamp']
                stamps[topic].append(stamp['sec'] * 1_000_000_000 + stamp['nanosec'])
            if topic in ('/tf', '/tf_static'):
                for t in msg['transforms']:
                    parents.setdefault(t['child_frame_id'], set()).add(t['header']['frame_id'])
            if topic == '/imu':
                assert msg['header']['frame_id'] == IMU_FRAME
                imu_values.append(msg['angular_velocity']['z'])
            if topic == 'sensor_frame_checks':
                lookups.append(msg)
    assert all(len(p) == 1 for p in parents.values()), parents
    for frame in (IMU_FRAME, 'base_scan'):
        seen, current = set(), frame
        while current != 'odom':
            assert current not in seen, 'TF cycle'
            seen.add(current)
            current = next(iter(parents[current]))
    assert lookups, 'No actual TF consumer lookup result'
    assert max(imu_values) - min(imu_values) > .1, 'Turn stimulus not observed by IMU'
    rates = {}
    for topic, values in stamps.items():
        unique = sorted(set(values))
        assert len(unique) > 1, topic
        rates[topic] = {'unique_stamps': len(unique),
                        'observed_hz': (len(unique)-1)*1e9/(unique[-1]-unique[0])}
    for topic, expected in [('/scan', 5), ('/imu', 200), ('/odom', 50),
                            ('/joint_states', 1000), ('/clock', 1000)]:
        # Instrumentation completeness/cadence smoke check, not a release margin.
        assert abs(rates[topic]['observed_hz'] - expected) < .1, (topic, rates[topic])
    return {'sensor_lookups': lookups, 'distinct_stamp_rates': rates,
            'one_parent_per_frame': True, 'both_sensor_frames_connected_to_odom': True}


def run(args):
    args.output.mkdir(parents=True, exist_ok=False)
    manifest = prepare(Path('/reference'), args.root)
    provenance = args.output / 'provenance'
    provenance.mkdir()
    for name in ('profile.json', 'assets.json', 'burger.urdf', 'vendor-burger.urdf',
                 'vendor-assets.json'):
        shutil.copyfile(args.root / name, provenance / name)
    scripts = {}
    for directory in (Path(__file__).parent, Path('/reference-tools')):
        for path in sorted(directory.glob('*.py')):
            scripts[str(path)] = hashlib.sha256(path.read_bytes()).hexdigest()
    (provenance / 'scripts.json').write_text(json.dumps(scripts, indent=2) + '\n')
    capture.Probe = FrameProbe
    trials = args.output / 'trials'
    trials.mkdir()
    report = {'profile': manifest['id'], 'success': False, 'trials': {}}
    try:
        for world in ('empty', 'obstacles', 'corridor'):
            output = trials / (world + '-motion-101')
            capture.capture(argparse.Namespace(root=args.root, world=world,
                seed=101, mode='motion', output=output))
            result = json.loads((output / 'result.json').read_text())
            report['trials'][world] = {**verify_static(result['late_join_snapshots']),
                **verify_trace(output / 'trace.jsonl.gz'),
                'runtime_sensor_poses': runtime_sensor_poses(output / 'runtime-state.pbtxt.gz')}
        report['success'] = True
    finally:
        (args.output / 'verification.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('output', type=Path)
    parser.add_argument('--root', type=Path, default=Path('/frame-reference'))
    run(parser.parse_args())
