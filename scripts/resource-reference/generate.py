#!/usr/bin/env python3
"""Generate project-owned exact workload geometry and SDF1.9/URDF/Xacro sources."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import struct
import zlib

def chunk(kind,data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data)&0xffffffff)
def write(root,name,text):
 p=root/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
def world(uri):
 boxes=''.join(f'<model name="box_{i}_{j}"><static>true</static><pose>{-4+i} {-2+j} .25 0 0 0</pose><link name="body"><collision name="collision"><geometry><box><size>.5 .5 .5</size></box></geometry></collision><visual name="visual"><geometry><box><size>.5 .5 .5</size></box></geometry><material><diffuse>{.1+i*.15} {.15+j*.2} .4 1</diffuse></material></visual></link></model>' for i in range(5) for j in range(4))
 panels=''
 for name,y in [('obj',5),('stl',8)]:
  mesh=f'<geometry><mesh><uri>{uri}meshes/panel.{name}</uri><scale>1 1 1</scale></mesh></geometry>'
  panels+=f'<model name="panel_{name}"><static>true</static><pose>2 {y} 1 0 0 0</pose><link name="surface"><collision name="mesh_collision">{mesh}</collision><visual name="mesh_visual">{mesh}</visual></link></model>'
  panels+=f'<model name="camera_{name}"><static>true</static><pose>0 {y} 1 0 0 0</pose><link name="body"><sensor name="camera" type="camera"><topic>/resource/{name}</topic><always_on>true</always_on><update_rate>15</update_rate><camera><horizontal_fov>1.0471975511965976</horizontal_fov><image><width>640</width><height>480</height><format>R8G8B8</format></image><clip><near>.1</near><far>10</far></clip><noise><type>none</type></noise></camera></sensor></link></model>'
 return f'''<?xml version="1.0"?>
<sdf version="1.9"><world name="resource_world"><gravity>0 0 -9.8</gravity><physics name="declared_dart" type="dart"><max_step_size>.001</max_step_size><real_time_factor>1</real_time_factor><real_time_update_rate>1000</real_time_update_rate><max_contacts>20</max_contacts><dart><collision_detector>bullet</collision_detector><solver><solver_type>dantzig</solver_type></solver></dart></physics>
<scene><ambient>.6 .6 .6 1</ambient><background>.15 .15 .15 1</background><shadows>true</shadows></scene><light name="sun" type="directional"><cast_shadows>true</cast_shadows><diffuse>.8 .8 .8 1</diffuse><specular>.1 .1 .1 1</specular><direction>1 .1 -1</direction></light>
<plugin filename="gz-sim-physics-system" name="gz::sim::systems::Physics"><engine>gz-physics-dartsim-plugin</engine></plugin><plugin filename="gz-sim-user-commands-system" name="gz::sim::systems::UserCommands"/><plugin filename="gz-sim-scene-broadcaster-system" name="gz::sim::systems::SceneBroadcaster"/><plugin filename="gz-sim-sensors-system" name="gz::sim::systems::Sensors"><render_engine>ogre2</render_engine></plugin><plugin filename="/evidence/observer.so" name="rosm::ResourceObserver"/>
<model name="ground"><static>true</static><link name="body"><collision name="collision"><geometry><plane><normal>0 0 1</normal><size>20 20</size></plane></geometry></collision><visual name="visual"><geometry><plane><normal>0 0 1</normal><size>20 20</size></plane></geometry><material><diffuse>.3 .3 .3 1</diffuse></material></visual></link></model>
{boxes}{panels}
<model name="outer"><static>true</static><pose>4 8 1 0 0 1.5707963267948966</pose><link name="anchor_link"><inertial><mass>1</mass><inertia><ixx>.01</ixx><iyy>.01</iyy><izz>.01</izz></inertia></inertial></link><frame name="turn" attached_to="anchor_link"><pose>1 0 0 0 0 1.5707963267948966</pose></frame><model name="nested"><static>true</static><pose relative_to="turn">1 0 0 0 0 0</pose><link name="body"><pose>0 0 .2 0 0 0</pose><visual name="marker"><pose>.25 0 .25 0 0 0</pose><geometry><box><size>.1 .2 .3</size></box></geometry></visual></link></model></model>
</world></sdf>'''

def generate(root):
 root.mkdir(parents=True,exist_ok=False);(root/'meshes').mkdir();(root/'textures').mkdir()
 ny,nz=250,200
 vertices=[(0.,-1+2*y/ny,-1+2*z/nz) for z in range(nz+1) for y in range(ny+1)]
 triangles=[]
 for z in range(nz):
  for y in range(ny):
   a=z*(ny+1)+y;b=a+1;c=a+ny+1;d=c+1;triangles.extend([(a,c,b),(b,c,d)])
 with (root/'meshes/panel.stl').open('wb') as f:
  f.write(b'ROSM-2 project-owned planar grid, meters, no STL materials'.ljust(80,b' '));f.write(struct.pack('<I',len(triangles)))
  for tri in triangles:f.write(struct.pack('<12fH',-1,0,0,*[v for i in tri for v in vertices[i]],0))
 with (root/'meshes/panel.obj').open('w') as f:
  f.write('# ROSM-2 project-owned 250 by 200 cell planar grid, meters\nmtllib panel.mtl\no panel\n')
  for x,y,z in vertices:f.write(f'v {x:.17g} {y:.17g} {z:.17g}\n')
  for _,y,z in vertices:f.write(f'vt {(y+1)/2:.17g} {(z+1)/2:.17g}\n')
  f.write('vn -1 0 0\nusemtl checker\n')
  for tri in triangles:f.write('f '+' '.join(f'{i+1}/{i+1}/1' for i in tri)+'\n')
 write(root,'meshes/panel.mtl','newmtl checker\nKa 1 1 1\nKd 1 1 1\nKs 0 0 0\nd 1\nillum 1\nmap_Kd ../textures/checker.png\n')
 pixels=b''.join(b'\0'+b''.join(bytes((230,230,230) if ((x//256+y//256)%2)==0 else (25,80,200)) for x in range(2048)) for y in range(2048))
 (root/'textures/checker.png').write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',2048,2048,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(pixels,9))+chunk(b'IEND',b''))
 write(root,'macros.xacro','''<robot xmlns:xacro="http://www.ros.org/wiki/xacro"><xacro:macro name="primitive" params="name shape"><link name="${name}"><inertial><mass value="1"/><inertia ixx=".01" ixy="0" ixz="0" iyy=".01" iyz="0" izz=".01"/></inertial><visual><geometry><xacro:if value="${shape == 'box'}"><box size=".2 .2 .2"/></xacro:if><xacro:if value="${shape == 'cylinder'}"><cylinder radius=".1" length=".2"/></xacro:if><xacro:if value="${shape == 'sphere'}"><sphere radius=".1"/></xacro:if></geometry></visual><collision><geometry><box size=".2 .2 .2"/></geometry></collision></link></xacro:macro><xacro:macro name="mesh_link" params="name file prefix"><link name="${name}"><inertial><mass value="1"/><inertia ixx=".01" ixy="0" ixz="0" iyy=".01" iyz="0" izz=".01"/></inertial><visual><geometry><mesh filename="${prefix}meshes/${file}" scale=".1 .1 .1"/></geometry></visual><collision><geometry><mesh filename="${prefix}meshes/${file}" scale=".1 .1 .1"/></geometry></collision></link></xacro:macro></robot>''')
 write(root,'robot.urdf.xacro','''<robot name="joint_subset" xmlns:xacro="http://www.ros.org/wiki/xacro"><xacro:arg name="prefix" default=""/><xacro:arg name="spacing" default="0.4"/><xacro:include filename="macros.xacro"/><xacro:property name="pitch" value="$(arg spacing)"/><xacro:primitive name="base" shape="box"/><xacro:primitive name="fixed_link" shape="cylinder"/><xacro:primitive name="revolute_link" shape="sphere"/><xacro:mesh_link name="continuous_link" file="panel.stl" prefix="$(arg prefix)"/><xacro:mesh_link name="prismatic_link" file="panel.obj" prefix="$(arg prefix)"/>
<joint name="fixed" type="fixed"><parent link="base"/><child link="fixed_link"/><origin xyz="${pitch} 0 0" rpy="0 0 .2"/></joint><gazebo reference="fixed"><preserveFixedJoint>true</preserveFixedJoint></gazebo>
<joint name="revolute" type="revolute"><parent link="fixed_link"/><child link="revolute_link"/><origin xyz="${pitch} 0 0" rpy="0 .1 0"/><axis xyz="0 1 0"/><limit lower="-1.57" upper="1.57" effort="5" velocity=".5"/><dynamics damping=".1" friction=".05"/></joint>
<joint name="continuous" type="continuous"><parent link="revolute_link"/><child link="continuous_link"/><origin xyz="${pitch} 0 0"/><axis xyz="0 0 1"/><limit effort="5" velocity=".5"/><dynamics damping=".1" friction=".05"/></joint>
<joint name="prismatic" type="prismatic"><parent link="continuous_link"/><child link="prismatic_link"/><origin xyz="${pitch} 0 0"/><axis xyz="1 0 0"/><limit lower="0" upper=".2" effort="10" velocity=".05"/><dynamics damping="1" friction=".1"/></joint><gazebo><static>true</static></gazebo></robot>''')
 write(root,'relative.sdf',world(''));write(root,'package.sdf',world('package://resource_fixture/'))
 write(root,'spawn.sdf','<sdf version="1.9"><model name="runtime_box"><static>true</static><pose>5 -5 1 0 0 0</pose><link name="body"><visual name="visual"><geometry><box><size>.25 .5 .75</size></box></geometry></visual><collision name="collision"><geometry><box><size>.25 .5 .75</size></box></geometry></collision></link></model></sdf>')
 profile={'schema_version':1,'id':'resource-subset-v1','source_sdf_version':'1.9','mesh':{'triangles_each':100000,'grid_cells':[250,200],'bounds_m':[[0,-1,-1],[0,1,1]],'area_m2':4,'normal':[-1,0,0],'obj_normals':True,'stl_materials':False},'texture':{'width':2048,'height':2048,'channels':3,'bits':8,'checker_cells':[8,8],'colors_rgb8':[[230,230,230],[25,80,200]],'diffuse_only':True},'nested_oracle':{'outer::nested::body':[3,9,1.2],'outer::nested::body::marker':[2.75,9,1.45],'quaternion_wxyz':[0,0,0,1],'derivation':'Two +pi/2 yaw rotations: (4,8,1)+Rz(pi/2)(1,0,0)+Rz(pi)(1,0,0), then local link/visual offsets.'},'camera':{'width':640,'height':480,'hfov_rad':math.pi/3,'rate_hz':15,'noise':'none; construction texture probe only'},'physics':{'engine':'gz-physics-dartsim-plugin','step_s':.001,'requested_rtf':1,'solver':'dantzig','collision_detector':'bullet','max_contacts':20},'scope':'Reference source/loader/resource construction, not native Mac import, performance, GPUI or calibrated fidelity'}
 profile['effective_defaults_contract']={'dart_contact':{'error_allowance_m':0,'error_reduction_parameter':.01,'max_error_reduction_velocity_m_s':.001,'constraint_force_mixing':1e-5},'static_inertials':'Omitted static-body fields are retained through native effective.sdf; parser placeholders are not dynamic mass claims. Outer anchor and URDF moving-link inputs are explicit.','solver_fallback':'Pinned DART secondary PGS defaults: maxIteration30, deltaX1e-6, relativeDeltaX1e-3, epsilonForDivision1e-9, randomizeConstraintOrderfalse. No new SDF tunable is claimed.','material':'OBJ uses native Common5.9 OBJLoader, diffuse PNG with explicit normals and UV (u,1-v) conversion; typed material readback retained. STL has no source or loader material; native default material path remains visible in renderer/effective evidence.','render':'Ogre2/OpenGL/llvmpipe reference only; common directional light, shadows and ambient fixed. Runtime SDF expands implicit light intensity1 and RGB anti_aliasing4. Actual sensor-target FSAA capability is not established by the render-window log.','ground':'20m source plane; DART realizes the central plane surface with a large box. Finite plane boundaries and dynamic mesh-contact fidelity are unqualified.','joint_limits':'Fixed and continuous unbounded limits are explicitly classified in native JSON, never nonfinite JSON numbers. Static URDF tests construction and frames only; no actuation or controller claim.'}
 write(root,'profile.json',json.dumps(profile,indent=2)+'\n')
 write(root,'LICENSE','CC0 1.0 Universal dedication: The ROSM-2 project dedicates the generated geometry, texture pattern and fixture descriptions in this directory to the public domain, to the extent permitted by law. These project-authored assets contain no third-party source artwork or robot meshes. Full terms: https://creativecommons.org/publicdomain/zero/1.0/legalcode\n')
 write(root,'PROVENANCE.md','# Project-owned resource fixtures\n\nGenerated by scripts/resource-reference/generate.py from explicit grid dimensions, analytic vertices, UV coordinates, normals and RGB checker values. No downloaded geometry, photographs, robot model or external texture. Regeneration is deterministic. Exact source and executed expansion identities are retained per capture.\n')
 write(root,'assets.json',json.dumps({'schema_version':1,'assets':{p.relative_to(root).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(root.rglob('*')) if p.is_file()}},indent=2)+'\n')
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);generate(p.parse_args().output)
