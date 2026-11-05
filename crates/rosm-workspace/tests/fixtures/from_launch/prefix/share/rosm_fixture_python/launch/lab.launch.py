# A ROSM-2 fixture with the shape of corpus row C40 (#324): an OpaqueFunction
# reads the spawn pose of the chosen world from a file, prepends a model folder
# to GZ_SIM_RESOURCE_PATH, logs, includes the Gazebo launch file, bridges the
# clock and includes the robot's launch file in a TimerAction.
import json
import os

from ament_index_python.packages import get_package_share_directory
from launch import LaunchDescription
from launch.actions import (DeclareLaunchArgument, IncludeLaunchDescription, LogInfo, OpaqueFunction,
                            SetEnvironmentVariable, TimerAction)
from launch.launch_description_sources import PythonLaunchDescriptionSource
from launch.substitutions import LaunchConfiguration
from launch_ros.actions import Node

SHARE = get_package_share_directory('rosm_fixture_python')


def setup(context):
    with open(os.path.join(SHARE, 'config', 'poses.json')) as file:
        poses = json.load(file)
    track = LaunchConfiguration('track').perform(context)
    pose = poses[track]
    models = os.path.join(SHARE, 'models')
    resource = ':'.join([models] + [p for p in os.environ.get('GZ_SIM_RESOURCE_PATH', '').split(':') if p])
    gz_sim = os.path.join(get_package_share_directory('ros_gz_sim'), 'launch', 'gz_sim.launch.py')
    return [
        SetEnvironmentVariable('GZ_SIM_RESOURCE_PATH', resource),
        LogInfo(msg=f'track {track}'),
        IncludeLaunchDescription(PythonLaunchDescriptionSource(gz_sim), launch_arguments={
            'gz_args': f"-r -v4 {os.path.join(SHARE, 'worlds', track + '.sdf')}"}.items()),
        Node(package='ros_gz_bridge', executable='parameter_bridge',
             arguments=['/clock@rosgraph_msgs/msg/Clock[gz.msgs.Clock']),
        TimerAction(period=float(LaunchConfiguration('delay').perform(context)), actions=[
            IncludeLaunchDescription(
                PythonLaunchDescriptionSource(os.path.join(SHARE, 'launch', 'car.launch.py')),
                launch_arguments={'x': str(pose['x']), 'y': str(pose['y']), 'Y': str(pose['yaw'])}.items()),
        ]),
    ]


def generate_launch_description():
    return LaunchDescription([
        DeclareLaunchArgument('track', default_value='oval'),
        DeclareLaunchArgument('delay', default_value='5.0'),
        OpaqueFunction(function=setup),
    ])
