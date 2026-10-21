"""A required argument, a process with on_exit and a node without a name; bridge.launch.xml and bridge.launch.yaml declare the same launch."""
from launch import LaunchDescription
from launch.actions import DeclareLaunchArgument, ExecuteProcess, Shutdown
from launch.conditions import IfCondition
from launch.substitutions import LaunchConfiguration
from launch_ros.actions import Node


def generate_launch_description():
    return LaunchDescription([
        DeclareLaunchArgument('world'),
        DeclareLaunchArgument('gui', default_value='false'),
        ExecuteProcess(cmd=['gz', 'sim', '-s', [LaunchConfiguration('world'), '.sdf']], name='gazebo',
                       on_exit=[Shutdown()]),
        ExecuteProcess(cmd=['gz', 'sim', '-g'], condition=IfCondition(LaunchConfiguration('gui'))),
        Node(package='demo', executable='talker'),
    ])
