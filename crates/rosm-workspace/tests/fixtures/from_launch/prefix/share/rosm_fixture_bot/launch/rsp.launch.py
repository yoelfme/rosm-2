# A ROSM-2 fixture with the shape of the corpus row C34 description file:
# xacro with two launch-argument mappings, and robot_state_publisher.
import os

from ament_index_python.packages import get_package_share_directory
from launch import LaunchDescription
from launch.actions import DeclareLaunchArgument
from launch.substitutions import Command, LaunchConfiguration
from launch_ros.actions import Node


def generate_launch_description():
    sim_time = LaunchConfiguration('use_sim_time')
    control = LaunchConfiguration('use_ros2_control')
    xacro_file = os.path.join(get_package_share_directory('rosm_fixture_bot'),
                              'description', 'robot.urdf.xacro')
    description = Command(['xacro ', xacro_file, ' use_ros2_control:=', control,
                           ' sim_mode:=', sim_time])
    publisher = Node(
        package='robot_state_publisher',
        executable='robot_state_publisher',
        output='screen',
        parameters=[{'robot_description': description, 'use_sim_time': sim_time}])
    return LaunchDescription([
        DeclareLaunchArgument('use_sim_time', default_value='false'),
        DeclareLaunchArgument('use_ros2_control', default_value='true'),
        publisher,
    ])
