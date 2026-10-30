from glob import glob

from setuptools import setup

package_name = 'e2e_pilot'

setup(
    name=package_name,
    version='0.1.0',
    packages=[package_name],
    data_files=[
        ('share/ament_index/resource_index/packages', ['resource/' + package_name]),
        ('share/' + package_name, ['package.xml', 'README.md']),
        # Empty until the training ticket commits models/pilot.onnx.
        ('share/' + package_name + '/models', glob('models/*.onnx')),
    ],
    install_requires=['setuptools'],
    extras_require={'test': ['pytest']},
    zip_safe=True,
    license='MIT OR Apache-2.0',
    entry_points={
        'console_scripts': [
            'pilot_node = e2e_pilot.pilot_node:main',
        ],
    },
)
