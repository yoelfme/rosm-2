#!/usr/bin/env python3
"""Package-specific construction checking; scientific claims remain blocked."""
import sys
sys.dont_write_bytecode=True
import argparse
import json
import gzip
import xml.etree.ElementTree as ET
from pathlib import Path

def load(path):return json.loads(path.read_text())
def need(condition,message):
 if not condition:raise ValueError(message)
def integer(v):return type(v) is int and v>=0

def observations(root,family):
 result={'scientific_claim':'blocked'}
 if family in ('wheeled','perception'):
  data=load(root/'observer-cost.json')
  for key in ('samples','postupdate_callback_cpu_ns','engine_start_cpu_ns','engine_end_cpu_ns','first_sim_ns','last_sim_ns','first_wall_ns','last_wall_ns'):
   need(integer(data.get(key)),'CPU observation unavailable: '+key)
  need(data['samples']>1 and data['postupdate_callback_cpu_ns']>0,'empty observer CPU observation')
  for start,end in [('engine_start_cpu_ns','engine_end_cpu_ns'),('first_sim_ns','last_sim_ns'),('first_wall_ns','last_wall_ns')]:need(data[end]>data[start],'invalid processing observation window')
  req=load(root/'request.json');expected=60000 if family=='wheeled' else 6000
  need(req.get('planned_iterations')==expected and req.get('iterations')==expected and req.get('aborted') is False,'required complete construction window missing')
  with gzip.open(root/'truth.jsonl.gz','rt') as stream:
   truth_count=0;first=None;last=None;contact_links=set()
   for line in stream:
    row=json.loads(line);first=first or row;last=row;truth_count+=1
    if family=='wheeled':
     for contact in row['contacts']:contact_links.add(contact['link'])
  need(data['samples']==truth_count==expected and data['first_sim_ns']==first['sim_ns'] and data['last_sim_ns']==last['sim_ns'],'CPU window/count differs from raw truth')
  need('between first/last active PostUpdate starts' in data.get('clock','') and 'callback sum includes the final callback' in data['clock'] and 'no exclusive attribution' in data.get('scope',''),'observer window declaration differs')
  counts=load(root/'counts.json')
  cost=load(root/'collector-cost.json');need(bool(cost.get('streams')),'collector CPU observations missing')
  need(cost.get('clock')=='Linux thread CPU via time.thread_time_ns; callback body including serialization/compression' and cost.get('scope')=='cloud-conversion-publication is nested in native-clock; categories cannot be added as exclusive CPU cost; collector windows include startup/paused callbacks and late drain when received; final stream close excluded; per-stream first/last callback wall stamps identify actual windows','collector window declaration differs')
  mapping={k:k for k in ['/planar','/multi','/multi/points','/imu','/odom','/joint','/tf','/world/wheeled/clock','/contact/chassis','/contact/left','/contact/right','/contact/support']}
  if family=='perception':mapping={'rgb':'rgb','depth':'depth','rgb-info':'rgb-info','depth-info':'depth-info','native-clock':'native-clock','cloud-received':'cloud_received','tf-received':'tf_received','ros-clock':'ros_clock_received','cloud-published':'cloud-conversion-publication'}
  need(set(counts)==set(mapping),'required collector count inventory differs')
  mandatory=['/planar','/multi','/multi/points','/imu','/odom','/joint','/tf','/world/wheeled/clock'] if family=='wheeled' else list(mapping)
  for key in mandatory:need(type(counts.get(key)) is int and counts[key]>0,'required producer callback absent: '+key)
  expected_streams={mapping[k] for k in mapping if counts[k]>0}
  need(set(cost['streams'])==expected_streams,'collector stream inventory differs from observed counts')
  for key,name in mapping.items():
   if counts[key]:need(cost['streams'][name]['count']==counts[key],'collector count differs: '+key)
  result['no_event_streams']=[key for key,n in counts.items() if n==0]
  for key in result['no_event_streams']:need(family=='wheeled' and key.startswith('/contact/') and key.rsplit('/',1)[-1] not in contact_links,'zero callback stream has native truth events: '+key)

  for name,row in cost['streams'].items():
   need(integer(row.get('count')) and row['count']>0 and integer(row.get('cpu_ns')) and row['cpu_ns']>0,'collector CPU unavailable: '+name)
   need(integer(row.get('first_callback_wall_ns')) and integer(row.get('last_callback_wall_ns')) and row['last_callback_wall_ns']>row['first_callback_wall_ns'],'collector callback window unavailable: '+name)
  if family=='perception':
   outer=cost['streams']['native-clock'];inner=cost['streams']['cloud-conversion-publication']
   need(outer['first_callback_wall_ns']<=inner['first_callback_wall_ns']<inner['last_callback_wall_ns']<=outer['last_callback_wall_ns'],'nested collector windows differ')
  result['processing']={'engine_process_cpu_delta_ns':data['engine_end_cpu_ns']-data['engine_start_cpu_ns'],'simulation_interval_ns':data['last_sim_ns']-data['first_sim_ns'],'wall_interval_ns':data['last_wall_ns']-data['first_wall_ns'],'observer':data,'collector':cost,'scope':'instrumented CPU observations; overlapping categories are not additive; no performance acceptance'}
 if family in ('perception','resource'):
  cameras=load(root/'render-cameras.json');rows=[json.loads(x) for x in (root/'camera-targets.jsonl').read_text().splitlines()]
  need(bool(cameras.get('cameras')) and bool(cameras.get('backend_fsaa_choices')),'native cameras/backend unavailable')
  if family=='perception':
   profile=load(root/'profile.json');width,height=(640,480) if profile['variant']=='P1' else (320,240)
   expected={'sensor_rig::camera_body::rgb':(width,height,4),'sensor_rig::camera_body::depth':(width,height,2)}
  else:expected={'camera_obj::body::camera':(640,480,4),'camera_stl::body::camera':(640,480,4)}
  need({x['name'] for x in cameras['cameras']}==set(expected),'required native camera inventory differs')
  snapshots=[load(root/('target-readback-'+str(i)+'.json')) for i in (2,4,8)]
  need(all(x.get('textures') for x in snapshots),'bounded texture inventory missing')
  targets={}
  for camera in cameras['cameras']:
   name=camera['name'];width,height,requested=expected[name]
   need((camera['width'],camera['height'],camera['camera_requested_aa'])==(width,height,requested),'accepted camera dimensions/request differ')
   own=[r for r in rows if r.get('camera')==camera['ogre_camera_name']]

   need(bool(own),'camera-bound target unavailable: '+name)
   for row in own:
    need(row.get('resident') is True and row.get('viewport_present') is True and row.get('target_present') is True,'resident camera target unavailable')
    need(row.get('width')==camera['width'] and row.get('height')==camera['height'],'camera target dimensions differ')
    need(integer(row.get('actual_color_samples')) and row['actual_color_samples']>=1,'effective camera samples unavailable')
   depth=name.endswith('::depth')
   scene=[r for r in own if ('D32_FLOAT' in r.get('pixel_format',''))] if depth else [r for r in own if r.get('actual_color_samples')==4 and 'RGBA8_UNORM_SRGB' in r.get('pixel_format','')]
   need(bool(scene) and all(r['actual_color_samples']==(1 if depth else 4) for r in scene),'camera scene-target stage unavailable: '+name)
   resolved=[r for r in own if r.get('actual_color_samples')==1 and 'RGBA8_UNORM_SRGB' in r.get('pixel_format','')]
   packed=[t for snapshot in snapshots for t in snapshot['textures'] if 'RGBA32_UINT' in t.get('pixel_format','') and t.get('resident') is True and t.get('actual_color_samples')==1 and t.get('width')==width and t.get('height')==height]
   if depth:need(bool(packed),'depth packed-output inventory unavailable')
   else:need(bool(resolved),'camera resolved-output stage unavailable: '+name)
   targets[name]={'scene':scene,'resolved_output':resolved if not depth else {'status':'unavailable as a camera callback; packed output separately inventoried'},'packed_output_inventory':packed if depth else [],'packed_output_binding':'format/dimensions in bounded native texture inventories; not a camera callback' if depth else 'not applicable','all_observed_passes':own}

  result['render']={'cameras':cameras,'camera_bound_targets':targets,'scope':'resident camera render-pass observations; output/scene stages remain distinct, not image frame counts'}
 return result

def main():
 p=argparse.ArgumentParser(description=__doc__);s=p.add_subparsers(dest='command',required=True)
 o=s.add_parser('observations');o.add_argument('root',type=Path);o.add_argument('--family',choices=['wheeled','mechanism','perception','resource'],required=True)
 i=s.add_parser("inputs");i.add_argument("root",type=Path)
 v=s.add_parser('package');v.add_argument('root',type=Path);v.add_argument('--captures',type=Path,required=True);v.add_argument('--archives',type=Path,required=True)
 a=p.parse_args()
 try:
  if a.command=="inputs":
   from inputs import validate
   result=validate(a.root)
  elif a.command=='package':
   from package import verify
   result=verify(a.root,a.captures,load(a.archives))
  else:result=observations(a.root,a.family)
  print(json.dumps(result,indent=2));return 0
 except (ValueError,KeyError,OSError,TypeError) as e:print(json.dumps({'construction':'invalid','scientific_claim':'blocked','error':str(e)}));return 1
if __name__=='__main__':sys.exit(main())
