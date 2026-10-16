#!/usr/bin/env python3
"""Generate two competing native interface installations without altering the runtime."""
import argparse
import json
import subprocess
import sys
from pathlib import Path

p = argparse.ArgumentParser()
p.add_argument('--prefix', type=Path, required=True)
p.add_argument('--output', type=Path, required=True)
a = p.parse_args()
a.prefix = a.prefix.resolve(); a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=False)
env = {'PATH':str(a.prefix/'bin')+':/usr/bin:/bin:/usr/sbin:/sbin',
       'AMENT_PREFIX_PATH':str(a.prefix), 'CMAKE_PREFIX_PATH':str(a.prefix),
       'CONDA_PREFIX':str(a.prefix), 'ROS_DISTRO':'jazzy', 'ROS_VERSION':'2', 'PYTHONNOUSERSITE':'1', 'PYTHONUNBUFFERED':'1', 'PYTHONDONTWRITEBYTECODE':'1',
       'SDKROOT':subprocess.check_output(['/usr/bin/xcrun','--sdk','macosx','--show-sdk-path'],text=True).strip()}
for version, fields in [('1.0.0','string text\nint32 sequence\n'), ('2.0.0','float64 reading\nstring[] labels\n')]:
    workspace = a.output/('v'+version[0]); source = workspace/'src/rosm_context_interfaces'
    (source/'msg').mkdir(parents=True)
    (source/'msg/Sample.msg').write_text(fields)
    (source/'package.xml').write_text(f'''<?xml version="1.0"?>
<package format="3"><name>rosm_context_interfaces</name><version>{version}</version>
<description>Competing native context fixture</description><maintainer email="dev@example.invalid">ROSM</maintainer>
<license>Apache-2.0</license><buildtool_depend>ament_cmake</buildtool_depend>
<build_depend>rosidl_default_generators</build_depend><exec_depend>rosidl_default_runtime</exec_depend>
<member_of_group>rosidl_interface_packages</member_of_group><export><build_type>ament_cmake</build_type></export></package>''')
    (source/'CMakeLists.txt').write_text('''cmake_minimum_required(VERSION 3.16)
project(rosm_context_interfaces)
find_package(ament_cmake REQUIRED)
find_package(rosidl_default_generators REQUIRED)
rosidl_generate_interfaces(${PROJECT_NAME} "msg/Sample.msg")
ament_export_dependencies(rosidl_default_runtime)
ament_package()
''')
    cmd = [str(a.prefix/'bin/colcon'),'build','--base-paths','src','--event-handlers','console_direct+',
           '--cmake-args','-DPython_EXECUTABLE='+str(a.prefix/'bin/python'),
           '-DPython3_EXECUTABLE='+str(a.prefix/'bin/python'),'-DPython_FIND_VIRTUALENV=ONLY','-DPython3_FIND_VIRTUALENV=ONLY']
    (workspace/'command.json').write_text(json.dumps({'argv':cmd,'cwd':str(workspace),'environment':env},indent=2))
    with (workspace/'build.log').open('wb') as log:
        status = subprocess.run(cmd,cwd=workspace,env=env,stdout=log,stderr=subprocess.STDOUT).returncode
    (workspace/'exit.json').write_text(json.dumps({'returncode':status}))
    print(json.dumps({'version':version,'status':status,'log':str(workspace/'build.log')}),flush=True)
    if status: sys.exit(status)
