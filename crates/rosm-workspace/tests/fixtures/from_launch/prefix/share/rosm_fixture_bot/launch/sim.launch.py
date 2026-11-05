# A ROSM-2 fixture with the shape of corpus row C34: an include of the
# description file, a world argument, create from robot_description, a bridge
# config given as a ROS argument, controller spawners and teleoperation nodes.
import os

from ament_index_python.packages import get_package_share_directory
from launch import LaunchDescription
from launch.actions import DeclareLaunchArgument, IncludeLaunchDescription
from launch.launch_description_sources import PythonLaunchDescriptionSource
from launch.substitutions import LaunchConfiguration
from launch_ros.actions import Node


def generate_launch_description():
    package = get_package_share_directory('rosm_fixture_bot')
    description = IncludeLaunchDescription(
        PythonLaunchDescriptionSource(os.path.join(package, 'launch', 'rsp.launch.py')),
        launch_arguments={'use_sim_time': 'true', 'use_ros2_control': 'true'}.items())
    world = LaunchConfiguration('world')
    world_argument = DeclareLaunchArgument(
        'world', default_value=os.path.join(package, 'worlds', 'empty.world'))
    gazebo = IncludeLaunchDescription(
        PythonLaunchDescriptionSource([os.path.join(
            get_package_share_directory('ros_gz_sim'), 'launch', 'gz_sim.launch.py')]),
        launch_arguments={'gz_args': ['-r -v4 ', world], 'on_exit_shutdown': 'true'}.items())
    spawn = Node(package='ros_gz_sim', executable='create',
                 arguments=['-topic', 'robot_description', '-name', 'my_bot', '-z', '0.1'],
                 output='screen')
    bridge_config = os.path.join(package, 'config', 'bridge.yaml')
    bridge = Node(package='ros_gz_bridge', executable='parameter_bridge',
                  arguments=['--ros-args', '-p', 'config_file:=' + bridge_config])
    drive = Node(package='controller_manager', executable='spawner', arguments=['diff_cont'])
    joints = Node(package='controller_manager', executable='spawner', arguments=['joint_broad'])
    joystick = Node(package='teleop_twist_joy', executable='teleop_node', name='teleop')
    mux = Node(package='twist_mux', executable='twist_mux',
               remappings=[('/cmd_vel_out', '/diff_cont/cmd_vel_unstamped')])
    return LaunchDescription([description, joystick, mux, world_argument, gazebo, spawn,
                              drive, joints, bridge])
