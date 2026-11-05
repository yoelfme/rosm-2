# A ROSM-2 fixture with the shape of the evaluation rows (C27, C39, C40):
# the world comes from an OpaqueFunction.
from launch import LaunchDescription
from launch.actions import OpaqueFunction


def world(context):
    return []


def generate_launch_description():
    return LaunchDescription([OpaqueFunction(function=world)])
