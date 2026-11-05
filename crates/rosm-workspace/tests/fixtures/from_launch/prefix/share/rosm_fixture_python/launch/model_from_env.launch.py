# A ROSM-2 fixture with the shape of corpus rows C16 and C17: the model
# comes from an environment variable that Python reads.
import os

from launch import LaunchDescription
from launch_ros.actions import Node


def generate_launch_description():
    model = os.environ['TURTLEBOT3_MODEL']
    return LaunchDescription([
        Node(package='ros_gz_sim', executable='create', arguments=['-name', model]),
    ])
