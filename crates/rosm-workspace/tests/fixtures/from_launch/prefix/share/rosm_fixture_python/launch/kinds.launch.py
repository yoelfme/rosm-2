# A ROSM-2 fixture with the bridge shape of corpus row C21: Int32 and String
# commands, an Int32 sample from Gazebo, a bidirectional Int32 and a NavSatFix
# sensor.
import os

from ament_index_python.packages import get_package_share_directory
from launch import LaunchDescription
from launch.actions import IncludeLaunchDescription
from launch.launch_description_sources import PythonLaunchDescriptionSource
from launch_ros.actions import Node


def generate_launch_description():
    gazebo = IncludeLaunchDescription(
        PythonLaunchDescriptionSource(os.path.join(
            get_package_share_directory('ros_gz_sim'), 'launch', 'gz_sim.launch.py')),
        launch_arguments={'gz_args': 'empty.sdf'}.items())
    bridge = Node(package='ros_gz_bridge', executable='parameter_bridge', arguments=[
        '/hmi/led@std_msgs/msg/Int32]gz.msgs.Int32',
        '/hmi/button@std_msgs/msg/Int32[gz.msgs.Int32',
        '/hmi/ring@std_msgs/msg/Int32@gz.msgs.Int32',
        '/hmi/display@std_msgs/msg/String]gz.msgs.StringMsg',
        '/navsat@sensor_msgs/msg/NavSatFix[gz.msgs.NavSat',
    ])
    return LaunchDescription([gazebo, bridge])
