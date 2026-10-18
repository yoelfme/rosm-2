#!/usr/bin/env python3
"""Public CLI/native workspace acceptance. Retains failures and successes in a new directory."""
import argparse
import hashlib
import platform
import json
import os
import signal
import subprocess
import time
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument('--prefix', type=Path, required=True)
parser.add_argument('--binary', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
args = parser.parse_args()
repo = Path(__file__).resolve().parents[1]
prefix, binary, output = args.prefix.resolve(), args.binary.resolve(), args.output.resolve()
output.mkdir(parents=True, exist_ok=False)
(output / 'provenance.json').write_text(json.dumps({
    'revision': subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip(),
    'working_tree': subprocess.check_output(['git','status','--short'],cwd=repo,text=True),
    'host': platform.platform(), 'architecture': platform.machine(),
    'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
    'check_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
    'native_prefix': str(prefix),
},indent=2))
workspace = output / 'ordinary workspace'
interfaces = workspace / 'src/ordinary_interfaces'
program = workspace / 'src/ordinary_program'
(interfaces / 'msg').mkdir(parents=True)
program.mkdir(parents=True)
(interfaces / 'msg/Reading.msg').write_text('string text\nint32 sequence\n')
(interfaces / 'package.xml').write_text('''<package format="3"><name>ordinary_interfaces</name><version>0.1.0</version><description>Custom interface fixture</description><maintainer email="dev@example.invalid">Developer</maintainer><license>Apache-2.0</license><buildtool_depend>ament_cmake</buildtool_depend><build_depend>rosidl_default_generators</build_depend><exec_depend>rosidl_default_runtime</exec_depend><member_of_group>rosidl_interface_packages</member_of_group><export><build_type>ament_cmake</build_type></export></package>''')
(interfaces / 'CMakeLists.txt').write_text('''cmake_minimum_required(VERSION 3.16)
project(ordinary_interfaces)
find_package(ament_cmake REQUIRED)
find_package(rosidl_default_generators REQUIRED)
rosidl_generate_interfaces(${PROJECT_NAME} "msg/Reading.msg")
ament_export_dependencies(rosidl_default_runtime)
ament_package()
''')
(program / 'package.xml').write_text('''<package format="3"><name>ordinary_program</name><version>0.1.0</version><description>Ordinary native program</description><maintainer email="dev@example.invalid">Developer</maintainer><license>Apache-2.0</license><buildtool_depend>ament_cmake</buildtool_depend><depend>ordinary_interfaces</depend><exec_depend>rclpy</exec_depend><export><build_type>ament_cmake</build_type></export></package>''')
cmake = program / 'CMakeLists.txt'
cmake.write_text('cmake_minimum_required(VERSION 3.16)\nproject(ordinary_program)\nmessage(FATAL_ERROR "intentional build failure")\n')
source = program / 'publisher.py'
source.write_text('''import json, os, sys, time
import rclpy
from ordinary_interfaces.msg import Reading
rclpy.init()
node = rclpy.create_node('ordinary_owned_program')
publisher = node.create_publisher(Reading, '/ordinary_reading', 10)
print(json.dumps({'pid':os.getpid(),'arguments':sys.argv[1:],'type':str(Reading)}),flush=True)
i = 0
while True:
    message = Reading(text='native custom interface', sequence=i)
    publisher.publish(message)
    rclpy.spin_once(node,timeout_sec=0.02)
    if i % 20 == 0: print('published custom reading '+str(i),flush=True)
    i += 1
    time.sleep(0.03)
''')
selection = output / 'selection.json'
selection.write_text(json.dumps({'runtime_prefix':str(prefix),'runtime_lock':str(repo/'runtime-inputs/ros/pixi.lock'),'overlays':[],'domain':89,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':str(workspace),'context_generation':1,'run':None}))
def command(name, argv, expected=0):
    (output/(name+'.command.json')).write_text(json.dumps({'argv':list(map(str,argv)),'cwd':str(repo)}))
    with (output/(name+'.stdout')).open('wb') as out, (output/(name+'.stderr')).open('wb') as err:
        result = subprocess.run(argv,cwd=repo,stdout=out,stderr=err,timeout=180)
    (output/(name+'.exit.json')).write_text(json.dumps({'returncode':result.returncode}))
    assert (result.returncode == 0) == (expected == 0), name
command('inspect',[binary,'inspect',workspace])
command('failed-build',[binary,'build',workspace,selection,output/'failed-build'],expected=1)
assert not (output/'failed-build/built-context.json').exists()
command('reject-failed-run',[binary,'run',workspace,selection,output/'failed-build',output/'rejected-run',source],expected=1)
cmake.write_text('''cmake_minimum_required(VERSION 3.16)
project(ordinary_program)
find_package(ament_cmake REQUIRED)
find_package(ordinary_interfaces REQUIRED)
install(PROGRAMS publisher.py DESTINATION lib/${PROJECT_NAME})
ament_package()
''')
command('preview',[binary,'preview',workspace,selection,output/'build'])
command('build',[binary,'build',workspace,selection,output/'build'])
context = json.loads((output/'build/built-context.json').read_text())
peer_source = program/'external_peer.py'
peer_source.write_text('''import json,os,rclpy
from ordinary_interfaces.msg import Reading
rclpy.init()
node=rclpy.create_node('independently_started_peer')
sub=node.create_subscription(Reading,'/ordinary_reading',lambda m: print(json.dumps({'text':m.text,'sequence':m.sequence}),flush=True),10)
print(json.dumps({'pid':os.getpid(),'ready':True}),flush=True)
rclpy.spin(node)
''')
peer_out = (output/'external.stdout').open('wb')
peer_err = (output/'external.stderr').open('wb')
context['environment']['ROS_LOG_DIR'] = str(output/'external-ros-logs')
peer_command = [str(prefix/'bin/python'),'-I','-B','-u',str(repo/'workers/workspace_program.py'),str(output/'build/built-context.json'),str(peer_source)]
(output/'external.command.json').write_text(json.dumps({'argv':peer_command,'environment':context['environment']}))
peer = subprocess.Popen(peer_command,env=context['environment'],cwd=workspace,stdout=peer_out,stderr=peer_err)
def await_condition(predicate, label):
    deadline=time.monotonic()+20
    while time.monotonic()<deadline:
        if predicate(): return
        time.sleep(.1)
    raise AssertionError('timed out: '+label)
def alive(pid):
    try: os.kill(pid,0); return True
    except ProcessLookupError: return False
runs=[]
try:
    await_condition(lambda:b'"ready": true' in (output/'external.stdout').read_bytes(),'external native subscriber')
    for scenario in ['stop','owner-loss']:
        evidence=output/scenario
        stdout=(output/(scenario+'.cli.stdout')).open('wb')
        stderr=(output/(scenario+'.cli.stderr')).open('wb')
        argv=[str(binary),'run',str(workspace),str(selection),str(output/'build'),str(evidence),str(source),'literal argument; $HOME']
        (output/(scenario+'.command.json')).write_text(json.dumps(argv))
        owner=subprocess.Popen(argv,stdin=subprocess.PIPE,stdout=stdout,stderr=stderr)
        runs.append(owner)
        await_condition(lambda:evidence.joinpath('stdout.log').exists() and b'published custom reading' in evidence.joinpath('stdout.log').read_bytes(),'native owned publisher')
        await_condition(lambda:b'native custom interface' in (output/'external.stdout').read_bytes(),'independent peer received generated message')
        first=json.loads(evidence.joinpath('stdout.log').read_text().splitlines()[0])
        assert first['arguments']==['literal argument; $HOME']
        assert evidence.stat().st_mode & 0o077 == 0, 'original output must remain private'
        for metadata in ['command.json','launch.json','operation.json','supervisor/launch.json']:
            assert 'literal argument; $HOME' not in (evidence/metadata).read_text(), metadata
        assert json.loads((evidence/'command.json').read_text())['args'][-1] == '<redacted>'
        pid=first['pid']
        if scenario=='stop':
            owner.stdin.write(b'stop\n');owner.stdin.flush()
        else: owner.kill()
        owner.wait(timeout=15)
        if scenario == 'stop':
            assert owner.returncode == 0, 'explicit stop must report successful cleanup'
            events = [json.loads(line)['event'] for line in (evidence/'events.jsonl').read_text().splitlines()]
            assert any(event.get('type') == 'stopped' and event.get('successful') for event in events)
        await_condition(lambda:not alive(pid),'owned program cleanup')
        assert peer.poll() is None, 'external peer must survive'
        stdout.close();stderr.close()
    (output/'result.json').write_text(json.dumps({'passed':['static metadata','failed build not ready','custom multi-package native build','literal arguments','native custom message exchange','explicit stop','owner loss','external peer survives'],'qualification':'one native development host; no LAN/signing/release claim'},indent=2))
finally:
    for owner in runs:
        if owner.poll() is None: owner.kill();owner.wait()
    peer.terminate()
    try: peer.wait(timeout=5)
    except subprocess.TimeoutExpired: peer.kill();peer.wait()
    peer_out.close();peer_err.close()
print(output)
