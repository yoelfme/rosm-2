#!/usr/bin/env python3
"""Project-owned relocation assets, explicitly not P1/P2 fidelity fixtures."""
from pathlib import Path
import hashlib
import json
import struct
import zlib

ROOT = Path(__file__).resolve().parents[3] / 'fixtures/packaging/harmonic'
model = ROOT / 'models/relocation_target'
(model / 'meshes').mkdir(parents=True, exist_ok=True)
(model / 'materials').mkdir(exist_ok=True)
(model / 'model.config').write_text('<model><name>relocation_target</name><version>1</version><sdf version="1.9">model.sdf</sdf><author><name>ROSM-2</name></author><description>Project-owned relocation asset</description></model>\n')
(model / 'model.sdf').write_text('''<sdf version="1.9"><model name="relocation_target"><static>true</static><link name="body">
<collision name="collision"><geometry><box><size>0.5 2 2</size></box></geometry></collision>
<visual name="visual"><geometry><mesh><uri>model://relocation_target/meshes/target.obj</uri></mesh></geometry></visual>
</link></model></sdf>\n''')
# Closed box, with explicitly declared UVs/material. No network assets.
(model/'meshes/target.obj').write_text('''mtllib target.mtl
v -0.25 -1 -1
v -0.25 1 -1
v -0.25 1 1
v -0.25 -1 1
v 0.25 -1 -1
v 0.25 1 -1
v 0.25 1 1
v 0.25 -1 1
vt 0 0
vt 1 0
vt 1 1
vt 0 1
vn -1 0 0
vn 1 0 0
vn 0 -1 0
vn 0 1 0
vn 0 0 -1
vn 0 0 1
usemtl relocation_checker
f 1/1/1 4/4/1 3/3/1 2/2/1
f 5/1/2 6/2/2 7/3/2 8/4/2
f 1/1/3 5/2/3 8/3/3 4/4/3
f 2/1/4 3/4/4 7/3/4 6/2/4
f 1/1/5 2/2/5 6/3/5 5/4/5
f 4/1/6 8/2/6 7/3/6 3/4/6
''')
(model/'meshes/target.mtl').write_text('newmtl relocation_checker\nKa 1 1 1\nKd 1 1 1\nKs 0 0 0\nmap_Kd ../materials/checker.png\n')
def chunk(kind, data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data)&0xffffffff)
rows=b''.join(b'\0'+b''.join(bytes((240 if (x//8+y//8)%2 else 120, 8, 8)) for x in range(64)) for y in range(64))
(model/'materials/checker.png').write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',64,64,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(rows))+chunk(b'IEND',b''))
world='''<?xml version="1.0"?><sdf version="1.9"><world name="relocation_probe">
<gravity>0 0 -9.8</gravity><physics name="dart_probe" type="ignored"><max_step_size>0.001</max_step_size><real_time_factor>1</real_time_factor></physics>
<plugin filename="gz-sim-physics-system" name="gz::sim::systems::Physics"><engine><filename>gz-physics-dartsim-plugin</filename></engine></plugin>
<plugin filename="gz-sim-scene-broadcaster-system" name="gz::sim::systems::SceneBroadcaster"/>
<plugin filename="gz-sim-sensors-system" name="gz::sim::systems::Sensors"><render_engine>ogre2</render_engine><render_engine_api_backend>metal</render_engine_api_backend></plugin>
<scene><ambient>0.8 0.8 0.8 1</ambient><background>0.05 0.05 0.05 1</background><shadows>true</shadows></scene>
<light name="sun" type="directional"><pose>0 0 10 0 0 0</pose><diffuse>0.8 0.8 0.8 1</diffuse><direction>1 0 -1</direction><cast_shadows>true</cast_shadows></light>
<model name="ground"><static>true</static><link name="body"><collision name="ground"><geometry><plane><normal>0 0 1</normal><size>20 20</size></plane></geometry></collision><visual name="ground"><geometry><plane><normal>0 0 1</normal><size>20 20</size></plane></geometry></visual></link></model>
<model name="falling"><pose>-2 2 2 0 0 0</pose><link name="body"><inertial><mass>1</mass><inertia><ixx>0.0266666666667</ixx><iyy>0.0266666666667</iyy><izz>0.0266666666667</izz></inertia></inertial><collision name="box"><geometry><box><size>0.4 0.4 0.4</size></box></geometry></collision><visual name="box"><geometry><box><size>0.4 0.4 0.4</size></box></geometry></visual></link></model>
<include><uri>model://relocation_target</uri><pose>3 0 1 0 0 0</pose></include>
<model name="rig"><static>true</static><pose>0 0 1 0 0 0</pose><link name="sensor_link">
<sensor name="rgb" type="camera"><always_on>true</always_on><update_rate>15</update_rate><topic>/relocation/rgb</topic><camera><horizontal_fov>1.047197551196598</horizontal_fov><image><width>640</width><height>480</height><format>R8G8B8</format></image><clip><near>0.1</near><far>10</far></clip></camera></sensor>
<sensor name="depth" type="depth_camera"><always_on>true</always_on><update_rate>15</update_rate><topic>/relocation/depth</topic><camera><horizontal_fov>1.047197551196598</horizontal_fov><image><width>640</width><height>480</height><format>R_FLOAT32</format></image><clip><near>0.1</near><far>10</far></clip></camera></sensor>
</link></model></world></sdf>\n'''
(ROOT/'world.sdf').write_text(world)
(ROOT/'assets.json').write_text(json.dumps({'scope':'bounded relocation probe, not a reference fidelity/profile pass','origin':'project-authored generator scripts/packaging/harmonic/generate.py','files':{str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(ROOT.rglob('*')) if p.is_file() and p.name!='assets.json'}},indent=2)+'\n')
