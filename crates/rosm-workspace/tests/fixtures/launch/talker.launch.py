"""The seven supported actions; talker.launch.xml and talker.launch.yaml declare the same launch."""
from launch import LaunchDescription
from launch.actions import (DeclareLaunchArgument, ExecuteProcess, IncludeLaunchDescription, OpaqueFunction,
                            RegisterEventHandler, SetEnvironmentVariable, Shutdown)
from launch.conditions import IfCondition, UnlessCondition
from launch.event_handlers import OnProcessExit
from launch.launch_description_sources import PythonLaunchDescriptionSource
from launch.substitutions import EnvironmentVariable, LaunchConfiguration, PathJoinSubstitution, ThisLaunchFileDir
from launch_ros.actions import Node
from launch_ros.substitutions import FindPackageShare


def talker(context):
    robot = LaunchConfiguration('robot').perform(context)
    return [Node(package='demo', executable='talker', name=f'{robot}_talker', namespace='sim',
                 arguments=['--verbose'], parameters=[{'gain': 2, 'mode': {'fast': True}}, PathJoinSubstitution([ThisLaunchFileDir(), 'params.yaml'])],
                 remappings=[('chatter', [EnvironmentVariable('ROBOT'), '/chatter'])],
                 additional_env={'NODE_ONLY': '1'}, output='screen')]


def generate_launch_description():
    sleeper = ExecuteProcess(cmd=['sleep', '5'], name='sleeper', cwd=ThisLaunchFileDir(),
                             condition=IfCondition(LaunchConfiguration('use_gui')))
    return LaunchDescription([
        DeclareLaunchArgument('robot', default_value='turtle', description='Robot name'),
        DeclareLaunchArgument('use_gui', default_value='true'),
        SetEnvironmentVariable('ROBOT', LaunchConfiguration('robot')),
        OpaqueFunction(function=talker),
        sleeper,
        RegisterEventHandler(OnProcessExit(target_action=sleeper, on_exit=[Shutdown()])),
        IncludeLaunchDescription(
            PythonLaunchDescriptionSource(
                PathJoinSubstitution([FindPackageShare('demo'), 'launch', 'included.launch.py'])),
            launch_arguments={'rate': '10'}.items()),
        ExecuteProcess(cmd=['echo', 'skipped'], condition=UnlessCondition(LaunchConfiguration('use_gui'))),
    ])
