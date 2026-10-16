#!/usr/bin/env python3
"""Package-specific construction checking; scientific claims remain blocked."""
import sys
sys.dont_write_bytecode=True
import argparse
import json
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
  cost=load(root/'collector-cost.json');need(bool(cost.get('streams')),'collector CPU observations missing')
  for name,row in cost['streams'].items():need(integer(row.get('count')) and row['count']>0 and integer(row.get('cpu_ns')) and row['cpu_ns']>0,'collector CPU unavailable: '+name)
  result['processing']={'engine_process_cpu_delta_ns':data['engine_end_cpu_ns']-data['engine_start_cpu_ns'],'simulation_interval_ns':data['last_sim_ns']-data['first_sim_ns'],'wall_interval_ns':data['last_wall_ns']-data['first_wall_ns'],'observer':data,'collector':cost,'scope':'instrumented CPU observations; overlapping categories are not additive; no performance acceptance'}
 if family in ('perception','resource'):
  cameras=load(root/'render-cameras.json');rows=[json.loads(x) for x in (root/'camera-targets.jsonl').read_text().splitlines()]
  need(bool(cameras.get('cameras')) and bool(cameras.get('backend_fsaa_choices')),'native cameras/backend unavailable')
  targets={}
  for camera in cameras['cameras']:
   name=camera['name'];own=[r for r in rows if r.get('camera')==name]
   need(bool(own),'camera-bound target unavailable: '+name)
   for row in own:
    need(row.get('resident') is True and row.get('viewport_present') is True and row.get('target_present') is True,'resident camera target unavailable')
    need(row.get('width')==camera['width'] and row.get('height')==camera['height'],'camera target dimensions differ')
    need(integer(row.get('actual_color_samples')) and row['actual_color_samples']>=1,'effective camera samples unavailable')
   targets[name]=own
  result['render']={'cameras':cameras,'camera_bound_targets':targets,'scope':'resident camera render-pass observations; output/scene stages remain distinct, not image frame counts'}
 return result

def main():
 p=argparse.ArgumentParser(description=__doc__);s=p.add_subparsers(dest='command',required=True)
 o=s.add_parser('observations');o.add_argument('root',type=Path);o.add_argument('--family',choices=['wheeled','mechanism','perception','resource'],required=True)
 a=p.parse_args()
 try:print(json.dumps(observations(a.root,a.family),indent=2));return 0
 except (ValueError,KeyError,OSError,TypeError) as e:print(json.dumps({'construction':'invalid','scientific_claim':'blocked','error':str(e)}));return 1
if __name__=='__main__':sys.exit(main())
