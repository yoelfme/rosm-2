from launch import LaunchDescription
from launch.actions import DeclareLaunchArgument, ExecuteProcess
from launch.substitutions import LaunchConfiguration


def generate_launch_description():
    return LaunchDescription([
        DeclareLaunchArgument('rate'),
        ExecuteProcess(cmd=['echo', 'rate', LaunchConfiguration('rate')]),
    ])
