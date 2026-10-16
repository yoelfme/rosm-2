"""Read a closed upstream native bag; report metadata and actual decoded records."""
import hashlib
import json
from pathlib import Path
import sys
import rosbag2_py
from rclpy.serialization import deserialize_message
from std_msgs.msg import String

path = Path(sys.argv[1])
info = rosbag2_py.Info().read_metadata(str(path),'sqlite3')
reader = rosbag2_py.SequentialReader()
reader.open(rosbag2_py.StorageOptions(uri=str(path),storage_id='sqlite3'),rosbag2_py.ConverterOptions('',''))
count = 0
topics = {}
last = {}
while reader.has_next():
    topic,data,stamp = reader.read_next()
    count += 1
    topics[topic]=topics.get(topic,0)+1
    last[topic]={'data':deserialize_message(data,String).data,'timestamp':stamp}
if count != info.message_count or count == 0:
    raise RuntimeError('bag not finalized or native reader count disagrees with metadata')
print(json.dumps({'path':str(path),'messages':count,'metadata_messages':info.message_count,'topics':topics,'last':last,
    'files':[{'path':str(p.relative_to(path)),'sha256':hashlib.sha256(p.read_bytes()).hexdigest(),'bytes':p.stat().st_size}
             for p in sorted(path.rglob('*')) if p.is_file()]}))
