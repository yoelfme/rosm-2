#!/usr/bin/env python3
"""Native regression: invoke with the selected recorder Python and environment."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

import rosbag2_py
from rclpy.serialization import serialize_message
from rosgraph_msgs.msg import Clock
from sensor_msgs.msg import Imu, LaserScan
from std_msgs.msg import String

parser = argparse.ArgumentParser()
parser.add_argument('--output', type=Path, required=True)
args = parser.parse_args()
args.output.mkdir(parents=True, exist_ok=False)
bag = args.output / 'mixed-bag'
writer = rosbag2_py.SequentialWriter()
writer.open(rosbag2_py.StorageOptions(uri=str(bag), storage_id='sqlite3'),
            rosbag2_py.ConverterOptions('', ''))
clock = Clock()
clock.clock.sec = 17
clock.clock.nanosec = 234
imu = Imu()
imu.header.frame_id = 'native_sensor'
imu.angular_velocity.z = 1.25
# A lidar ray with no return reads inf, as every scan in the fsm-demo worlds does.
scan = LaserScan()
scan.ranges = [0.5, float('inf'), float('nan')]
records = [('/text', 'std_msgs/msg/String', String(data='retained string'), 100),
           ('/clock', 'rosgraph_msgs/msg/Clock', clock, 200),
           ('/imu', 'sensor_msgs/msg/Imu', imu, 300),
           ('/scan', 'sensor_msgs/msg/LaserScan', scan, 400)]
for index, (topic, kind, message, stamp) in enumerate(records):
    writer.create_topic(rosbag2_py.TopicMetadata(id=index+1, name=topic, type=kind,
                                               serialization_format='cdr'))
    writer.write(topic, serialize_message(message), stamp)
writer.close()
command = [sys.executable, '-I', '-B', str(Path(__file__).resolve().parents[1] /
           'workers/reset/inspect_bag.py'), str(bag)]
result = subprocess.run(command, capture_output=True, text=True)
(args.output / 'inspection.stdout').write_text(result.stdout)
(args.output / 'inspection.stderr').write_text(result.stderr)
assert result.returncode == 0, result.stderr
receipt = json.loads(result.stdout)
assert receipt['messages'] == receipt['metadata_messages'] == 4
assert receipt['topics'] == {'/text': 1, '/clock': 1, '/imu': 1, '/scan': 1}
assert receipt['last']['/text']['data'] == 'retained string'
assert receipt['last']['/clock']['type'] == 'rosgraph_msgs/msg/Clock'
assert receipt['last']['/clock']['fields']['clock'] == {'sec': 17, 'nanosec': 234}
assert receipt['last']['/imu']['fields']['angular_velocity']['z'] == 1.25
assert receipt['last']['/imu']['fields']['header']['frame_id'] == 'native_sensor'
assert receipt['last']['/imu']['timestamp'] == 300
# The coordinator's JSON reader refuses Infinity and NaN, and a refused
# receipt fails the Reset that stopped the recorder.
assert 'Infinity' not in result.stdout and 'NaN' not in result.stdout, result.stdout
assert receipt['last']['/scan']['fields']['ranges'] == [0.5, '.inf', '.nan']

# Missing support and corrupt payloads must not become a successful inspection.
for name, kind, payload in [('unavailable', 'missing_package/msg/Reading', serialize_message(clock)),
                             ('corrupt', 'rosgraph_msgs/msg/Clock', b'bad')]:
    damaged = args.output / name
    writer = rosbag2_py.SequentialWriter()
    writer.open(rosbag2_py.StorageOptions(uri=str(damaged), storage_id='sqlite3'),
                rosbag2_py.ConverterOptions('', ''))
    writer.create_topic(rosbag2_py.TopicMetadata(id=1, name='/bad', type=kind,
                                               serialization_format='cdr'))
    writer.write('/bad', payload, 400)
    writer.close()
    result = subprocess.run([*command[:-1], str(damaged)], capture_output=True, text=True)
    (args.output / f'{name}.stdout').write_text(result.stdout)
    (args.output / f'{name}.stderr').write_text(result.stderr)
    assert result.returncode != 0 and not result.stdout.strip(), (name, result)
(args.output / 'result.json').write_text(json.dumps({'result': 'pass', 'messages': 3,
    'negative_cases': ['unavailable type support rejected', 'corrupt CDR rejected']})+'\n')
print('Native mixed-type bag inspection and negative cases passed')
