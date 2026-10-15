from launch import LaunchDescription
from launch.actions import DeclareLaunchArgument
from launch.substitutions import LaunchConfiguration
from launch_ros.actions import Node


def generate_launch_description():
    return LaunchDescription([
        DeclareLaunchArgument('namespace', default_value='custom_probe'),
        Node(package='rosm_probe_py', executable='server',
             namespace=LaunchConfiguration('namespace'), output='screen'),
    ])
