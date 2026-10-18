#!/usr/bin/env python3
"""Independent construction/force-mode/FK checks and descriptive analytic oracles."""
import argparse
from collections import Counter
import gzip
import hashlib
import json
import math
from pathlib import Path
import statistics
import sys
# Archived entrypoints must never write bytecode into their sealed source tree.
sys.dont_write_bytecode = True
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from reference_common.integrity import verify_capture

def need(ok,why):
 if not ok:raise ValueError(why)
def read(path):return json.loads(path.read_text())
def rows(root,name):
 with gzip.open(root/(name+'.jsonl.gz'),'rt') as stream:
  for line in stream:yield json.loads(line)
def stamp(msg):
 t=msg['header']['stamp'] if 'header' in msg else msg['sim'];return int(t.get('sec',0))*1000000000+int(t.get('nsec',0))
def same(a,b):return math.isclose(a,b,rel_tol=1e-13,abs_tol=1e-12)
def add(*vectors):return [sum(v[i] for v in vectors) for i in range(3)]
def arm(length,angle):return [length*math.cos(angle),0,-length*math.sin(angle)]
def quaternion(angle):return [math.cos(angle/2),0,math.sin(angle/2),0]

def validate_asset(root,variant,case,effective):
 sdf=ET.parse(root/'world.sdf').getroot();need(sdf.attrib['version']=='1.9','asset must be SDF1.9');world=sdf.find('world');need(world.findtext('gravity')=='0 0 -9.8','wrong gravity')
 need(len([m for m in world.findall('model') if m.attrib['name'].startswith('box_')])==20,'missing common boxes')
 ground=world.find("model[@name='ground']");need(ground.findtext('static')=='true' and [float(x) for x in ground.findtext('pose').split()]==[0]*6 and [float(x) for x in ground.findtext('link/collision/geometry/plane/size').split()]==[20,20] and ground.findtext('link/collision/geometry/plane/normal')=='0 0 1','wrong ground construction')
 colors=set()
 for i in range(5):
  for j in range(4):
   box=world.find("model[@name='box_%d_%d']"%(i,j));need(box is not None and box.findtext('static')=='true','missing static box');need([float(x) for x in box.findtext('pose').split()]==[-4+i,-2+j,.25,0,0,0] and [float(x) for x in box.findtext('link/collision/geometry/box/size').split()]==[.5]*3,'wrong common box placement/size');colors.add(box.findtext('link/visual/material/diffuse'))
 need(len(colors)==20,'common box materials not distinct')
 cube=world.find("model[@name='cube']");need([float(x) for x in cube.findtext('pose').split()]==[3,-5,2,0,0,0] and [float(x) for x in cube.findtext('link/collision/geometry/box/size').split()]==[.4]*3,'wrong freefall primitive/placement')
 need(effective['engine']=='gz-physics-dartsim-plugin' and effective['solver']=='dantzig' and effective['collision_detector']=='bullet' and effective['max_contacts']==20 and effective['step_s']==.001,'effective solver mismatch')
 need(effective['contact_constraint']=={'constraint_force_mixing':1e-5,'error_allowance_m':0,'error_reduction_parameter':.01,'max_error_reduction_velocity_m_s':.001},'unfrozen contact solver')
 for m in world.findall('model'):
  for collision in m.findall('link/collision'):
   for k,v in [('mu',.8),('mu2',.8),('slip1',0),('slip2',0)]:need(float(collision.findtext('surface/friction/ode/'+k))==v,'wrong contact material')
   need(float(collision.findtext('surface/bounce/restitution_coefficient'))==0,'wrong restitution')
 l2=.3 if variant=='J1' else .45;mass=.5 if variant=='J1' else 1
 expected={'cube/body':(1,[2/75]*3)}
 if case!='freefall':expected.update({'mechanism/base':(5,[1/120]*3),'mechanism/link2':(.5,[1/4800,.003854166666666667,.003854166666666667] if variant=='J1' else [1/4800,.008541666666666668,.008541666666666668])})
 if case not in ['pendulum','freefall']:expected.update({'mechanism/link1':(1,[1/2400,.013541666666666667,.013541666666666667]),'mechanism/slider':(mass,[mass/2400,mass/960,mass/960])})
 need(set(effective['links'])==set(expected),'wrong observed moving/static body set')
 for key,(m,inertia) in expected.items():
  actual=effective['links'][key];need(actual['mass_kg']==m and all(same(a,b) for a,b in zip(actual['inertia_kg_m2'],inertia)),'analytic mass/inertia mismatch: '+key)
 model=world.find("model[@name='mechanism']");runtime=ET.parse(root/'effective.sdf').getroot().find("world/model[@name='mechanism']")
 if case!='freefall':
  need([float(x) for x in model.findtext('pose').split()]==[2,4,1.5,0,0,0],'wrong fixed base placement')
  need(model.findtext("joint[@name='world_mount']/parent")=='world','base not world-fixed')
  axis_expected={'joint2':([0,1,0],-1.57,1.57,5,.1,.05)}
  if case!='pendulum':axis_expected.update({'joint1':([0,1,0],-1.57,1.57,5,.1,.05),'slide':([1,0,0],0,.2,10,1,.1)})
  for name,(axis,lo,hi,effort,damping,friction) in axis_expected.items():
   a=effective['joints'][name];need(a=={'axis':axis,'lower':lo,'upper':hi,'effort':effort,'damping':damping,'friction':friction},'wrong effective axis/limits/dynamics: '+name)
   j=model.find("joint[@name='%s']"%name);need([float(x) for x in j.findtext('axis/xyz').split()]==axis,'wrong serialized axis')
   for path,v in [('limit/lower',lo),('limit/upper',hi),('limit/effort',effort),('dynamics/damping',damping),('dynamics/friction',friction)]:need(float(j.findtext('axis/'+path))==v,'wrong serialized limits/dynamics')
  for name,length in ([('link2',l2)] if case=='pendulum' else [('link1',.4),('link2',l2)]):need([float(x) for x in model.findtext("link[@name='%s']/collision/geometry/box/size"%name).split()]==[length,.05,.05],'wrong geometry')
  controllers=runtime.findall("plugin[@filename='gz-sim-joint-controller-system']")
  if case=='pendulum':need(not controllers,'passive pendulum has active controller')
  else:
   need(len(controllers)==3,'missing native controller')
   for controller in controllers:
    name=controller.findtext('joint_name');slider=name=='slide';cap=10 if slider else 5
    expected_fields={'use_force_commands':'true','p_gain':200 if slider else 20,'i_gain':20 if slider else 5,'d_gain':0,'i_max':5 if slider else 2,'i_min':-5 if slider else -2,'cmd_max':cap,'cmd_min':-cap,'cmd_offset':0,'initial_velocity':0}
    for key,value in expected_fields.items():
     actual=controller.findtext(key);need(actual is not None and (actual==value if isinstance(value,str) else float(actual)==value),'unfrozen force-mode controller field '+key)
 return l2

def pendulum_oracle(length,samples):
 # Independent continuous mechanics: a uniform box about its end, viscous and
 # Coulomb torque. q=0 is down, q(0)=.3, qdot(0)=0. No fitted parameter/phase.
 mass=.5;I=mass*(length*length/3+.05*.05/12);k=mass*9.8*length/2;b=.1;friction=.05
 q=.3;v=0;time=0;h=.0001;errors=[];velocity_errors=[]
 def acceleration(angle,speed):
  drive=-k*math.sin(angle)-b*speed
  if abs(speed)<1e-12 and abs(drive)<=friction:return 0
  sign=math.copysign(1,speed) if abs(speed)>=1e-12 else math.copysign(1,drive)
  return (drive-friction*sign)/I
 for t,observed,speed in samples:
  while time<t-1e-12:
   dt=min(h,t-time);a=acceleration(q,v)
   # Classical RK4 integration of the separately derived piecewise ODE.
   k1q=v;k1v=a;k2q=v+dt*k1v/2;k2v=acceleration(q+dt*k1q/2,v+dt*k1v/2);k3q=v+dt*k2v/2;k3v=acceleration(q+dt*k2q/2,v+dt*k2v/2);k4q=v+dt*k3v;k4v=acceleration(q+dt*k3q,v+dt*k3v)
   nextq=q+dt*(k1q+2*k2q+2*k3q+k4q)/6;nextv=v+dt*(k1v+2*k2v+2*k3v+k4v)/6
   if v*nextv<0 and abs(k*math.sin(nextq))<=friction:nextv=0
   q,v=nextq,nextv;time+=dt
  errors.append(observed-q);velocity_errors.append(speed-v)
 wn=math.sqrt(k/I);zeta=b/(2*math.sqrt(k*I));zero=[]
 for prev,cur in zip(samples,samples[1:]):
  if prev[1]*cur[1]<0:zero.append(prev[0]+(cur[0]-prev[0])*abs(prev[1])/(abs(prev[1])+abs(cur[1])))
 return {'model':'isolated second-link box; fixed parent; zero hanging down; +Y hinge; no actuation','initial_angle_rad':.3,'pivot_inertia_kg_m2':I,'gravity_stiffness_Nm_rad':k,'viscous_Nm_s_rad':b,'coulomb_Nm':friction,'independent_rk4_step_s':h,'small_angle_no_friction_undamped_period_s':2*math.pi/wn,'small_angle_viscous_only_period_s':2*math.pi/(wn*math.sqrt(1-zeta*zeta)),'observed_zero_crossings_s':zero,'observed_same_direction_periods_s':[zero[i+2]-zero[i] for i in range(len(zero)-2)],'position_residual_abs_max_rad':max(map(abs,errors)),'velocity_residual_abs_max_rad_s':max(map(abs,velocity_errors)),'final_position_residual_rad':errors[-1],'claim':'descriptive only; viscous-only period is not exact for finite amplitude plus Coulomb sticking; DART discrete friction/constraints may differ from continuous ODE, no approved margin'}

def check(root):
 verify_capture(root)
 req=read(root/'request.json');case=req['case'];variant=req['variant'];need(not req['aborted'],'aborted capture');need(read(root/'capture-result.json')['status']=='completed','capture failed');effective=read(root/'effective.json');l2=validate_asset(root,variant,case,effective)
 stats={};directions=Counter();contacts=Counter();contact_stamps={};joint_frames={};force_integral=[0.,0.,0.];force_max=0;cube=[];pendulum=[];first=None;last=None;max_depth=0;max_fk=0;force_samples=0;n=0
 for row in rows(root,'truth'):
  n+=1;need(row['iteration']==n and row['sim_ns']==n*1000000 and row['dt_ns']==1000000,'missing1ms sample');need(row['frame']=='world' and row['units']=='m,s,rad,kg,N,Nm','wrong units/frame')
  if first is None:first=row
  if last:need(row['wall_monotonic_ns']>last['wall_monotonic_ns'] and row['engine_process_cpu_ns']>=last['engine_process_cpu_ns'],'clock or CPU provenance regressed')
  last=row;t=n*.001;directions[row['command']['direction']]+=1
  if n%20==0:joint_frames[row['sim_ns']]=row.get('joints',{})
  if case not in ['pendulum','freefall']:
   # First publication at1ms then every20ms; exactly5000 observed steps per5s segment.
   segment=(n-1)//5000;expected_direction=(1 if segment%2==0 else -1) if case=='motion' else (1 if segment==0 else 0) if case=='stop' else (-1 if segment==0 else 1)
   need(row['command']['actuation_enabled'] and row['command']['direction']==expected_direction and row['command']['last_published_sim_ns']==(1+20*((n-1)//20))*1000000,'wrong alternating/stop command schedule')
  else:need(not row['command']['actuation_enabled'] and row['command']['last_published_sim_ns']==-1,'passive/freefall command present')
  for name,j in row.get('joints',{}).items():
   need(j['units']==('m,m/s,N' if name=='slide' else 'rad,rad/s,Nm'),'joint units changed');need(len(j['position'])==len(j['velocity'])==1,'missing joint state');q=j['position'][0];v=j['velocity'][0]
   state=stats.setdefault(name,{'minimum_position':math.inf,'maximum_position':-math.inf,'maximum_abs_velocity':0,'maximum_abs_force_command':0,'final_position':0,'final_velocity':0,'stop_velocities':[]});state['minimum_position']=min(state['minimum_position'],q);state['maximum_position']=max(state['maximum_position'],q);state['maximum_abs_velocity']=max(state['maximum_abs_velocity'],abs(v));state['final_position']=q;state['final_velocity']=v
   need(j['kinematic_velocity_command'] is None,'direct kinematic velocity command present')
   if case=='pendulum':need(j['force_command'] is None and not row['command']['actuation_enabled'],'passive trial actuated')
   else:
    command=j['force_command'];need(isinstance(command,list) and len(command)==1,'native force command absent');need(abs(command[0])<=(10 if name=='slide' else 5),'effort cap exceeded');state['maximum_abs_force_command']=max(state['maximum_abs_force_command'],abs(command[0]));force_samples+=1
   if case=='stop' and t>=7:state['stop_velocities'].append(abs(v))
  if case!='freefall':
   base=[2,4,1.5];expected={'base':(base,0)};q2=row['joints']['joint2']['position'][0]
   if case=='pendulum':expected['link2']=(add(base,arm(l2/2,math.pi/2+q2)),math.pi/2+q2);pendulum.append((t,q2,row['joints']['joint2']['velocity'][0]))
   else:
    q1=row['joints']['joint1']['position'][0];slide=row['joints']['slide']['position'][0];pivot=add(base,arm(.4,q1));expected.update({'link1':(add(base,arm(.2,q1)),q1),'link2':(add(pivot,arm(l2/2,q1+q2)),q1+q2),'slider':(add(pivot,arm(l2+.05+slide,q1+q2)),q1+q2)})
   for name,(position,angle) in expected.items():
    measured=row['links']['mechanism/'+name];error=max(abs(a-b) for a,b in zip(position,measured['position_m']));max_fk=max(max_fk,error);need(error<1e-10,'rigid frame composition disagrees');q=quaternion(angle);need(any(all(same(sign*a,b) for a,b in zip(q,measured['quaternion_wxyz'])) for sign in [1,-1]),'link orientation disagrees')
  body=row['links']['cube/body'];cube.append((t,body['position_m'][2],body['linear_velocity_m_s'][2],any(c['link']=='cube/body' for c in row['contacts'])))
  for c in row['contacts']:
   contacts[c['collision1']+'|'+c['collision2']]+=1;contact_stamps.setdefault('contact-'+c['link'].replace('/','-'),set()).add(row['sim_ns'])
   for p in c['points']:
    max_depth=max(max_depth,p.get('depth_m',0));values=p.get('force_N_raw',[0,0,0]);force_max=max(force_max,math.sqrt(sum(v*v for v in values)))
    for k,v in enumerate(values):force_integral[k]+=v*.001
 need(n==req['planned_iterations'],'incomplete trial')
 if case=='motion':need(set(directions)=={1,-1},'alternating program incomplete')
 if case=='stop':need(set(directions)=={1,0},'stop command absent')
 if case=='limits':need(set(directions)=={-1,1},'limit program incomplete')
 if case=='pendulum':need(abs(first['joints']['joint2']['position'][0]-.3)<.0001,'initial pendulum displacement incorrect')
 expected_duration={'motion':20000,'stop':10000,'limits':10000,'pendulum':8000,'freefall':1200}[case]
 if 'pilot' in req:
  pilot=req['pilot'];settling=20 if case=='motion' else 0
  need(pilot['version'] in (2,3) and (case=='motion' or pilot['version']==3) and pilot['settling_s']==settling and pilot['measurement_s']==60 and req['warmup_sim_s']==settling,'unsupported provisional pilot window')
  expected_duration=(settling+60)*1000
 need(n==expected_duration,'wrong declared construction or provisional pilot duration')
 rates={}
 expected_streams={'truth','world-mechanism_world-clock','contact-cube-body'}
 if case!='freefall':expected_streams.update({'joint'}|{'contact-mechanism-'+link for link in (['base','link2'] if case=='pendulum' else ['base','link1','link2','slider'])})
 need({p.name.removesuffix('.jsonl.gz') for p in root.glob('*.jsonl.gz')}==expected_streams,'missing or unexpected native stream')
 for path in sorted(root.glob('*.jsonl.gz')):
  if path.name=='truth.jsonl.gz':continue
  name=path.name.removesuffix('.jsonl.gz');stamps=[];seq=0
  for row in rows(root,name):
   seq+=1;need(row['sequence']==seq,'missing receive record');m=row['message'];ns=stamp(m);stamps.append(ns)
   if name=='joint' and ns>0:
    need(m['name']=='mechanism' and ns in joint_frames,'unknown joint frame/time');published={j['name']:j['axis1'] for j in m['joint'] if 'axis1' in j};truth=joint_frames[ns];need(set(published)==set(truth),'missing published joint')
    for joint_name,state in truth.items():
     need(same(published[joint_name]['position'],state['position'][0]) and same(published[joint_name]['velocity'],state['velocity'][0]),'published joint state differs from physics observation')
  unique=sorted(set(t for t in stamps if t>0));period=1000000 if name=='world-mechanism_world-clock' else 20000000 if name=='joint' else None
  if period:need(set(unique)==set(range(period,n*1000000+1,period)),'native cadence incomplete: '+name)
  if name.startswith('contact-'):need(set(unique)==contact_stamps.get(name,set()),'contact transport/truth coverage differs: '+name)
  rates[name]={'received':seq,'unique_positive_stamps':len(unique),'zero_stamps':sum(t==0 for t in stamps),'native_mean_hz':(len(unique)-1)*1e9/(unique[-1]-unique[0]) if len(unique)>1 else None,'target_ros_hz':100 if name.startswith('world-') else 50,'minimum_interval_ns':min((b-a for a,b in zip(unique,unique[1:])),default=None),'maximum_interval_ns':max((b-a for a,b in zip(unique,unique[1:])),default=None),'empty_contact_semantics':'native publishes only nonempty contacts; every empty observation retained in truth'}
 contact_time=next((t for t,z,v,c in cube if c),None);need(contact_time is not None,'cube ground contact absent');analytic_contact=math.sqrt(3.6/9.8);pre=[(t,z,v) for t,z,v,c in cube if t<min(contact_time,analytic_contact)]
 freefall={'oracle':'z=2-4.9*t^2; vz=-9.8*t before contact; no fitted offset','analytic_z_at_half_second_m':.775,'analytic_contact_s':analytic_contact,'first_observed_contact_s':contact_time,'precontact_samples':len(pre),'max_z_residual_m':max(abs(z-(2-4.9*t*t)) for t,z,v in pre),'max_vz_residual_m_s':max(abs(v+9.8*t) for t,z,v in pre),'final_z_m':cube[-1][1],'final_one_second_z_range_m':[min(z for t,z,v,c in cube if t>cube[-1][0]-1),max(z for t,z,v,c in cube if t>cube[-1][0]-1)],'final_one_second_max_abs_vz_m_s':max(abs(v) for t,z,v,c in cube if t>cube[-1][0]-1),'claim':'descriptive continuous freefall versus discrete DART; no registered fidelity margin'}
 for name,stat in stats.items():
  values=stat.pop('stop_velocities');stat['stop_mean_abs_velocity']=statistics.mean(values) if values else None
  lo,hi=(0,.2) if name=='slide' else (-1.57,1.57);stat['lower_limit_overshoot']=max(0,lo-stat['minimum_position']);stat['upper_limit_overshoot']=max(0,stat['maximum_position']-hi)
 return {'construction':'verified_discrete_capture','gate_result':'blocked','scope':'reference construction only; no calibrated equivalence, MoveIt/ros2_control support or native performance','variant':variant,'case':case,'samples':n,'effective':effective,'force_command_samples':force_samples,'joints':stats,'command_direction_counts':dict(directions),'maximum_fk_arithmetic_residual_m':max_fk,'contacts':{'pairs':dict(contacts),'maximum_depth_m':max_depth,'maximum_raw_force_norm_N':force_max,'sum_raw_reported_force_dt_N_s':force_integral,'raw_vector_limits':'world basis; signed collision-pair assignment, torque and direct solver impulse unavailable; raw force integral is a sum of reports, not net body impulse'},'native_rates':rates,'freefall':freefall,'pendulum':pendulum_oracle(l2,pendulum) if pendulum else None,'cost':{'engine_process_cpu_ns_between_first_last':last['engine_process_cpu_ns']-first['engine_process_cpu_ns'],'reference_wall_ns_between_first_last':last['wall_monotonic_ns']-first['wall_monotonic_ns'],'observer':read(root/'observer-cost.json'),'collector':read(root/'collector-cost.json'),'claim':'instrumented reference cost only; no per-native-plugin attribution or native performance comparison'}}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('attempt',type=Path);a=p.parse_args()
 try:r=check(a.attempt);code=0
 except Exception as e:r={'construction':'blocked','gate_result':'blocked','reason':str(e)};code=1
 print(json.dumps(r,indent=2,allow_nan=False));sys.exit(code)
