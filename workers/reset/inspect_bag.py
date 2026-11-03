"""Read a closed upstream native bag; report metadata and actual decoded records."""
import hashlib
import json
from pathlib import Path
import runpy
import sys
import rosbag2_py
from rclpy.serialization import deserialize_message
from rosidl_runtime_py.utilities import get_message
from rosidl_runtime_py.convert import message_to_ordereddict
# A lidar ray with no return is inf; the coordinator's JSON reader refuses Infinity.
finite = runpy.run_path(str(Path(__file__).parents[1] / 'finite_json.py'))['finite']

path = Path(sys.argv[1])
info = rosbag2_py.Info().read_metadata(str(path),'sqlite3')
reader = rosbag2_py.SequentialReader()
reader.open(rosbag2_py.StorageOptions(uri=str(path),storage_id='sqlite3'),rosbag2_py.ConverterOptions('',''))
types = {topic.name: topic.type for topic in reader.get_all_topics_and_types()}
message_types = {topic: get_message(kind) for topic, kind in types.items()}
count = 0
topics = {}
last = {}
raw = {}
while reader.has_next():
    topic,data,stamp = reader.read_next()
    count += 1
    topics[topic]=topics.get(topic,0)+1
    raw[topic] = (data, stamp)
# Decode only each topic's last record: decoding every image record outlasts the stop grace (#250).
for topic, (data, stamp) in raw.items():
    message = deserialize_message(data, message_types[topic])
    last[topic]={'type': types[topic], 'fields': message_to_ordereddict(message), 'timestamp':stamp}
    # Preserve the established String fixture receipt without coercing other types.
    if types[topic] == 'std_msgs/msg/String':
        last[topic]['data'] = message.data
if count != info.message_count:
    raise RuntimeError('bag not finalized or native reader count disagrees with metadata')
print(json.dumps({'path':str(path),'messages':count,'metadata_messages':info.message_count,'topics':topics,'types':types,'last':finite(last),
    'files':[{'path':str(p.relative_to(path)),'sha256':hashlib.file_digest(p.open('rb'),'sha256').hexdigest(),'bytes':p.stat().st_size}
             for p in sorted(path.rglob('*')) if p.is_file()]}))
