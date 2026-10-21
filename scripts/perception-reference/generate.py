#!/usr/bin/env python3
"""Generate project-owned SDF 1.9 P1/P2 reference inputs from accepted dimensions."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import xml.etree.ElementTree as E

def tag(parent,tag_name,text=None,**attrs):
 e=E.SubElement(parent,tag_name,attrs)
 if text is not None:e.text=str(text)
 return e

def box(world,name,center,size,color,static=True):
 model=tag(world,'model',name=name);tag(model,'static',str(static).lower());tag(model,'pose',' '.join(map(str,center))+' 0 0 0')
 link=tag(model,'link',name='body');tag(link,'gravity','false')
 inertia=tag(link,'inertial');tag(inertia,'mass',1);tensor=tag(inertia,'inertia')
 for key,value in zip(['ixx','iyy','izz'],[(size[1]**2+size[2]**2)/12,(size[0]**2+size[2]**2)/12,(size[0]**2+size[1]**2)/12]):tag(tensor,key,value)
 for key in ['ixy','ixz','iyz']:tag(tensor,key,0)
 for kind in ['visual','collision']:
  shape=tag(link,kind,name=name);tag(tag(tag(shape,'geometry'),'box'),'size',' '.join(map(str,size)))
  if kind=='visual':
   material=tag(shape,'material')
   for field in ['ambient','diffuse','emissive']:tag(material,field,' '.join(map(str,color))+' 1')
   tag(material,'specular','0 0 0 1')
  else:
   surface=tag(shape,'surface');ode=tag(tag(surface,'friction'),'ode');tag(ode,'mu',.8);tag(ode,'mu2',.8);tag(ode,'slip1',0);tag(ode,'slip2',0);tag(ode,'fdir1','1 0 0');tag(tag(surface,'bounce'),'restitution_coefficient',0);tag(shape,'max_contacts',20)
 return model

def static_inertia(link):
 # Finite, explicit placeholders on static links; not dynamic mass claims.
 inertial=tag(link,'inertial');tag(inertial,'mass',1);tensor=tag(inertial,'inertia')
 for name in ['ixx','iyy','izz']:tag(tensor,name,1)
 for name in ['ixy','ixz','iyz']:tag(tensor,name,0)

def geometry():
 # Front faces, not box centers, are the declared 0.5/2/5 m target distances.
 objects=[dict(name='target_near',center=[.51,.20,1.15],size=[.02,.12,.12],color=[1,1,1]),dict(name='target_mid',center=[2.01,.2,.7],size=[.02,.5,.5],color=[1,1,1])]
 for name,y,color in [('white',-.8,[1,1,1]),('red',-.1,[1,0,0]),('green',.6,[0,1,0]),('blue',1.3,[0,0,1])]:objects.append(dict(name=name,center=[5.01,y,1.6],size=[.02,.45,.45],color=color))
 for row in range(6):
  for col in range(6):objects.append(dict(name=f'checker_{row}_{col}',center=[5.01,2.1+(col-2.5)*.12,1.7+(row-2.5)*.12],size=[.02,.12,.12],color=[(row+col)%2]*3))
 for name,origin,yaw in [('near_clip_P1',[0,0,1],0),('near_clip_P2',[.2,.1,1.2],math.pi/12)]:
  # Axis-aligned thin controls are separate from accepted targets. Below near clip.
  x=origin[0]+.095*math.cos(yaw)-.023*math.sin(yaw);y=origin[1]+.095*math.sin(yaw)+.023*math.cos(yaw)
  objects.append(dict(name=name,center=[x,y,origin[2]-.017],size=[.002,.012,.012],color=[1,0,1]))
 objects.append(dict(name='beyond_far',center=[12.01,3,4.5],size=[.02,1,1],color=[1,0,1]))
 objects.append(dict(name='occluder',center=[1.51,-.85,1.3],size=[.02,.5,.5],color=[.25,.25,.25],velocity=[0,.25,0]))
 return objects

def generate(out):
 out.mkdir(parents=True,exist_ok=True)
 for variant,width,height,pose in [('P1',640,480,'0 0 1 0 0 0'),('P2',320,240,'0.2 0.1 1.2 0 0 0.2617993877991494')]:
  for condition in ['deterministic','noise']:
   sdf=E.Element('sdf',version='1.9');world=tag(sdf,'world',name='perception');physics=tag(world,'physics',name='dart',type='dart');tag(physics,'max_step_size',.001);tag(physics,'real_time_factor',1);tag(physics,'max_contacts',20);dart=tag(physics,'dart');tag(dart,'collision_detector','bullet');tag(tag(dart,'solver'),'solver_type','dantzig');tag(world,'gravity','0 0 -9.8')
   for library,name in [('physics','Physics'),('user-commands','UserCommands'),('scene-broadcaster','SceneBroadcaster'),('sensors','Sensors')]:
    plugin=tag(world,'plugin',filename=f'gz-sim-{library}-system',name='gz::sim::systems::'+name)
    if name=='Physics':tag(plugin,'engine','gz-physics-dartsim-plugin')
    if name=='Sensors':tag(plugin,'render_engine','ogre2')
   tag(world,'plugin',filename='/evidence/observer.so',name='rosm::PerceptionObserver')
   scene=tag(world,'scene');tag(scene,'ambient','0.4 0.4 0.4 1');tag(scene,'background','0.1 0.1 0.1 1');tag(scene,'shadows','true')
   sun=tag(world,'light',name='sun',type='directional');tag(sun,'direction','-0.5 0.1 -0.9');tag(sun,'diffuse','0.8 0.8 0.8 1');tag(sun,'specular','0.2 0.2 0.2 1');tag(sun,'cast_shadows','true')
   ground=tag(world,'model',name='ground');tag(ground,'static','true');link=tag(ground,'link',name='body');static_inertia(link)
   for kind in ['visual','collision']:
    shape=tag(link,kind,name='ground');plane=tag(tag(shape,'geometry'),'plane');tag(plane,'normal','0 0 1');tag(plane,'size','20 20')
    if kind=='collision':
     surface=tag(shape,'surface');ode=tag(tag(surface,'friction'),'ode');tag(ode,'mu',.8);tag(ode,'mu2',.8);tag(ode,'slip1',0);tag(ode,'slip2',0);tag(ode,'fdir1','1 0 0');tag(tag(surface,'bounce'),'restitution_coefficient',0);tag(shape,'max_contacts',20)
   for i in range(5):
    for j in range(4):box(world,f'common_box_{i}_{j}',[-4+i,-2+j,.25],[.5]*3,[(i+1)/5,(j+1)/4,.3])
   objects=geometry()
   for obj in objects:box(world,obj['name'],obj['center'],obj['size'],obj['color'],static=obj['name']!='occluder')
   rig=tag(world,'model',name='sensor_rig');tag(rig,'static','true');tag(rig,'pose',pose);link=tag(rig,'link',name='camera_body');static_inertia(link)
   for name,kind,sigma in [('rgb','camera',.01),('depth','depth_camera',.002)]:
    sensor=tag(link,'sensor',name=name,type=kind);tag(sensor,'always_on','true');tag(sensor,'update_rate',15);tag(sensor,'topic','/depth/image' if name=='depth' else '/rgb');tag(sensor,'gz_frame_id','camera_body')
    camera=tag(sensor,'camera');tag(camera,'horizontal_fov',math.pi/3);tag(camera,'optical_frame_id','camera_optical');tag(camera,'camera_info_topic','/depth/camera_info' if name=='depth' else '/rgb/info');im=tag(camera,'image');tag(im,'width',width);tag(im,'height',height);tag(im,'format','R8G8B8');clip=tag(camera,'clip');tag(clip,'near',.1);tag(clip,'far',10);noise=tag(camera,'noise',type='gaussian' if condition=='noise' else 'none');tag(noise,'mean',0);tag(noise,'stddev',sigma if condition=='noise' else 0)
   E.indent(sdf);(out/f'{variant}-{condition}.sdf').write_text(E.tostring(sdf,encoding='unicode')+'\n')
   profile={'schema_version':1,'variant':variant,'condition':condition,'dimensions':[width,height],'sensor_pose_xyz_rpy':[float(v) for v in pose.split()],'horizontal_fov_rad':math.pi/3,'clip_m':[.1,10],'native_image_rate_hz':15,'cloud_publication_grid_hz':10,'world_clock_native_expected_hz':1000,'clock_ros_mapping_hz':100,'optical_frame':{'name':'camera_optical','parent':'camera_body','body_from_optical_rotation_rows':[[0,0,1],[-1,0,0],[0,-1,0]],'quaternion_xyzw':[-.5,.5,-.5,.5]},'noise':{'depth_sigma_m':.002 if condition=='noise' else 0,'rgb_sigma_normalized':.01 if condition=='noise' else 0},'objects':objects,'common_ground_visual_m':[20,20],'common_boxes':20,'occluder_trajectory':'world center (1.51, -0.85 + 0.25*t, 1.3), kinematic pose command each 1ms; actual ECM pose retained independently','measurement':'construction smoke, zero simulation settling; no calibrated margins, candidate equivalence or independent-noise-trial claim'}
   (out/f'{variant}-{condition}.json').write_text(json.dumps(profile,indent=2)+'\n')
 files=[{'path':p.name,'bytes':p.stat().st_size,'sha256':hashlib.sha256(p.read_bytes()).hexdigest()} for p in sorted(out.iterdir()) if p.name!='assets.json']
 (out/'assets.json').write_text(json.dumps({'artifacts':files},indent=2)+'\n')
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);generate(p.parse_args().output)
