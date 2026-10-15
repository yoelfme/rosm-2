from glob import glob

from setuptools import find_packages, setup

setup(
    name='rosm_probe_py',
    version='0.0.1',
    packages=find_packages(),
    data_files=[
        ('share/ament_index/resource_index/packages', ['resource/rosm_probe_py']),
        ('share/rosm_probe_py', ['package.xml']),
        ('share/rosm_probe_py/launch', glob('launch/*.launch.py')),
    ],
    install_requires=['setuptools'],
    zip_safe=True,
    maintainer='ROSM-2 experiment',
    maintainer_email='probe@example.invalid',
    description='Disposable native Jazzy Python consumers and launch probe.',
    license='Apache-2.0',
    entry_points={'console_scripts': [
        'server = rosm_probe_py.server:main',
        'client = rosm_probe_py.client:main',
    ]},
)
