#!/usr/bin/env python3
"""The bridge's ROS-side field conversions (#209, spec #185): a Gazebo sample
recorded from the TurtleBot3 Burger, in the exchange form the native emits,
becomes the ROS message field by field. Runs without rclpy."""
import json
import runpy
import unittest
from pathlib import Path

root = Path(__file__).resolve().parents[1]
convert = runpy.run_path(str(root/'workers/bridge/convert.py'))
fixtures = root/'crates/rosm-bridge/tests/fixtures'


class OdometryConversion(unittest.TestCase):
    def setUp(self):
        self.fixture = json.loads((fixtures/'odometry.json').read_text())

    def test_the_recorded_burger_sample_becomes_every_field_of_the_odometry(self):
        message = convert['odometry'](self.fixture['mapping'], self.fixture['packet'])
        # The literals are the recorded run's numbers (fixtures/odometry.json),
        # not a recomputation; both covariances are zero, meaning unknown.
        self.assertEqual(message, {
            'header': {'stamp': {'sec': 8, 'nanosec': 721000000}, 'frame_id': 'odom'},
            'child_frame_id': 'base_footprint',
            'pose': {'pose': {'position': {'x': 0.6463333357716491, 'y': 0.6904668653365489, 'z': 0.0},
                              'orientation': {'x': 0.0, 'y': 0.0, 'z': 0.7198248741309287, 'w': 0.6941557106171445}},
                     'covariance': [0.0]*36},
            'twist': {'twist': {'linear': {'x': 0.2000000000001667, 'y': 0.0, 'z': 0.0},
                                'angular': {'x': 0.0, 'y': 0.0, 'z': 0.3000000000023817}},
                      'covariance': [0.0]*36},
        })
        self.assertTrue(all(isinstance(v, float) for v in message['pose']['pose']['position'].values()))

    def test_a_mapping_without_child_frame_id_leaves_the_field_empty(self):
        mapping = dict(self.fixture['mapping'], child_frame_id=None)
        self.assertEqual(convert['odometry'](mapping, self.fixture['packet'])['child_frame_id'], '')


class TfConversion(unittest.TestCase):
    def setUp(self):
        self.fixture = json.loads((fixtures/'tf.json').read_text())

    def test_the_recorded_burger_pose_v_becomes_one_transform_with_its_entry_s_frames(self):
        message = convert['tf'](self.fixture['mapping'], self.fixture['packet'])
        # The literals are the recorded run's numbers (fixtures/tf.json): the
        # frames and the stamp come from the Pose_V entry's own header.
        self.assertEqual(message, {'transforms': [{
            'header': {'stamp': {'sec': 8, 'nanosec': 612000000}, 'frame_id': 'odom'},
            'child_frame_id': 'base_footprint',
            'transform': {'translation': {'x': 0.6459158358417524, 'y': 0.7000576995670189, 'z': 0.0},
                          'rotation': {'x': 0.0, 'y': 0.0, 'z': 0.7248040942854763, 'w': 0.6889550238636847}}}]})

    def test_an_entry_with_an_empty_frame_is_refused_with_its_index(self):
        for field in ('frame_id', 'child_frame_id'):
            packet = json.loads(json.dumps(self.fixture['packet']))
            packet['data']['transforms'][0][field] = ''
            with self.assertRaises(ValueError) as refused:
                convert['tf'](self.fixture['mapping'], packet)
            self.assertIn('entry 0', str(refused.exception))
            self.assertIn(field, str(refused.exception))


class TfExchangeCheck(unittest.TestCase):
    """The exchange check of workers/bridge/common.py on the tf packet shape,
    on a bare Protocol (its constructor writes a hello and starts threads)."""
    def setUp(self):
        self.fixture = json.loads((fixtures/'tf.json').read_text())
        common = runpy.run_path(str(root/'workers/bridge/common.py'))
        self.protocol = common['Protocol'].__new__(common['Protocol'])
        self.protocol.identity = {'run': 1}
        self.protocol.mappings = {'tf': self.fixture['mapping']}
        self.protocol.received_sequence = {}
        self.protocol.received_stamp = {}

    def packet(self):
        return dict(self.fixture['packet'], version=1, identity={'run': 1}, data=json.loads(json.dumps(self.fixture['packet']['data'])))

    def test_the_recorded_packet_passes_and_a_malformed_entry_is_refused(self):
        self.assertEqual(self.protocol.validate(self.packet(), ('tf',))['id'], 'tf')
        for broken in ({'transforms': []}, {'transforms': [dict(self.packet()['data']['transforms'][0], frame_id=3)]},
                       {'transforms': [dict(self.packet()['data']['transforms'][0], translation=[0.0, float('inf'), 0.0])]}):
            packet = dict(self.packet(), sequence=2, data=broken)
            with self.assertRaises(ValueError):
                self.protocol.validate(packet, ('tf',))


class JointStateConversion(unittest.TestCase):
    def test_the_recorded_burger_sample_becomes_the_two_wheel_joints_with_empty_effort(self):
        fixture = json.loads((fixtures/'joint_state.json').read_text())
        message = convert['joint_state'](fixture['mapping'], fixture['packet'])
        # The literals are the recorded run's numbers (fixtures/joint_state.json);
        # effort is empty because the JointStatePublisher system writes none.
        self.assertEqual(message, {
            'header': {'stamp': {'sec': 8, 'nanosec': 879000000}, 'frame_id': ''},
            'name': ['wheel_left_joint', 'wheel_right_joint'],
            'position': [29.85030303127021, 38.15575757454866],
            'velocity': [5.333333333331465, 6.787878787888734],
            'effort': [],
        })


def bare_protocol(mappings):
    """A Protocol without its constructor, which writes a hello and starts threads."""
    common = runpy.run_path(str(root/'workers/bridge/common.py'))
    protocol = common['Protocol'].__new__(common['Protocol'])
    protocol.identity = {'run': {'generation': 1}}
    protocol.mappings = {m['id']: m for m in mappings}
    protocol.received_sequence = {}
    protocol.received_stamp = {}
    return protocol


def mapping(id, kind, frame_id=None):
    return {'id': id, 'kind': kind, 'gz_topic': '/'+id, 'ros_topic': '/'+id, 'frame_id': frame_id,
            'qos': {'reliability': 'reliable', 'depth': 10}}


def packet(id, data, stamp_ns=1_500_000_000, sequence=1):
    return {'version': 1, 'identity': {'run': {'generation': 1}}, 'mapping': id, 'sequence': sequence,
            'stamp_ns': stamp_ns, 'data': data}


CAMERA_INFO = {'frame': 'lidar_post::post::camera', 'width': 640, 'height': 480, 'distortion_model': 'plumb_bob',
               'd': [0.0]*5, 'k': [554.38, 0.0, 320.5, 0.0, 554.38, 240.5, 0.0, 0.0, 1.0],
               'r': [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
               'p': [554.38, 0.0, 320.5, 0.0, 0.0, 554.38, 240.5, 0.0, 0.0, 0.0, 1.0, 0.0]}
NAV_SAT = {'frame': 'moving_body::body::navsat', 'latitude': -22.986687, 'longitude': -43.202501, 'altitude': 1.0}


class CommandKinds(unittest.TestCase):
    """The ROS to Gazebo kinds of #322: unstamped like twist, the Harmonic
    adapter's check on what the ROS adapter sends."""
    def test_twist_stamped_int32_and_string_commands_pass_and_malformed_ones_are_refused(self):
        kinds = ('twist', 'twist_stamped', 'int32', 'string', 'bulk_release')
        for kind, good, bad in [('twist_stamped', {'linear': [0.5, 0, 0], 'angular': [0, 0, 0.25]}, {'linear': [0.5, 0], 'angular': [0, 0, 0]}),
                                ('int32', {'data': -7}, {'data': 2**31}),
                                ('int32', {'data': 2**31-1}, {'data': 1.5}),
                                ('string', {'data': 'go'}, {'data': 3})]:
            protocol = bare_protocol([mapping('c', kind)])
            self.assertEqual(protocol.validate(packet('c', good, stamp_ns=None), kinds)['id'], 'c', kind)
            with self.assertRaises(ValueError, msg=f'{kind} {bad}'):
                protocol.validate(packet('c', bad, stamp_ns=None, sequence=2), kinds)
            with self.assertRaises(ValueError, msg=f'{kind} stamped'):
                protocol.validate(packet('c', good, sequence=3), kinds)


class SensorKinds(unittest.TestCase):
    """The Gazebo to ROS kinds of #322 and the frame rule: an absent frame_id
    copies the frame of the Gazebo header, a declared one wins."""
    def test_camera_info_becomes_every_field_with_the_copied_or_declared_frame(self):
        kinds = ('camera_info',)
        protocol = bare_protocol([mapping('info', 'camera_info')])
        sample = packet('info', CAMERA_INFO)
        self.assertEqual(protocol.validate(sample, kinds)['id'], 'info')
        message = convert['camera_info'](mapping('info', 'camera_info'), sample)
        self.assertEqual(message, {'header': {'stamp': {'sec': 1, 'nanosec': 500000000}, 'frame_id': 'lidar_post::post::camera'},
                                   'width': 640, 'height': 480, 'distortion_model': 'plumb_bob', 'd': [0.0]*5,
                                   'k': CAMERA_INFO['k'], 'r': CAMERA_INFO['r'], 'p': CAMERA_INFO['p']})
        declared = convert['camera_info'](mapping('info', 'camera_info', 'camera_optical'), sample)
        self.assertEqual(declared['header']['frame_id'], 'camera_optical')
        for changes in ({'k': [1.0]*8}, {'p': [float('inf')]+[0.0]*11}, {'frame': 3}, {'width': -1}):
            with self.assertRaises(ValueError, msg=changes):
                protocol.validate(packet('info', dict(CAMERA_INFO, **changes), sequence=2), kinds)

    def test_nav_sat_becomes_a_fix_with_unknown_covariance(self):
        protocol = bare_protocol([mapping('fix', 'nav_sat_fix')])
        sample = packet('fix', NAV_SAT)
        self.assertEqual(protocol.validate(sample, ('nav_sat_fix',))['id'], 'fix')
        self.assertEqual(convert['nav_sat_fix'](mapping('fix', 'nav_sat_fix'), sample), {
            'header': {'stamp': {'sec': 1, 'nanosec': 500000000}, 'frame_id': 'moving_body::body::navsat'},
            'status': {'status': 0, 'service': 1}, 'latitude': -22.986687, 'longitude': -43.202501, 'altitude': 1.0,
            'position_covariance': [0.0]*9, 'position_covariance_type': 0})
        with self.assertRaises(ValueError):
            protocol.validate(packet('fix', dict(NAV_SAT, latitude=float('nan')), sequence=2), ('nav_sat_fix',))

    def test_a_gazebo_int32_is_stamped_and_in_range(self):
        # The Gazebo to ROS Int32 (#330): the gz header stamp rides along, 0 when the publisher sets none.
        protocol = bare_protocol([mapping('button', 'int32_to_ros')])
        self.assertEqual(protocol.validate(packet('button', {'data': -7}, stamp_ns=0), ('int32_to_ros',))['id'], 'button')
        for bad in ({'data': 2**31}, {'data': 1.5}, {'data': 1, 'frame': ''}):
            with self.assertRaises(ValueError, msg=bad):
                protocol.validate(packet('button', bad, sequence=2), ('int32_to_ros',))
        with self.assertRaises(ValueError):
            protocol.validate(packet('button', {'data': 1}, stamp_ns=None, sequence=3), ('int32_to_ros',))

    def test_an_odometry_without_frame_id_copies_the_header_frame(self):
        fixture = json.loads((fixtures/'odometry.json').read_text())
        sample = dict(fixture['packet'], data=dict(fixture['packet']['data'], frame='burger/odom'))
        message = convert['odometry'](dict(fixture['mapping'], frame_id=None), sample)
        self.assertEqual(message['header']['frame_id'], 'burger/odom')
        self.assertEqual(convert['odometry'](fixture['mapping'], sample)['header']['frame_id'], 'odom')


if __name__ == '__main__':
    unittest.main()
