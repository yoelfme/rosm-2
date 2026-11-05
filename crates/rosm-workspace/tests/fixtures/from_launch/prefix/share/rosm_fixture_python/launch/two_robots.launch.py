# A ROSM-2 fixture with the shape of corpus rows C26 and C27 (#325): a Python
# loop over two robots. Each robot is a GroupAction with PushRosNamespace, a
# bridge that expands the Gazebo names, a robot_state_publisher, a create node
# and two controller spawners in an OnProcessExit chain.
import os

from ament_index_python.packages import get_package_share_directory
from launch import LaunchDescription
from launch.actions import GroupAction, IncludeLaunchDescription, RegisterEventHandler
from launch.event_handlers import OnProcessExit
from launch.launch_description_sources import PythonLaunchDescriptionSource
from launch_ros.actions import Node, PushRosNamespace

SHARE = get_package_share_directory('rosm_fixture_python')


def generate_launch_description():
    gz_sim = os.path.join(get_package_share_directory('ros_gz_sim'), 'launch', 'gz_sim.launch.py')
    description = os.path.join(SHARE, 'urdf', 'bot.urdf')
    with open(description) as file:
        text = file.read()
    actions = [IncludeLaunchDescription(PythonLaunchDescriptionSource(gz_sim),
                                        launch_arguments={'gz_args': '-r empty.sdf'}.items())]
    for name, y in (('robot1', 0.5), ('robot2', -0.5)):
        spawn = Node(package='ros_gz_sim', executable='create',
                     arguments=['-name', 'bot', '-file', description, '-y', str(y)])
        broadcaster = Node(package='controller_manager', executable='spawner',
                           arguments=['joint_state_broadcaster'])
        drive = Node(package='controller_manager', executable='spawner',
                     arguments=['diff_drive_controller'])
        actions.append(GroupAction([
            PushRosNamespace(name),
            Node(package='ros_gz_bridge', executable='parameter_bridge', parameters=[{
                'config_file': os.path.join(SHARE, 'config', 'bot_bridge.yaml'),
                'expand_gz_topic_names': True}]),
            Node(package='robot_state_publisher', executable='robot_state_publisher',
                 parameters=[{'robot_description': text}]),
            spawn,
            RegisterEventHandler(OnProcessExit(target_action=spawn, on_exit=[broadcaster])),
            RegisterEventHandler(OnProcessExit(target_action=broadcaster, on_exit=[drive])),
        ]))
    return LaunchDescription(actions)
