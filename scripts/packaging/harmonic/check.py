#!/usr/bin/env python3
"""Verify actual native relocation observations, not reported command success."""
import argparse
import csv
import json
import math
from pathlib import Path
import re

p=argparse.ArgumentParser();p.add_argument('--state',required=True,type=Path);a=p.parse_args()
rows=list(csv.reader((a.state/'samples/samples.csv').open()))
by={kind:[row for row in rows if row[0]==kind] for kind in ['clock','pose','rgb','depth']}
checks={}
checks['native_clock_advances']=len(by['clock'])>=20 and float(by['clock'][-1][1])-float(by['clock'][0][1])>=1
z=[float(row[2]) for row in by['pose']];checks['real_body_falls']=len(z)>=10 and max(z)>1.5 and min(z)<.5
checks['full_rgb_messages']=len(by['rgb'])>=5 and all(row[2:4]==['640','480'] and row[5]=='1' for row in by['rgb'])
checks['declared_texture_observed']=any(int(row[6])>100 and int(row[7])>100 and int(row[8])<100 for row in by['rgb'])
checks['full_depth_messages']=len(by['depth'])>=5 and all(row[2:4]==['640','480'] and row[5]=='1' and math.isfinite(float(row[6])) and 2<float(row[6])<3.5 for row in by['depth'])
launch=json.loads((a.state/'launch.json').read_text());checks['clean_native_exit']=launch.get('server_exit')==0 and launch.get('observer_exit')==0 and 'failure' not in launch
server=(a.state/'server.stdout').read_text(errors='replace')+(a.state/'server.stderr').read_text(errors='replace')
ogre=a.state/'home/.gz/rendering/ogre2.log';ogre_text=ogre.read_text(errors='replace') if ogre.exists() else ''
checks['dart_backend_loaded']='dartsim' in server.lower()
checks['metal_renderer_used']='Metal: Requested' in ogre_text and 'selected "Apple ' in ogre_text
checks['owned_renderer_log']=ogre.is_file()
checks['selected_shader_resources']=str(Path(launch['payload'])/'share/gz/gz-rendering8/ogre2/media') in ogre_text and 'compiled successfully' in ogre_text
checks['selected_model_resource']=str(Path(launch['payload'])/'share/rosm-harmonic/fixture/models/relocation_target/materials/') in ogre_text
prefix=Path(launch['payload']).resolve(); images=[]
for name in ['server.stderr','observer.stderr']:
 for line in (a.state/name).read_text(errors='replace').splitlines():
  if line.startswith('dyld[') and '> ' in line:images.append(line.split('> ',1)[1].strip())
# dyld's format may vary; retain every original line and require selected native
# images be observable rather than treating an empty parser as evidence.
checks['loader_capture_present']=len(images)>30
outside=[v for v in images if not v.startswith((str(prefix)+'/', '/System/Library/', '/usr/lib/'))]
checks['loaded_images_selected_or_os']=not outside
checks['required_plugins_observed']=all(any(fragment in image for image in images) for fragment in ['dartsim','gz-sim8-physics-system','gz-sim8-sensors-system','gz-rendering8-ogre2','RenderSystem_Metal'])
checks['no_ros_libraries']=not any(re.search(r'/(?:lib)?(?:rcl|rmw|rosidl)',image) for image in images)
result={'result':'pass' if all(checks.values()) else 'fail','scope':'native relocation only; no fidelity/performance/release-gate claim','checks':checks,'counts':{k:len(v) for k,v in by.items()},'outside_images':outside,'loaded_images':sorted(set(images)),'pose_z_range':[min(z),max(z)] if z else None}
(a.state/'analysis.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({k:v for k,v in result.items() if k!='loaded_images'},indent=2));raise SystemExit(0 if result['result']=='pass' else 1)
