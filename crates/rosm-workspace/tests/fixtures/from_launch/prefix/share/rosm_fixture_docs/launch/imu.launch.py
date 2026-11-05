# A ROSM-2 fixture with the shape of corpus row C37: two set environment
# variables, a package world, and a bidirectional IMU entry with a remapping.
from launch import LaunchDescription
from launch.actions import IncludeLaunchDescription, SetEnvironmentVariable
from launch.launch_description_sources import PythonLaunchDescriptionSource
from launch.substitutions import PathJoinSubstitution
from launch_ros.actions import Node
from launch_ros.substitutions import FindPackageShare


def generate_launch_description():
    share = FindPackageShare('rosm_fixture_docs')
    return LaunchDescription([
        SetEnvironmentVariable('GZ_SIM_RESOURCE_PATH', PathJoinSubstitution([share, 'models'])),
        SetEnvironmentVariable('GZ_SIM_PLUGIN_PATH', PathJoinSubstitution([share, 'plugins'])),
        IncludeLaunchDescription(
            PythonLaunchDescriptionSource(PathJoinSubstitution(
                [FindPackageShare('ros_gz_sim'), 'launch', 'gz_sim.launch.py'])),
            launch_arguments={'gz_args': PathJoinSubstitution([share, 'worlds', 'imu.sdf'])}.items()),
        Node(package='ros_gz_bridge', executable='parameter_bridge',
             arguments=['/imu@sensor_msgs/msg/Imu@gz.msgs.IMU'],
             remappings=[('/imu', '/sensors/imu')]),
    ])
