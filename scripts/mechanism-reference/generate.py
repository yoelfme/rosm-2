#!/usr/bin/env python3
"""Generate the accepted J1/J2 construction assets, without downloading assets."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import xml.etree.ElementTree as ET

def tag(parent,name,value):
    child=ET.SubElement(parent,name); child.text=' '.join(map(str,value)) if isinstance(value,(list,tuple)) else str(value); return child

def shape(parent,kind,size):
    geometry=ET.SubElement(parent,'geometry'); part=ET.SubElement(geometry,kind)
    if kind=='box': tag(part,'size',size)
    elif kind=='cylinder': tag(part,'radius',size[0]); tag(part,'length',size[1])
    elif kind=='sphere': tag(part,'radius',size[0])
    else: tag(part,'normal',[0,0,1]); tag(part,'size',[20,20])

def body(model,name,pose,kind,size,mass=None,friction=.8,color=(.4,.5,.6,1)):
    link=ET.SubElement(model,'link',name=name); tag(link,'pose',pose)
    tag(link,'gravity','true'); tag(link,'kinematic','false')
    if mass is not None:
        inertial=ET.SubElement(link,'inertial');tag(inertial,'mass',mass);tag(inertial,'pose',[0]*6)
        if kind=='box': x,y,z=size; diagonal=[mass*(y*y+z*z)/12,mass*(x*x+z*z)/12,mass*(x*x+y*y)/12]
        elif kind=='cylinder': r,w=size; diagonal=[mass*(3*r*r+w*w)/12,mass*r*r/2,mass*(3*r*r+w*w)/12]
        else: diagonal=[2*mass*size[0]**2/5]*3
        inertia=ET.SubElement(inertial,'inertia')
        for key,value in zip(['ixx','iyy','izz','ixy','ixz','iyz'],diagonal+[0]*3):tag(inertia,key,value)
        decay=ET.SubElement(link,'velocity_decay');tag(decay,'linear',0);tag(decay,'angular',0)
    collision=ET.SubElement(link,'collision',name='collision');tag(collision,'max_contacts',20)
    if kind=='cylinder': tag(collision,'pose',[0,0,0,math.pi/2,0,0])
    shape(collision,kind,size)
    surface=ET.SubElement(collision,'surface');ode=ET.SubElement(ET.SubElement(surface,'friction'),'ode')
    for key,value in [('mu',friction),('mu2',friction),('slip1',0),('slip2',0),('fdir1',[1,0,0])]:tag(ode,key,value)
    tag(ET.SubElement(surface,'bounce'),'restitution_coefficient',0)
    tag(ET.SubElement(surface,'contact'),'collide_bitmask',65535)
    visual=ET.SubElement(link,'visual',name='visual')
    if kind=='cylinder':tag(visual,'pose',[0,0,0,math.pi/2,0,0])
    shape(visual,kind,size);mat=ET.SubElement(visual,'material');tag(mat,'ambient',color);tag(mat,'diffuse',color)
    return link

def plugin(parent,stem,name,values=None):
    out=ET.SubElement(parent,'plugin',filename=f'gz-sim-{stem}-system',name=f'gz::sim::systems::{name}')
    for key,value in (values or {}).items():tag(out,key,value)
    return out

def joint(model,name,parent,child,position,axis,lower,upper,effort,damping,friction,kind='revolute',pitch=0):
 j=ET.SubElement(model,'joint',name=name,type=kind);tag(j,'parent',parent);tag(j,'child',child)
 pose=tag(j,'pose',position+[0,pitch,0]);pose.set('relative_to','__model__')
 if kind!='fixed':
  a=ET.SubElement(j,'axis');tag(a,'xyz',axis);limits=ET.SubElement(a,'limit')
  for k,v in [('lower',lower),('upper',upper),('effort',effort),('velocity',-1)]:tag(limits,k,v)
  d=ET.SubElement(a,'dynamics')
  for k,v in [('damping',damping),('friction',friction),('spring_reference',0),('spring_stiffness',0)]:tag(d,k,v)
 return j

def generate(destination):
 destination.mkdir(parents=True,exist_ok=True)
 for variant,l2,slider_mass in [('J1',.3,.5),('J2',.45,1.)]:
  controllers={}
  for name,cap,p,i,imax in [('joint1',5,20,5,2),('joint2',5,20,5,2),('slide',10,200,20,5)]:
   controllers[name]={'joint_name':name,'topic':'/command/'+name,'initial_velocity':0,'use_force_commands':'true','p_gain':p,'i_gain':i,'d_gain':0,'i_max':imax,'i_min':-imax,'cmd_max':cap,'cmd_min':-cap,'cmd_offset':0}
  profile={'schema_version':1,'profile':variant,'license':'CC0-1.0','link_lengths_m':[.4,l2],'link_masses_kg':[1,.5],'slider_mass_kg':slider_mass,'cross_section_m':[.05,.05],'slider_size_m':[.1,.05,.05],'base_size_m':[.1,.1,.1],'base_mass_kg':5,'base_position_world_m':[2,4,1.5],'frames':'right-handed +Z world up; serial revolute axes +Y, links initially +X; prismatic axis +X in second-link frame','joint_limits':{'joint1':[-1.57,1.57],'joint2':[-1.57,1.57],'slide':[0,.2]},'damping':{'revolute_Nm_s_rad':.1,'prismatic_N_s_m':1},'coulomb_friction':{'revolute_Nm':.05,'prismatic_N':.1},'controllers':controllers,'cases':{'motion':{'duration_s':20,'program':'alternate +0.5/-0.5rad/s and+0.05/-0.05m/s every5s, initial positive; four full segments'},'stop':{'duration_s':10,'program':'positive velocity0..5s, then zero-velocity hold5..10s; not a position lock'},'limits':{'duration_s':10,'initial_joint_positions':[-1.56,-1.56,.001],'program':'negative velocity0..5s then positive5..10s; deliberate lower-limit approach, separate from initially +X normal construction'},'pendulum':{'duration_s':8,'link':'isolated second-link primitive, fixed parent; no other moving link','zero_angle':'hanging vertically downward; +Y hinge; positive rotation from downward toward -X','initial_angle_rad':.3,'actuation':'absent; no JointController or command components'},'freefall':{'duration_s':1.2,'cube_side_m':.4,'mass_kg':1,'initial_center_world_m':[3,-5,2],'initial_velocity_m_s':[0,0,0]}},'native_to_ros_mapping':{'clock':{'target_hz':100,'mapping':'first native1ms stamp at each10ms boundary'},'joint':{'target_hz':50,'mapping':'native JointStatePublisher update_rate50; use axis1 position/velocity only, topology and joint kinds from SDF because native protobuf omits type/effort/friction; paused zero stamps counted separately'},'tf':{'target_hz':50,'mapping':'joint state at50Hz plus frozen model joint/link transforms; fresh complete world truth at1kHz retained independently'},'contact':{'target_hz':50,'mapping':'20 native1ms observations per20ms window, including empty contact observations; no claim native producer runs at50Hz'}},'physics':{'engine':'gz-physics-dartsim-plugin','step_s':.001,'gravity_m_s2':[0,0,-9.8],'real_time_factor':1,'solver':'dantzig','collision_detector':'bullet','max_contacts':20},'contact':{'mu':.8,'mu2':.8,'slip1':0,'slip2':0,'restitution':0,'self_collision':False},'regions':{'common_boxes':[-4.25,.25,-2.25,1.25],'mechanism':[.5,3.5,3,5],'freefall':[2.8,3.2,-5.2,-4.8]},'measurement':'every1ms fresh native physics state and pre-physics force command; command publication phase1ms then every20ms, each5s segment has5000 samples; native process CPU time plus observer callback thread CPU; no per-plugin attribution'}
  (destination/(variant+'.json')).write_text(json.dumps(profile,indent=2)+'\n')
  for case in profile['cases']:
   root=ET.Element('sdf',version='1.9');world=ET.SubElement(root,'world',name='mechanism_world');tag(world,'gravity',[0,0,-9.8]);p=ET.SubElement(world,'physics',name='declared_dart',type='dart')
   for k,v in [('max_step_size',.001),('real_time_factor',1),('real_time_update_rate',1000),('max_contacts',20)]:tag(p,k,v)
   dart=ET.SubElement(p,'dart');tag(dart,'collision_detector','bullet');tag(ET.SubElement(dart,'solver'),'solver_type','dantzig')
   plugin(world,'physics','Physics',{'engine':'gz-physics-dartsim-plugin'});plugin(world,'user-commands','UserCommands');plugin(world,'scene-broadcaster','SceneBroadcaster');plugin(world,'contact','Contact')
   scene=ET.SubElement(world,'scene');tag(scene,'ambient',[.4,.4,.4,1]);tag(scene,'background',[.1,.1,.1,1]);tag(scene,'shadows','true')
   light=ET.SubElement(world,'light',name='sun',type='directional');tag(light,'cast_shadows','true');tag(light,'direction',[-.5,.1,-.9]);tag(light,'diffuse',[.8,.8,.8,1]);tag(light,'specular',[.2,.2,.2,1])
   def static(name,pose,kind,size,color):
    m=ET.SubElement(world,'model',name=name);tag(m,'static','true');tag(m,'pose',pose);body(m,'body',[0]*6,kind,size,color=color)
   static('ground',[0]*6,'plane',[],(.3,.3,.3,1))
   for i in range(5):
    for j in range(4):static(f'box_{i}_{j}',[-4+i,-2+j,.25,0,0,0],'box',[.5]*3,((i+1)/6,(j+1)/5,(i*4+j+1)/21,1))
   # Independent cube occupies a separate region in every full mechanism world.
   cube=ET.SubElement(world,'model',name='cube');tag(cube,'pose',[3,-5,2,0,0,0]);body(cube,'body',[0]*6,'box',[.4]*3,1)
   if case!='freefall':
    model=ET.SubElement(world,'model',name='mechanism');tag(model,'pose',[2,4,1.5,0,0,0]);tag(model,'self_collide','false');body(model,'base',[0]*6,'box',[.1]*3,5)
    joint(model,'world_mount','world','base',[0,0,0],None,0,0,0,0,0,kind='fixed')
    if case=='pendulum':
     body(model,'link2',[0,0,-l2/2,0,math.pi/2,0],'box',[l2,.05,.05],.5)
     joint(model,'joint2','base','link2',[0,0,0],[0,1,0],-1.57,1.57,5,.1,.05,pitch=math.pi/2)
    else:
     body(model,'link1',[.2,0,0,0,0,0],'box',[.4,.05,.05],1);body(model,'link2',[.4+l2/2,0,0,0,0,0],'box',[l2,.05,.05],.5);body(model,'slider',[.4+l2+.05,0,0,0,0,0],'box',[.1,.05,.05],slider_mass)
     joint(model,'joint1','base','link1',[0,0,0],[0,1,0],-1.57,1.57,5,.1,.05)
     joint(model,'joint2','link1','link2',[.4,0,0],[0,1,0],-1.57,1.57,5,.1,.05)
     joint(model,'slide','link2','slider',[.4+l2,0,0],[1,0,0],0,.2,10,1,.1,kind='prismatic')
     for name,settings in controllers.items():plugin(model,'joint-controller','JointController',settings)
    plugin(model,'joint-state-publisher','JointStatePublisher',{'topic':'/joint','update_rate':50})
   for model in world.findall('model'):
    if model.attrib['name'] not in ['mechanism','cube']:continue
    for link in model.findall('link'):
     sensor=ET.SubElement(link,'sensor',name='contact',type='contact');tag(sensor,'update_rate',50);contact=ET.SubElement(sensor,'contact');tag(contact,'collision','collision');tag(contact,'topic','/contact/'+model.attrib['name']+'/'+link.attrib['name'])
   observer=ET.SubElement(world,'plugin',filename='/evidence/observer.so',name='rosm::MechanismObserver');tag(observer,'case',case)
   if case=='pendulum':tag(observer,'initial_position',.3)
   elif case=='limits':tag(observer,'initial_positions',[-1.56,-1.56,.001])
   ET.indent(root);ET.ElementTree(root).write(destination/(variant+'-'+case+'.sdf'),encoding='utf-8',xml_declaration=True)
 hashes={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(destination.iterdir()) if p.suffix in ['.json','.sdf'] and p.name!='hashes.json'}
 (destination/'hashes.json').write_text(json.dumps(hashes,indent=2)+'\n')
if __name__=='__main__':
 parser=argparse.ArgumentParser();parser.add_argument('output',type=Path);generate(parser.parse_args().output)
