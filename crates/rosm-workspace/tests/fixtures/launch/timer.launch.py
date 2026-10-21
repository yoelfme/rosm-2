from launch import LaunchDescription
from launch.actions import ExecuteProcess, TimerAction


def generate_launch_description():
    return LaunchDescription([TimerAction(period=1.0, actions=[ExecuteProcess(cmd=['true'])])])
