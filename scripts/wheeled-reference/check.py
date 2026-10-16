#!/usr/bin/env python3
"""Independent construction checker. Numeric deviations are descriptive, never margins."""
import argparse
import base64
from collections import Counter
import gzip
import hashlib
import json
import math
from pathlib import Path
import statistics
import struct
import sys
import xml.etree.ElementTree as ET

def need(condition,reason):
 if not condition:raise ValueError(reason)
def rows(root,name):
 with gzip.open(root/(name+'.jsonl.gz'),'rt') as stream:
  for line in stream:yield json.loads(line)
def stamp(msg):
 h=msg.get('header') or (msg.get('pose') or [{}])[0].get('header')
 t=h['stamp'] if h else msg.get('sim',{})
 return int(t.get('sec',0))*1000000000+int(t.get('nsec',0))
def number(x):return float(x)
def classes(values):
 out=Counter()
 for x in values:
  x=float(x)
  out['NaN' if math.isnan(x) else 'positive_infinity' if x==math.inf else 'negative_infinity' if x==-math.inf else 'finite_minimum' if x==.1 else 'finite_maximum' if x==10 else 'finite_interior']+=1
 return out
def rotation(q,v):
 w,x,y,z=q;a,b,c=v
 return [(1-2*y*y-2*z*z)*a+(2*x*y-2*z*w)*b+(2*x*z+2*y*w)*c,(2*x*y+2*z*w)*a+(1-2*x*x-2*z*z)*b+(2*y*z-2*x*w)*c,(2*x*z-2*y*w)*a+(2*y*z+2*x*w)*b+(1-2*x*x-2*y*y)*c]
def slab(origin,direction,center,half):
 lo=-math.inf;hi=math.inf
 for o,d,c,h in zip(origin,direction,center,half):
  if abs(d)<1e-14:
   if not c-h<=o<=c+h:return math.inf
  else:
   a=(c-h-o)/d;b=(c+h-o)/d;lo=max(lo,min(a,b));hi=min(hi,max(a,b))
 return max(lo,0) if hi>=max(lo,0) else math.inf
def geometric_expected(origin,direction):
 # Independent analytic ray/box oracle, no engine-derived fit. Static accepted
 # common boxes, ground, ramp and collision obstacle; robot self returns excluded.
 hits=[]
 if direction[2]<0:hits.append(-origin[2]/direction[2])
 for i in range(5):
  for j in range(4):hits.append(slab(origin,direction,[-4+i,-2+j,.25],[.25]*3))
 hits.append(slab(origin,direction,[5,-8,.25],[.25]*3))
 angle=math.pi/18;co=math.cos(angle);si=math.sin(angle)
 def inv(v):return [co*v[0]-si*v[2],v[1],si*v[0]+co*v[2]]
 hits.append(slab(inv([origin[0]-5,origin[1]+5,origin[2]-.225]),inv(direction),[0,0,0],[1,.5,.05]))
 hit=min(x for x in hits if x>=0)
 return hit if .1<=hit<=10 else math.inf

def check(root):
 index=json.loads((root/'index.json').read_text())
 paths=[a['path'] for a in index['artifacts']]
 actual={p.relative_to(root).as_posix() for p in root.rglob('*') if p.is_file() and p!=root/'index.json'}
 need(len(set(paths))==len(paths) and set(paths)==actual,'artifact inventory incomplete or duplicated')
 for a in index['artifacts']:
  p=root/a['path'];need(p.is_file() and p.resolve().is_relative_to(root.resolve()),'artifact missing or unsafe path')
  need(p.stat().st_size==a['bytes'] and hashlib.sha256(p.read_bytes()).hexdigest()==a['sha256'],'artifact hash changed: '+a['path'])
 request=json.loads((root/'request.json').read_text());need(not request['aborted'],'aborted trial cannot establish construction readiness')
 need(json.loads((root/'capture-result.json').read_text())['status']=='completed','engine did not complete')
 variant=request['variant'];radius,track=(.1,.4) if variant=='W1' else (.15,.5)
 world=ET.parse(root/'world.sdf').getroot();need(world.attrib['version']=='1.9','not accepted SDF1.9');model=world.find("world/model[@name='robot']")
 effective=json.loads((root/'effective.json').read_text());need(effective['solver']=='dantzig' and effective['collision_detector']=='bullet' and effective['step_s']==.001 and effective['max_contacts']==20,'unfrozen effective physics')
 expected={'chassis':(4.45,[.04820833333333333,.10754166666666667,.12608333333333333]),'left':(.25,[.0006583333333333334,.00125,.0006583333333333334] if variant=='W1' else [.0014395833333333333,.0028125,.0014395833333333333]),'right':(.25,[.0006583333333333334,.00125,.0006583333333333334] if variant=='W1' else [.0014395833333333333,.0028125,.0014395833333333333]),'support':(.05,[.000032]*3)}
 for name,(mass,inertia) in expected.items():
  actual=effective['links'][name];need(actual['mass_kg']==mass,'wrong effective mass')
  need(all(math.isclose(a,b,rel_tol=1e-14,abs_tol=1e-16) for a,b in zip(actual['inertia_kg_m2'],inertia)),'wrong analytic inertia')
 expanded=ET.parse(root/'effective.sdf').getroot();need(expanded.attrib['version']=='1.10','unexpected parser expanded format');robot=expanded.find("world/model[@name='robot']")
 for name in ['planar','multi']:
  noise=robot.find("link[@name='chassis']/sensor[@name='%s']/lidar/noise"%name)
  need(noise is not None and noise.findtext('type')=='gaussian' and float(noise.findtext('stddev'))==.005,'lidar Gaussian noise not preserved by parser')
 frames={};last=None;n=0;commands=Counter();contacts=Counter();force_integral=[0.,0.,0.];max_depth=0;position_min=[math.inf]*3;position_max=[-math.inf]*3;stops=[];turn=[];forward=[]
 for row in rows(root,'truth'):
  n+=1;need(row['iteration']==n and row['sim_ns']==n*1000000 and row['dt_ns']==1000000,'missing truth samples or non-1ms step');need(row['frame']=='world' and row['units']=='m,s,rad,kg,N','inconsistent units or frame')
  t=row['sim_ns'];need(last is None or row['wall_monotonic_ns']>=last,'truth clock went backwards');last=row['wall_monotonic_ns']
  chassis=row['links']['chassis'];q=chassis['quaternion_wxyz'];pos=chassis['position_m']
  offsets={'imu':[0,0,0],'multi':[.1,0,.25],'planar':[0,0,.2] if variant=='W1' else [.05,0,.25]}
  for sensor,offset in offsets.items():
   expected_position=[a+b for a,b in zip(pos,rotation(q,offset))]
   need(all(math.isclose(a,b,abs_tol=1e-12) for a,b in zip(expected_position,row['sensors'][sensor]['position_m'])),'sensor frame composition disagrees')
   angle=math.pi/12 if variant=='W2' and sensor=='planar' else 0
   co=math.cos(angle/2);si=math.sin(angle/2);w,x,y,z=q
   expected_q=[w*co-z*si,x*co+y*si,y*co-x*si,z*co+w*si];actual_q=row['sensors'][sensor]['quaternion_wxyz']
   need(any(all(math.isclose(sign*a,b,abs_tol=1e-12) for a,b in zip(expected_q,actual_q)) for sign in [1,-1]),'sensor orientation composition disagrees')
  if t%100000000==0:frames[t]=row['sensors']
  cmd=row['command'];commands[(cmd['linear_m_s'],cmd['angular_rad_s'])]+=1
  vel=row['links']['chassis']['linear_velocity_m_s'];w=row['links']['chassis']['angular_velocity_rad_s'];pos=row['links']['chassis']['position_m']
  for k in range(3):position_min[k]=min(position_min[k],pos[k]);position_max[k]=max(position_max[k],pos[k])
  if request['case']=='motion':
   cycle=(t*1e-9)%20
   if 9<cycle<10 or 18<cycle<20:stops.append(math.sqrt(sum(v*v for v in vel)))
   if 2<cycle<7:forward.append(math.sqrt(sum(v*v for v in vel)))
   if 12<cycle<15:turn.append(w[2])
  for c in row['contacts']:
   contacts[c['collision1']+'|'+c['collision2']]+=1
   for p in c['points']:
    max_depth=max(max_depth,p.get('depth_m',0))
    for k,v in enumerate(p.get('force_N_raw',[0,0,0])):force_integral[k]+=v*.001
 need(n==request['planned_iterations'],'incomplete planned simulation window')
 if request['case']=='motion':need(set(commands)=={(.25,0),(0,.5),(0,0)},'motion script missing commanded segments')
 if request['case']=='ramp':need(any('ramp' in c for c in contacts),'ramp contact not observed')
 if request['case']=='collision':need(any('obstacle' in c for c in contacts),'obstacle contact not observed')
 if request['case']=='motion':need(not any('obstacle' in c or 'box_' in c or 'ramp' in c for c in contacts),'free motion became obstacle collision')
 rates={};histograms={};geometry={};scans={};cloud_layout=None;cloud_max=0;cloud_points=0
 for name,target in [('planar',10),('multi',10),('multi-points',10),('imu',200),('odom',50),('joint',50),('tf',50),('world-wheeled-clock',100),('contact-chassis',50),('contact-left',50),('contact-right',50),('contact-support',50)]:
  stamps=[];seq=0;hist=Counter();residual=[];geometry_pairs=0;classpairs=Counter();startup=0
  for row in rows(root,name):
   seq+=1;need(row['sequence']==seq,'message receipt sequence missing');m=row['message'];t=stamp(m);stamps.append(t)
   if name in ['planar','multi']:
    count=720 if name=='planar' else 11520;need(m['count']==720 and m['vertical_count']==(1 if name=='planar' else 16) and len(m['ranges'])==count and len(m['intensities'])==count,'incomplete sensor array')
    need(m['frame']==name and m['range_min']==.1 and m['range_max']==10,'wrong scan frame/range units');hist.update(classes(m['ranges']))
    need(all(not isinstance(v,(int,float)) or .1<=v<=10 for v in m['ranges']),'out-of-range finite scan sample')
    if name=='multi':scans[t]=m['ranges']
    # Preregistered descriptive analytic checkpoints at1,4,9,15,19s each cycle.
    # All raw samples remain retained; no calibrated geometric pass is asserted.
    if t in frames and round(t*1e-9,7)%20 in [1,4,9,15,19]:
     sensor=frames[t][name];origin=sensor['position_m'];q=sensor['quaternion_wxyz'];layers=1 if name=='planar' else 16
     for j in range(layers):
      el=0 if layers==1 else -math.pi/12+j*math.pi/90
      for i in range(720):
       az=-math.pi+i*2*math.pi/719;d=rotation(q,[math.cos(el)*math.cos(az),math.cos(el)*math.sin(az),math.sin(el)])
       expected_range=geometric_expected(origin,d);observed=float(m['ranges'][j*720+i]);geometry_pairs+=1
       classpairs[str(math.isfinite(expected_range))+'/'+str(math.isfinite(observed))]+=1
       if math.isfinite(expected_range) and math.isfinite(observed):residual.append(observed-expected_range)
   elif name=='multi-points':
    layout={k:m[k] for k in ['field','height','width','point_step','row_step','is_bigendian']}
    need(m['height']==16 and m['width']==720 and m['point_step']==32 and m['row_step']==23040 and not m['is_bigendian'],'incomplete cloud layout')
    need([(f['name'],f['offset'],f['datatype'],f['count']) for f in m['field']]==[('x',0,'FLOAT32',1),('y',4,'FLOAT32',1),('z',8,'FLOAT32',1),('intensity',16,'FLOAT32',1),('ring',24,'UINT16',1)],'wrong cloud fields')
    need(t in scans,'cloud has no corresponding native scan');raw=base64.b64decode(m['data']);need(len(raw)==368640,'incomplete cloud bytes');cloud_layout=layout
    for k in range(11520):
     x,y,z=struct.unpack_from('<fff',raw,k*32);ring=struct.unpack_from('<H',raw,k*32+24)[0];need(ring==k//720,'cloud ring ordering invalid')
     measured=float(scans[t][k]);norm=math.sqrt(x*x+y*y+z*z)
     if math.isfinite(measured):need(math.isfinite(norm),'finite scan produced nonfinite cloud');cloud_max=max(cloud_max,abs(norm-measured))
     else:need(not math.isfinite(norm),'nonfinite scan produced finite cloud')
     cloud_points+=1
   elif name=='imu':
    need(m['entity_name']=='robot::chassis::imu','IMU frame changed')
    need(m['angular_velocity_covariance']['data']==[1e-6,0,0,0,1e-6,0,0,0,1e-6] and m['linear_acceleration_covariance']['data']==[.0004,0,0,0,.0004,0,0,0,.0004],'wrong IMU noise covariance')
  if name.startswith('contact-') and seq==0:
   link=name.removeprefix('contact-');need(not any(('::'+link+'::') in pair for pair in contacts),'native contact stream absent despite truth contacts: '+name)
   rates[name]={'received':0,'native_behavior':'event-driven nonempty only; empty contact history retained in every truth row','ros_output_target_hz':target};continue
  need(seq>0,'missing native channel '+name)
  unique=sorted(set(t for t in stamps if t>0));intervals=[b-a for a,b in zip(unique,unique[1:])]
  need(unique,'no positive native timestamps '+name)
  if not name.startswith('contact-'):need(unique[-1]>=request['planned_iterations']*1000000-100000000,'channel stopped early '+name)
  if not name.startswith('contact-'):
   native_period={'planar':100000000,'multi':100000000,'multi-points':100000000,'imu':5000000,'odom':20000000,'joint':20000000,'tf':20000000,'world-wheeled-clock':1000000}[name]
   expected_stamps=set(range(native_period,request['planned_iterations']*1000000+1,native_period))
   if name=='imu':expected_stamps.add(1000000) # observed/documented first-step startup sample
   need(set(unique)==expected_stamps,'native cadence incomplete: '+name)
  rates[name]={'received':seq,'unique_positive_stamps':len(unique),'zero_stamp_messages':sum(t==0 for t in stamps),'duplicates':len(stamps)-len(set(stamps)),'first_positive_ns':unique[0],'last_ns':unique[-1],'mean_hz':(len(unique)-1)*1e9/(unique[-1]-unique[0]) if len(unique)>1 else None,'min_interval_ns':min(intervals) if intervals else None,'max_interval_ns':max(intervals) if intervals else None,'ros_output_target_hz':target,'native_rate_is_not_target':True}
  if hist:histograms[name]={k:hist[k] for k in ['finite_interior','finite_minimum','finite_maximum','positive_infinity','negative_infinity','NaN']}
  if geometry_pairs:geometry[name]={'compared_rays':geometry_pairs,'finite_class_pairs_expected_observed':dict(classpairs),'finite_residual_count':len(residual),'finite_residual_mean_m':statistics.mean(residual) if residual else None,'finite_residual_abs_max_m':max(map(abs,residual)) if residual else None,'claim':'descriptive; self hits and renderer clipping differ from static analytic scene, no tolerance or equivalence pass'}
 return {'construction':'verified_discrete_capture','gate_result':'blocked','scope':'reference construction only, no native candidate fidelity/performance/calibrated tolerance','variant':variant,'case':request['case'],'truth_samples':n,'effective':effective,'native_rates':rates,'range_classes':histograms,'cloud_layout':cloud_layout,'cloud_points_checked':cloud_points,'cloud_radius_discrepancy_max_m':cloud_max,'geometry_oracle':geometry,'motion':{'commands':{str(k):v for k,v in commands.items()},'position_min_m':position_min,'position_max_m':position_max,'forward_speed_mean_m_s':statistics.mean(forward) if forward else None,'stop_speed_mean_m_s':statistics.mean(stops) if stops else None,'turn_yaw_rate_mean_rad_s':statistics.mean(turn) if turn else None},'contact':{'pairs':dict(contacts),'maximum_depth_m':max_depth,'sum_reported_force_dt_N_s':force_integral,'note':'sum includes duplicated per-link reports; not net robot impulse or direct solver impulse'}}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('attempt',type=Path);a=p.parse_args()
 try:r=check(a.attempt);code=0
 except Exception as e:r={'construction':'blocked','gate_result':'blocked','reason':str(e)};code=1
 print(json.dumps(r,indent=2,allow_nan=False));sys.exit(code)
