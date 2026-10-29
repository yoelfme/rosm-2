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


if __name__ == '__main__':
    unittest.main()
