#!/usr/bin/env python3
"""Generate the accepted W1/W2 construction assets, without downloading assets."""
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

def noise(parent,sigma):
    n=ET.SubElement(parent,'noise',type='gaussian')
    for key,value in [('mean',0),('stddev',sigma),('bias_mean',0),('bias_stddev',0),('dynamic_bias_stddev',0),('dynamic_bias_correlation_time',0),('precision',0)]:tag(n,key,value)

def generate(destination):
    destination.mkdir(parents=True,exist_ok=True)
    for variant,radius,track in [('W1',.1,.4),('W2',.15,.5)]:
        planar=[0,0,.2,0,0,0] if variant=='W1' else [.05,0,.25,0,0,math.pi/12]
        profile={'schema_version':1,'profile':variant,'license':'CC0-1.0','mass_kg':5,'wheel_radius_m':radius,'track_m':track,
            'frames':{'world':'right-handed z-up','odom':'wheel integration initialized at zero, not world truth','chassis':'x forward, y left, z up','planar':planar,'multi':[.1,0,.25,0,0,0],'imu':[0]*6},
            'native_to_ros_mapping':{'clock':{'target_hz':100,'mapping':'first native sample at each simulation 10ms boundary'},'joint':{'target_hz':50,'mapping':'native JointStatePublisher update_rate=50'},'tf':{'target_hz':50,'mapping':'DiffDrive odom->chassis at50Hz; fixed sensor/support transforms serialized; wheel joint transforms from joint states'},'contact':{'target_hz':50,'mapping':'50Hz output windows retain all 1ms native contact samples; impulse estimate sums force*dt, not native solver impulse'},'planar':{'target_hz':10,'mapping':'all720 ranges and intensities; no decimation'},'multi':{'target_hz':10,'mapping':'all720x16 samples and native PointCloudPacked field/data bytes map to PointCloud2 without dropping fields'},'imu':{'target_hz':200,'mapping':'native sensor-local IMU with covariance, no fitted world alignment'}},
            'cases':{'motion':{'start_xy':[2,4],'duration_s':60,'cycle_s':20,'segments':[[0,8,.25,0],[8,10,0,0],[10,16,0,.5],[16,20,0,0]]},'ramp':{'start_xy':[3,-5],'duration_s':14,'forward_until_s':12},'collision':{'start_xy':[3,-8],'duration_s':14,'forward_until_s':12}},
            'regions':{'common_boxes':[-4.25,.25,-2.25,1.25],'free_motion':[1,6,3,7],'ramp':[2,7,-6,-4],'collision':[2,7,-9,-7]},
            'sensor_contract':{'lidar_horizontal':{'samples':720,'min_angle_rad':-math.pi,'max_angle_rad':math.pi,'resolution':1},'multi_vertical':{'samples':16,'min_angle_rad':-math.pi/12,'max_angle_rad':math.pi/12,'resolution':1},'range_m':[.1,10],'lidar_sigma_m':.005,'gyro_sigma_rad_s':.001,'accel_sigma_m_s2':.02,'bias_and_correlations':'absent; fields explicitly zero','finite_classes':['finite_interior','finite_minimum','finite_maximum','positive_infinity','negative_infinity','NaN']},
            'diff_drive':{'left_joint':'left_joint','right_joint':'right_joint','wheel_radius':radius,'wheel_separation':track,'topic':'/cmd_vel','odom_topic':'/odom','tf_topic':'/tf','frame_id':'odom','child_frame_id':'chassis','odom_publish_frequency':50,'min_linear_velocity':-.25,'max_linear_velocity':.25,'min_angular_velocity':-.5,'max_angular_velocity':.5,'min_linear_acceleration':-1,'max_linear_acceleration':1,'min_angular_acceleration':-2,'max_angular_acceleration':2,'min_linear_jerk':-10,'max_linear_jerk':10,'min_angular_jerk':-20,'max_angular_jerk':20},
            'actuation':'upstream DiffDrive kinematic velocity commands via JointVelocityCmd; wheel effort limit=-1 (unlimited), not force-limited torque control',
            'support':'fixed front sphere with sliding mu=.01, not an articulated caster','physics':{'engine':'gz-physics-dartsim-plugin','collision_detector':'bullet','solver':'dantzig','max_contacts':20,'step_s':.001,'real_time_factor':1,'gravity_m_s2':[0,0,-9.8]}}
        (destination/f'{variant}.json').write_text(json.dumps(profile,indent=2)+'\n')
        for case,values in profile['cases'].items():
            root=ET.Element('sdf',version='1.9');world=ET.SubElement(root,'world',name='wheeled')
            tag(world,'gravity',[0,0,-9.8]);p=ET.SubElement(world,'physics',name='declared_dart',type='dart')
            for k,v in [('max_step_size',.001),('real_time_factor',1),('real_time_update_rate',1000),('max_contacts',20)]:tag(p,k,v)
            dart=ET.SubElement(p,'dart');tag(dart,'collision_detector','bullet');tag(ET.SubElement(dart,'solver'),'solver_type','dantzig')
            plugin(world,'physics','Physics',{'engine':'gz-physics-dartsim-plugin'})
            plugin(world,'user-commands','UserCommands');plugin(world,'scene-broadcaster','SceneBroadcaster')
            plugin(world,'sensors','Sensors',{'render_engine':'ogre2'});plugin(world,'imu','Imu');plugin(world,'contact','Contact')
            scene=ET.SubElement(world,'scene');tag(scene,'ambient',[.4,.4,.4,1]);tag(scene,'background',[.1,.1,.1,1]);tag(scene,'shadows','true')
            light=ET.SubElement(world,'light',name='sun',type='directional');tag(light,'cast_shadows','true');tag(light,'direction',[-.5,.1,-.9]);tag(light,'diffuse',[.8,.8,.8,1]);tag(light,'specular',[.2,.2,.2,1])
            def static(name,pose,kind,size,color):
                m=ET.SubElement(world,'model',name=name);tag(m,'static','true');tag(m,'pose',pose);body(m,'body',[0]*6,kind,size,color=color);return m
            static('ground',[0]*6,'plane',[],(.3,.3,.3,1))
            for i in range(5):
                for j in range(4):static(f'box_{i}_{j}',[-4+i,-2+j,.25,0,0,0],'box',[.5]*3,((i+1)/6,(j+1)/5,(i*4+j+1)/21,1))
            static('ramp',[5,-5,.225,0,-math.pi/18,0],'box',[2,1,.1],(.7,.6,.2,1))
            static('obstacle',[5,-8,.25,0,0,0],'box',[.5]*3,(.8,.2,.2,1))
            model=ET.SubElement(world,'model',name='robot');tag(model,'pose',values['start_xy']+[radius+.1,0,0,0]);tag(model,'self_collide','false')
            chassis=body(model,'chassis',[0]*6,'box',[.5,.3,.2],4.45)
            for name,sign in [('left',1),('right',-1)]:
                body(model,name,[0,sign*track/2,-.1,0,0,0],'cylinder',[radius,.04],.25)
                joint=ET.SubElement(model,'joint',name=name+'_joint',type='revolute');tag(joint,'parent','chassis');tag(joint,'child',name)
                axis=ET.SubElement(joint,'axis');tag(axis,'xyz',[0,1,0]);limit=ET.SubElement(axis,'limit')
                for k,v in [('lower',-1e16),('upper',1e16),('effort',-1),('velocity',-1)]:tag(limit,k,v)
                dynamics=ET.SubElement(axis,'dynamics');tag(dynamics,'damping',0);tag(dynamics,'friction',0)
            body(model,'support',[.2,0,.04-radius-.1,0,0,0],'sphere',[.04],.05,.01)
            joint=ET.SubElement(model,'joint',name='support_mount',type='fixed');tag(joint,'parent','chassis');tag(joint,'child','support')
            for name,layers,pose in [('planar',1,planar),('multi',16,[.1,0,.25,0,0,0])]:
                s=ET.SubElement(chassis,'sensor',name=name,type='gpu_lidar');tag(s,'pose',pose);tag(s,'topic','/'+name);tag(s,'gz_frame_id',name);tag(s,'always_on','true');tag(s,'visualize','false');tag(s,'update_rate',10)
                lidar=ET.SubElement(s,'lidar');scan=ET.SubElement(lidar,'scan')
                for axis,count,minimum,maximum in [('horizontal',720,-math.pi,math.pi),('vertical',layers,-math.pi/12 if layers>1 else 0,math.pi/12 if layers>1 else 0)]:
                    child=ET.SubElement(scan,axis)
                    for k,v in [('samples',count),('resolution',1),('min_angle',minimum),('max_angle',maximum)]:tag(child,k,v)
                r=ET.SubElement(lidar,'range');tag(r,'min',.1);tag(r,'max',10);tag(r,'resolution',.001)
                n=ET.SubElement(lidar,'noise');tag(n,'type','gaussian');tag(n,'mean',0);tag(n,'stddev',.005)
            s=ET.SubElement(chassis,'sensor',name='imu',type='imu');tag(s,'pose',[0]*6);tag(s,'topic','/imu');tag(s,'gz_frame_id','imu');tag(s,'always_on','true');tag(s,'update_rate',200)
            imu=ET.SubElement(s,'imu')
            for k,sigma in [('angular_velocity',.001),('linear_acceleration',.02)]:
                child=ET.SubElement(imu,k)
                for axis in ['x','y','z']:noise(ET.SubElement(child,axis),sigma)
            for link in model.findall('link'):
                s=ET.SubElement(link,'sensor',name='contact',type='contact');tag(s,'topic','/contact/'+link.attrib['name']);tag(s,'update_rate',50);contact=ET.SubElement(s,'contact');tag(contact,'collision','collision');tag(contact,'topic','/contact/'+link.attrib['name'])
            plugin(model,'diff-drive','DiffDrive',profile['diff_drive'])
            plugin(model,'joint-state-publisher','JointStatePublisher',{'topic':'/joint','update_rate':50})
            observer=ET.SubElement(world,'plugin',filename='/evidence/observer.so',name='rosm::WheeledObserver')
            tag(observer,'case',case)
            ET.indent(root);ET.ElementTree(root).write(destination/f'{variant}-{case}.sdf',encoding='utf-8',xml_declaration=True)
    hashes={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(destination.iterdir()) if p.suffix in ['.json','.sdf'] and p.name!='hashes.json'}
    (destination/'hashes.json').write_text(json.dumps(hashes,indent=2)+'\n')
if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('output',type=Path);generate(parser.parse_args().output)
