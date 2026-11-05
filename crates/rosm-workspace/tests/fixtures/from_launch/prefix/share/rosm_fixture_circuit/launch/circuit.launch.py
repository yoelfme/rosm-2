# A ROSM-2 fixture with the shape of corpus row C32: the server gets an
# absolute world path outside any package, and create spawns the same file.
from ament_index_python.packages import get_package_share_directory
from launch import LaunchDescription
from launch.actions import IncludeLaunchDescription
from launch.launch_description_sources import PythonLaunchDescriptionSource
from launch_ros.actions import Node
import os


def generate_launch_description():
    scene = '/opt/rosm_fixture/scenes/circuit.world'
    server = IncludeLaunchDescription(
        PythonLaunchDescriptionSource(
            os.path.join(get_package_share_directory('ros_gz_sim'), 'launch', 'gz_sim.launch.py')),
        launch_arguments={'gz_args': ['-s -v4 ', scene], 'on_exit_shutdown': 'true'}.items())
    scene_entity = Node(package='ros_gz_sim', executable='create',
                        arguments=['-name', 'world', '-file', scene])
    clock = Node(package='ros_gz_bridge', executable='parameter_bridge',
                 arguments=['/clock@rosgraph_msgs/msg/Clock[gz.msgs.Clock'])
    return LaunchDescription([server, scene_entity, clock])
