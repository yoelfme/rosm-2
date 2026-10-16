"""Independent, ordinary native ROS publisher; no ROSM protocol or owned run."""
import argparse
import json
import sys
from pathlib import Path

p = argparse.ArgumentParser()
p.add_argument('--overlay', action='append', default=[])
p.add_argument('--custom', action='store_true')
p.add_argument('--unverified-hash', action='store_true')
p.add_argument('--name', default='independent_peer')
p.add_argument('--topic', default='/native_sample')
a = p.parse_args()
sys.path[:0] = [str(Path(x)/'lib/python3.12/site-packages') for x in a.overlay]
import rclpy
from rclpy.executors import ExternalShutdownException
if a.custom:
    from rosm_context_interfaces.msg import Sample
else:
    from std_msgs.msg import String as Sample
rclpy.init(args=[])
node = rclpy.create_node(a.name)
if a.unverified_hash:
    # Real native failure fixture: emulate legacy type support without an RIHS
    # identity by clearing its mutable generated C hash version before discovery.
    # No rclpy calls or messages are mocked or replaced.
    import ctypes
    class TypeHash(ctypes.Structure):
        _fields_ = [('version',ctypes.c_uint8),('value',ctypes.c_uint8*32)]
    native = ctypes.CDLL(str(Path(a.overlay[0])/'lib/librosm_context_interfaces__rosidl_generator_c.dylib'))
    get_hash = native.rosm_context_interfaces__msg__Sample__get_type_hash
    get_hash.argtypes = [ctypes.c_void_p]; get_hash.restype = ctypes.POINTER(TypeHash)
    get_hash(None).contents.version = 0
publisher = node.create_publisher(Sample, a.topic, 10)
message = Sample()
if a.custom:
    if hasattr(message, 'text'):
        message.text = 'overlay-v1'
        message.sequence = 27
    else:
        message.reading = 27.5
        message.labels = ['overlay-v2', 'native']
else:
    message.data = 'independent-native-peer'
node.create_timer(.05, lambda: publisher.publish(message))
print(json.dumps({'ready': True, 'name': a.name, 'type': str(Sample.get_fields_and_field_types())}), flush=True)
try:
    rclpy.spin(node)
except (KeyboardInterrupt, ExternalShutdownException):
    pass
finally:
    node.destroy_node()
    if rclpy.ok():
        rclpy.shutdown()
