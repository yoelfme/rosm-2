# A ROSM-2 fixture with the shape of corpus row C33 (#324): the robot's own
# launch file spawns it at the pose of its launch arguments and bridges it.
import os

from ament_index_python.packages import get_package_share_directory
from launch import LaunchDescription
from launch.actions import DeclareLaunchArgument
from launch.substitutions import LaunchConfiguration
from launch_ros.actions import Node


def generate_launch_description():
    model = os.path.join(get_package_share_directory('rosm_fixture_python'), 'models', 'car', 'model.sdf')
    pose = []
    for name in ('x', 'y', 'Y'):
        pose += ['-' + name, LaunchConfiguration(name)]
    return LaunchDescription([
        *(DeclareLaunchArgument(name, default_value='0.0') for name in ('x', 'y', 'Y')),
        Node(package='ros_gz_sim', executable='create', arguments=['-name', 'car', '-file', model, *pose]),
        Node(package='ros_gz_bridge', executable='parameter_bridge',
             arguments=['/car/cmd_vel@geometry_msgs/msg/Twist]gz.msgs.Twist']),
    ])
