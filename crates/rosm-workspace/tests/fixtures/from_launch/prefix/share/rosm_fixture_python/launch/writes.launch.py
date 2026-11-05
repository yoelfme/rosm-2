# A ROSM-2 fixture with the shape of corpus row C31 (#324): the launch file
# writes the launch file that it then includes.
import os
import tempfile

from launch import LaunchDescription
from launch.actions import IncludeLaunchDescription, OpaqueFunction
from launch.launch_description_sources import PythonLaunchDescriptionSource


def generate(context):
    folder = os.path.join(tempfile.gettempdir(), 'rosm-fixture-writes')
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, 'generated.launch.py')
    with open(path, 'w') as file:
        file.write('from launch import LaunchDescription\n\n\ndef generate_launch_description():\n'
                   '    return LaunchDescription([])\n')
    return [IncludeLaunchDescription(PythonLaunchDescriptionSource(path))]


def generate_launch_description():
    return LaunchDescription([OpaqueFunction(function=generate)])
