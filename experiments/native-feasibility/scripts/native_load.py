"""Observe the actual loaded native runtime, not only package metadata."""
import ctypes
import json
import os
from pathlib import Path
import platform
import subprocess
import sys

import rclpy
from rclpy.utilities import get_rmw_implementation_identifier
from std_msgs.msg import String
from sensor_msgs.msg import LaserScan
from example_interfaces.srv import AddTwoInts

rclpy.init()
node = rclpy.create_node("rosm_native_load_probe", namespace="/rosm_probe")
publisher = node.create_publisher(String, "load_check", 10)
sensor_publisher = node.create_publisher(LaserScan, "sensor_type_check", 10)
client = node.create_client(AddTwoInts, "service_type_check")
rmw = get_rmw_implementation_identifier()
dyld = ctypes.CDLL(None)
dyld._dyld_image_count.restype = ctypes.c_uint32
dyld._dyld_get_image_name.argtypes = [ctypes.c_uint32]
dyld._dyld_get_image_name.restype = ctypes.c_char_p
images = [dyld._dyld_get_image_name(i).decode() for i in range(dyld._dyld_image_count())]
selected = [p for p in images if any(s in p for s in ("_rclpy", "librmw", "libfastrtps", "libfastcdr", "rosidl_typesupport", "libpython"))]
architectures = {p: subprocess.check_output(["file", p], text=True).strip() for p in [sys.executable, *selected]}
translated = subprocess.run(["sysctl", "-in", "sysctl.proc_translated"], capture_output=True, text=True)
report = {"python": sys.version, "executable": sys.executable, "machine": platform.machine(), "macos": platform.mac_ver()[0], "rclpy": rclpy.__file__, "ros_distro": os.environ.get("ROS_DISTRO"), "rmw": rmw, "domain": os.environ.get("ROS_DOMAIN_ID"), "discovery_range": os.environ.get("ROS_AUTOMATIC_DISCOVERY_RANGE"), "translated_check": {"exit_code": translated.returncode, "stdout": translated.stdout.strip(), "stderr": translated.stderr.strip()}, "loaded_components": architectures}
assert platform.machine() == "arm64", report
assert translated.stdout.strip() != "1", report
assert report["ros_distro"] == "jazzy", report
assert rmw == "rmw_fastrtps_cpp", report
assert any("librmw_fastrtps_cpp" in p for p in selected), report
assert any("libfastrtps" in p for p in selected), report
assert all("arm64" in v for v in architectures.values()), report
node.destroy_node()
rclpy.shutdown()
print(json.dumps(report, indent=2))
