"""Inspect real selected native ROS imports and a created Fast DDS publisher."""
import ctypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import importlib.metadata
import ament_index_python.packages
import rclpy
from rclpy.utilities import get_rmw_implementation_identifier
from std_msgs.msg import String
import demo_nodes_py.topics.talker

prefix = Path(os.environ['ROSM_SELECTED_PREFIX']).resolve()
# Explicitly load the three repaired re-export shims as well as ROS imports;
# otherwise their original-prefix defects could hide behind unused code paths.
repaired_shims = [ctypes.CDLL(str(prefix / 'lib' / name)) for name in ['libncurses.6.dylib', 'libncursesw.6.dylib', 'libpython3.dylib']]
rclpy.init()
node = rclpy.create_node('rosm_relocation_origin_probe')
publisher = node.create_publisher(String, '/relocation_probe', 10)
publisher.publish(String(data='native selected payload'))
lib = ctypes.CDLL(None)
lib._dyld_image_count.restype = ctypes.c_uint32
lib._dyld_get_image_name.argtypes = [ctypes.c_uint32]
lib._dyld_get_image_name.restype = ctypes.c_char_p
images = [lib._dyld_get_image_name(i).decode() for i in range(lib._dyld_image_count())]
origins = {name: str(Path(module.__file__).resolve()) for name, module in tuple(sys.modules.items()) if getattr(module, '__file__', None) and Path(module.__file__).exists()}
resource = Path(ament_index_python.packages.get_package_share_directory('demo_nodes_py')) / 'package.xml'
paths = images + list(origins.values()) + [str(Path(sys.executable).resolve()), ament_index_python.packages.get_package_prefix('demo_nodes_py'), str(resource), shutil.which('ros2')]
def selected_or_os(path):
    return str(Path(path).resolve()).startswith(str(prefix) + '/') or Path(path).resolve() == prefix or path.startswith(('/usr/lib/', '/System/Library/')) or Path(path).resolve() == Path(__file__).resolve()
report = {'python': sys.version, 'executable': sys.executable, 'prefix': sys.prefix, 'selected_prefix': str(prefix), 'sys_path': sys.path, 'rclpy_version': importlib.metadata.version('rclpy'), 'rmw': get_rmw_implementation_identifier(), 'images': images, 'modules': origins, 'demo_package_prefix': ament_index_python.packages.get_package_prefix('demo_nodes_py'), 'resource': {'path': str(resource), 'sha256': hashlib.sha256(resource.read_bytes()).hexdigest()}, 'ros2': shutil.which('ros2'), 'outside_payload': [path for path in paths if not selected_or_os(path)]}
node.destroy_node()
rclpy.shutdown()
print(json.dumps(report, indent=2))
if report['outside_payload']:
    raise SystemExit(2)
