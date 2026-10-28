#!/usr/bin/env python3
"""Native scene-only public-coordinator contract with static and dynamic models."""
import argparse, hashlib, json, platform, queue, subprocess, threading, time
from pathlib import Path
p=argparse.ArgumentParser()
for name in ['binary','ros-prefix','harmonic-prefix','native','output']:p.add_argument('--'+name,type=Path,required=True)
a=p.parse_args()
root=Path(__file__).resolve().parents[1]
for key,value in vars(a).items():setattr(a,key,value.resolve())
a.output.mkdir(parents=True,exist_ok=False)
world=a.output/'scene-only.sdf'
world.write_text('''<sdf version="1.9"><world name="scene_only_lab">
<physics name="physics" type="ignored"><max_step_size>0.001</max_step_size><real_time_factor>1</real_time_factor></physics>
<plugin filename="gz-sim-physics-system" name="gz::sim::systems::Physics"/>
<plugin filename="gz-sim-scene-broadcaster-system" name="gz::sim::systems::SceneBroadcaster"/>
<model name="ground"><static>true</static><link name="floor"><collision name="floor"><geometry><plane><normal>0 0 1</normal><size>10 10</size></plane></geometry></collision><visual name="floor"><geometry><plane><normal>0 0 1</normal><size>10 10</size></plane></geometry></visual></link></model>
<model name="moving_box"><pose>0 0 3 0 0 0</pose><link name="body"><inertial><mass>1</mass><inertia><ixx>0.01</ixx><iyy>0.01</iyy><izz>0.01</izz></inertia></inertial><collision name="shape"><geometry><box><size>0.2 0.2 0.2</size></box></geometry></collision><visual name="shape"><geometry><box><size>0.2 0.2 0.2</size></box></geometry></visual></link></model>
</world></sdf>''')
runtime={'runtime_prefix':str(a.ros_prefix),'runtime_lock':str(root/'runtime-inputs/ros-recorder/pixi.lock'),'overlays':[],'domain':88,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':str(root),'context_generation':1,'run':None}
(a.output/'runtime.json').write_text(json.dumps(runtime))
# Simulation configuration v2 (#189): the ROS side comes from runtime.json; the world path is relative to this file.
selection={'version':2,'world':world.name,'harmonic_prefix':str(a.harmonic_prefix),'scope_topics':['/clock'],'record_topics':[]}
(a.output/'scene-only.json').write_text(json.dumps(selection))
(a.output/'provenance.json').write_text(json.dumps({'revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip(),'working_tree':subprocess.check_output(['git','status','--short'],cwd=root,text=True),'host':platform.platform(),'binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest()},indent=2))
command=[str(a.binary),'reset-run',str(a.output/'scene-only.json'),str(a.output/'runtime.json'),str(a.native),str(a.output/'run')]
(a.output/'command.json').write_text(json.dumps(command))
err=(a.output/'stderr').open('w')
child=subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=err,text=True)
q=queue.Queue()
def read():
    with (a.output/'events.jsonl').open('w') as log:
        for line in child.stdout:
            log.write(line);log.flush();q.put(json.loads(line))
threading.Thread(target=read,daemon=True).start()
def event(kind):
    deadline=time.monotonic()+50
    while time.monotonic()<deadline:
        try:value=q.get(timeout=.1)
        except queue.Empty:
            if child.poll() is not None:raise AssertionError('coordinator exited: '+(a.output/'stderr').read_text())
            continue
        if value['event']['type']==kind:return value
    raise AssertionError('missing '+kind)
sequence=0
try:
    ready=event('ready');identity=ready['stamp']['identity']
    assert {'pause','resume'}<=set(ready['event']['hello']['operations'])
    def call(operation):
        global sequence
        sequence+=1
        child.stdin.write(json.dumps({'type':'request','request_id':str(sequence),'identity':identity,'operation':operation,'arguments':{},'timeout_ms':30000})+'\n');child.stdin.flush()
        done=event('completed')['event']
        assert done['outcome']=='success',done
        return done['detail']
    before=call('observe')
    assert before['scene_connection']['ros_selection']['domain']==88
    assert before['scene_connection']['ros_selection']['runtime_prefix']==str(a.ros_prefix)
    assert before['scene_connection']['ros_selection']['context_generation']==identity['context_generation']
    assert before['programs_stopped'] and before['recorder_stopped'] and before['bag'] is None
    assert before['world']['state']=='paused',before  # open leaves the world paused (#193)
    paused=call('pause');assert paused['world']['state']=='paused'
    resumed=call('resume');assert resumed['world']['simulation_ns']>paused['world']['simulation_ns']
    for generation in [2,3]:
        reset=call('reset');identity=reset['identity']
        assert identity['run']['generation']==generation
        assert reset['world']['simulation_ns']==0 and reset['world']['state']=='paused'
        assert {item['name'] for item in reset['world']['initial_state_checks']}=={'ground','moving_box'}
        assert all(item['confirmed'] for item in reset['world']['initial_state_checks'])
        assert reset['recording']['bag'] is None
        assert reset['scene_connection']['identity']==identity
        assert not list((a.output/'run').glob('bag-g*'))
        call('resume')
    child.stdin.write('{"type":"stop"}\n');child.stdin.flush();child.wait(timeout=20)
    assert child.returncode==0
    assert len(list((a.output/'run').glob('history-g*.json')))==3
    (a.output/'result.json').write_text(json.dumps({'result':'pass','static_and_dynamic_poses':True,'scene_only':True,'generations':3}))
finally:
    if child.poll() is None:
        child.stdin.close()
        try:child.wait(timeout=20)
        except subprocess.TimeoutExpired:child.kill();child.wait()
    err.close()
print(a.output)
