"""Accepted construction inventory and independent workload checks, before hashing."""
from pathlib import Path
import math
import json
import hashlib
import struct
import subprocess
import sys
import xml.etree.ElementTree as ET
FAMILIES=('wheeled','mechanism','perception','resources')

def need(ok,message):
 if not ok:raise ValueError(message)
def required():
 result={}
 result['wheeled']=['LICENSE','engine-contract.json','hashes.json']+[f'W{i}.json' for i in (1,2)]+[f'W{i}-{c}.sdf' for i in (1,2) for c in ('motion','ramp','collision')]
 result['mechanism']=['LICENSE','engine-contract.json','hashes.json']+[f'J{i}.json' for i in (1,2)]+[f'J{i}-{c}.sdf' for i in (1,2) for c in ('motion','stop','limits','pendulum','freefall')]
 result['perception']=['LICENSE','engine-contract.json','assets.json']+[f'P{i}-{c}.{ext}' for i in (1,2) for c in ('noise','deterministic') for ext in ('json','sdf')]
 result['resources']=['README.md']+['project/'+name for name in ('LICENSE','PROVENANCE.md','assets.json','macros.xacro','meshes/panel.mtl','meshes/panel.obj','meshes/panel.stl','package.sdf','profile.json','relative.sdf','robot.urdf.xacro','spawn.sdf','textures/checker.png')]
 return result

def number(node,path,value):
 text=node.findtext(path);need(text is not None,'mandatory field missing: '+path)
 need(math.isclose(float(text),value,rel_tol=1e-13,abs_tol=1e-15),'mandatory setting differs: '+path+' expected '+str(value))
def vector(node,path,value):
 text=node.findtext(path);need(text is not None,'mandatory vector missing: '+path)
 actual=[float(x) for x in text.split()];need(len(actual)==len(value) and all(math.isclose(x,y,rel_tol=1e-13,abs_tol=1e-15) for x,y in zip(actual,value)),'mandatory vector differs: '+path)

def source_fields(node,path=''):
 """Full source settings, including typed-element identities; never infer defaults."""
 result=[]
 here=path+'/'+node.tag+('[@name='+node.attrib['name']+']' if 'name' in node.attrib else '')
 if node.attrib or (node.text and node.text.strip()):result.append({'path':here,'attributes':node.attrib,'text':(node.text or '').strip()})
 for child in node:result.extend(source_fields(child,here))
 return result

def validate(repo):
 base=repo/'fixtures/reference';records={};plugins=set()
 for family,names in required().items():
  folder=base/family;actual={p.relative_to(folder).as_posix() for p in folder.rglob('*') if p.is_file()}
  need(actual==set(names),family+' mandatory inventory differs: '+str(sorted(set(names)^actual)))
  need(not any(p.is_symlink() for p in folder.rglob('*')),'symlink in construction inputs')
  for name in names:
   if not name.endswith('.sdf') or name.endswith('spawn.sdf'):continue
   doc=ET.parse(folder/name).getroot();world=doc.find('world');need(doc.attrib.get('version')=='1.9' and world is not None,'accepted SDF1.9 world missing')
   vector(world,'gravity',[0,0,-9.8]);number(world,'physics/max_step_size',.001);number(world,'physics/real_time_factor',1);number(world,'physics/max_contacts',20)
   need(world.findtext('physics/dart/solver/solver_type')=='dantzig','primary DART solver differs');need(world.findtext('physics/dart/collision_detector')=='bullet','DART detector differs')
   boxes=[m for m in world.findall('model') if m.attrib['name'].startswith(('box_','common_box_'))];need(len(boxes)==20,'common twenty boxes missing')
   for box in boxes:vector(box,'link/collision/geometry/box/size',[.5,.5,.5]);need(box.findtext('static')=='true','common box not static')
   need(world.findtext('scene/shadows')=='true' and len(world.findall("light[@type='directional']"))==1,'common render scene missing')
   for plugin in world.findall('.//plugin'):
    if plugin.attrib.get('name','').startswith('gz::sim::systems::'):plugins.add(plugin.attrib['name'].split('::')[-1])
   if family=='wheeled':
    model=world.find("model[@name='robot']");need(model is not None,'wheeled robot missing');links={x.attrib['name']:x for x in model.findall('link')}
    need(math.isclose(sum(float(x.findtext('inertial/mass')) for x in links.values()),5,abs_tol=1e-14),'wheeled dynamic mass differs')
    variant=name[:2];radius,track=(.1,.4) if variant=='W1' else (.15,.5)
    for side in ('left','right'):number(links[side],'collision/geometry/cylinder/radius',radius);number(links[side],'inertial/mass',.25)
    need(math.isclose(float(links['left'].findtext('pose').split()[1])-float(links['right'].findtext('pose').split()[1]),track),'wheel track differs')
    for sensor in links['chassis'].findall('sensor'):
     if sensor.attrib['name'] in ('planar','multi'):
      number(sensor,'lidar/scan/horizontal/samples',720);number(sensor,'lidar/scan/vertical/samples',1 if sensor.attrib['name']=='planar' else 16);number(sensor,'update_rate',10);number(sensor,'lidar/range/min',.1);number(sensor,'lidar/range/max',10);number(sensor,'lidar/noise/stddev',.005)
     elif sensor.attrib['name']=='imu':number(sensor,'update_rate',200)
   elif family=='mechanism':
    model=world.find("model[@name='mechanism']")
    if 'freefall' in name:
     cube=world.find("model[@name='cube']");need(cube is not None,'freefall cube missing');number(cube,'link/inertial/mass',1);vector(cube,'link/collision/geometry/box/size',[.4,.4,.4])
     records[family+'/'+name]={'source_fields':source_fields(doc)};continue
    need(model is not None,'mechanism missing')
    for joint in model.findall('joint'):
     if joint.attrib['type'] in ('revolute','prismatic'):
      rev=joint.attrib['type']=='revolute';number(joint,'axis/limit/lower',-1.57 if rev else 0);number(joint,'axis/limit/upper',1.57 if rev else .2);number(joint,'axis/limit/effort',5 if rev else 10);number(joint,'axis/dynamics/damping',.1 if rev else 1);number(joint,'axis/dynamics/friction',.05 if rev else .1)
    controllers=[x for x in model.findall('plugin') if x.attrib['name']=='gz::sim::systems::JointController']
    passive='pendulum' in name or 'freefall' in name
    need(len(controllers)==(0 if passive else 3),'controller actuation mode differs')
    for controller in controllers:
     need(controller.findtext('use_force_commands')=='true','effort-bounded force velocity mode missing')
     for field in ('p_gain','i_gain','d_gain','i_max','i_min','cmd_max','cmd_min','cmd_offset','initial_velocity'):need(controller.find(field) is not None,'mandatory controller field absent: '+field)
   else:
    cameras=world.findall('.//sensor/camera');need(len(cameras)==2,'two rendering sensors required')
    width,height=(320,240) if name.startswith('P2') else (640,480)
    for camera in cameras:
     number(camera,'image/width',width);number(camera,'image/height',height);number(camera,'horizontal_fov',math.pi/3);number(camera,'clip/near',.1);number(camera,'clip/far',10)
    for sensor in world.findall('.//sensor'):
     if sensor.find('camera') is not None:number(sensor,'update_rate',15)
   records[family+'/'+name]={'source_fields':source_fields(doc),'static_inertial_omissions':[m.attrib['name']+'/'+l.attrib['name'] for m in world.findall('.//model') if m.findtext('static')=='true' for l in m.findall('link') if l.find('inertial') is None]}
 required_plugins={'Physics','UserCommands','SceneBroadcaster','Sensors','Imu','Contact','DiffDrive','JointStatePublisher','JointController'}
 need(plugins==required_plugins,'required native system set differs')
 project=base/'resources/project'
 with (project/'meshes/panel.stl').open('rb') as f:f.seek(80);need(struct.unpack('<I',f.read(4))[0]==100000,'STL must contain100000 triangles')
 need((project/'meshes/panel.stl').stat().st_size==84+50*100000,'STL actual bytes differ')
 obj=(project/'meshes/panel.obj').read_text();need(sum(x.startswith('f ') for x in obj.splitlines())==100000 and '\nvn ' in obj and '\nvt ' in obj,'OBJ triangles/normals/UV missing')
 png=(project/'textures/checker.png').read_bytes();need(struct.unpack('>II',png[16:24])==(2048,2048),'texture must be2048x2048')
 need('map_Kd ../textures/checker.png' in (project/'meshes/panel.mtl').read_text(),'diffuse texture link missing')
 defaults=json.loads((Path(__file__).parent/'accepted-defaults.json').read_text())['files']
 actual_defaults={p.relative_to(base/'construction').as_posix() for p in (base/'construction').rglob('*') if p.is_file()}
 need(actual_defaults==set(defaults),'effective settings/source inventory incomplete')
 for relative,sha in defaults.items():need(hashlib.sha256((base/'construction'/relative).read_bytes()).hexdigest()==sha,'frozen effective defaults differ: '+relative)
 pins=json.loads((Path(__file__).parent/'accepted-assets.json').read_text())['files']
 for relative,sha in pins.items():
  need(hashlib.sha256((base/relative).read_bytes()).hexdigest()==sha,'reviewed mandatory asset/settings bytes differ: '+relative)
 return {'construction_inputs':'valid','profiles':['W1','W2','J1','J2','P1','P2'],'fixture_files':sum(len(x) for x in required().values()),'systems':sorted(plugins),'settings':records,'scientific_claim':'blocked'}
