#!/usr/bin/env python3
"""Pinned upstream parser/loader/render/lifecycle probes with retained failure evidence."""
import gzip
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import threading
import time
from google.protobuf.json_format import MessageToDict
from google.protobuf.text_format import Parse
from gz.msgs10.image_pb2 import Image
from gz.msgs10.stringmsg_pb2 import StringMsg
from gz.transport13 import Node
ROOT=Path('/evidence');os.chdir(ROOT)
def save(name,value):(ROOT/name).write_text(json.dumps(value,indent=2,allow_nan=False)+'\n')
commands=[];exits=[]
def run(argv,name,required=True,timeout=120):
 commands.append({'argv':argv,'started_monotonic_ns':time.monotonic_ns()});save('commands.json',commands)
 with (ROOT/name).open('wb') as f:r=subprocess.run(argv,stdout=f,stderr=subprocess.STDOUT,timeout=timeout)
 exits.append({'argv':argv,'exit':r.returncode,'finished_monotonic_ns':time.monotonic_ns()});save('exits.json',exits)
 if required:r.check_returncode()
 return r.returncode

def hashes(paths):return {str(p):hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(set(paths)) if p.is_file()}
try:
 req=json.loads((ROOT/'request.json').read_text());case=req['case'];root=Path(req['relocated_project_path']);root.parent.mkdir(parents=True)
 before=hashes(list((ROOT/'original-project').rglob('*')));shutil.move(str(ROOT/'original-project'),str(root))
 os.environ['GZ_SIM_RESOURCE_PATH']=str(root.parent);os.environ['ROS_PACKAGE_PATH']=str(root.parent);os.environ.pop('GZ_MESH_FORCE_ASSIMP',None)
 save('relocation.json',{'original_root_exists':(ROOT/'original-project').exists(),'host_original_root_visible':Path(req['host_original_path']).exists(),'mountinfo':Path('/proc/self/mountinfo').read_text(),'source_hashes_before_move':before,'relocated_hashes':hashes(list(root.rglob('*'))),'resource_paths':{k:os.environ.get(k) for k in ['GZ_SIM_RESOURCE_PATH','ROS_PACKAGE_PATH','GZ_MESH_FORCE_ASSIMP']}})
 if (ROOT/'original-project').exists() or Path(req['host_original_path']).exists():raise RuntimeError('original project root still accessible')
 save('environment.json',{'environment':{k:v for k,v in os.environ.items() if k.startswith(('GZ_','ROS_','LIBGL_','GALLIUM_','PATH','LD_LIBRARY_PATH','CMAKE_'))},'clock':'Linux monotonic for receipt; native image header/ECM simulation time distinct'})
 run(['dpkg-query','-W','-f=${Package}\t${Version}\t${Architecture}\n'],'packages.lock.tsv')
 run(['cmake','-S','/source','-B','/tmp/resource-build','-DCMAKE_BUILD_TYPE=Release'],'configure.log')
 run(['cmake','--build','/tmp/resource-build','--parallel','2'],'build.log')
 shutil.copyfile('/tmp/resource-build/libresource-observer.so',ROOT/'observer.so');shutil.copy2('/tmp/resource-build/mesh-inspect',ROOT/'mesh-inspect')
 original=[]
 for base in ['/opt/ros/jazzy/opt/gz_common_vendor','/opt/ros/jazzy/opt/sdformat_vendor','/opt/ros/jazzy/opt/gz_sim_vendor','/opt/ros/jazzy/lib/python3.12/site-packages/xacro']:
  original.extend(p for p in Path(base).rglob('*') if p.is_file() and (p.suffix in ['.hh','.so','.py'] or '.so.' in p.name))
 original.extend(Path('/opt/ros/jazzy/bin')/name for name in ['xacro','check_urdf'])
 save('parser-loader-source-identities.json',hashes(original))
 save('image-schema.json',{'full_name':Image.DESCRIPTOR.full_name,'descriptor_sha256':hashlib.sha256(Image.DESCRIPTOR.file.serialized_pb).hexdigest(),'fields':[{'name':f.name,'number':f.number,'protobuf_type':f.type} for f in Image.DESCRIPTOR.fields],'pixel_format_rgb_int8':3,'framing':'Each full serialized Image is preceded by its uint32 little-endian length; the stream is losslessly gzip-compressed.'})
 expansion=[]
 for mode,prefix in [('relative',''),('package','package://resource_fixture/')]:
  dest=root/('expanded-'+mode+'.urdf')
  run(['xacro',str(root/'robot.urdf.xacro'),'prefix:='+prefix,'spacing:=0.4','-o',str(dest)],'xacro-'+mode+'.log')
  run(['check_urdf',str(dest)],'check-urdf-'+mode+'.log')
  run(['gz','sdf','-p',str(dest)],'converted-'+mode+'.sdf')
  run(['python3','/source/check.py','urdf',str(dest)],'urdf-contract-'+mode+'.json')
  expansion.append({'mode':mode,'path':str(dest),'sha256':hashlib.sha256(dest.read_bytes()).hexdigest()})
 save('expansions.json',expansion)
 if case=='missing-mesh':(root/'meshes/panel.obj').unlink()
 elif case=='broken-material':(root/'meshes/panel.mtl').unlink()
 elif case=='missing-texture':(root/'textures/checker.png').unlink()
 elif case=='unsupported-joint':
  path=root/'expanded-relative.urdf';path.write_text(path.read_text().replace('name="prismatic" type="prismatic"','name="prismatic" type="planar"'))
  run(['check_urdf',str(path)],'unsupported-check-urdf.log',False)
  run(['gz','sdf','-p',str(path)],'unsupported-converted.sdf',False)
  code=run(['python3','/source/check.py','urdf',str(path)],'unsupported-contract.json',False)
  if code!=1:raise RuntimeError('unsupported joint was not rejected by declared subset validator')
  save('result.json',{'status':'completed-negative-control','case':case,'actionable_failure':json.loads((ROOT/'unsupported-contract.json').read_text()),'scientific_claim':'blocked'});sys.exit(0)
 preflight=run(['python3','/source/check.py','assets',str(root)],'asset-preflight.json',False)
 if case in ['relative','package'] and preflight!=0:raise RuntimeError('positive asset preflight failed')
 if case not in ['relative','package'] and preflight!=1:raise RuntimeError('negative asset preflight did not reject')
 run([str(ROOT/'mesh-inspect'),str(root/'meshes/panel.stl'),str(root/'meshes/panel.obj')],'native-mesh.json',False)
 world=root/('package.sdf' if case=='package' else 'relative.sdf')
 run(['gz','sdf','-p',str(world)],'expanded-world.sdf',False)
 native=ROOT/'native';native.mkdir();os.environ['ROSM_RESOURCE_OUTPUT']=str(native)
 node=Node();lock=threading.Lock();counts={'obj':0,'stl':0};streams={name:gzip.open(native/(name+'-images.pb.gz'),'wb',compresslevel=6) for name in counts};metadata=gzip.open(native/'images.jsonl.gz','wt');callbacks=[]
 for name in counts:
  def callback(msg,name=name):
   blob=msg.SerializeToString();entry=MessageToDict(msg,preserving_proto_field_name=True,including_default_value_fields=True);entry.pop('data',None)
   with lock:
    counts[name]+=1;streams[name].write(struct.pack('<I',len(blob))+blob);metadata.write(json.dumps({'camera':name,'sequence':counts[name],'wall_monotonic_ns':time.monotonic_ns(),'raw_rgb_sha256':hashlib.sha256(msg.data).hexdigest(),'message':entry},separators=(',',':'))+'\n')
  callbacks.append(callback)
  if not node.subscribe(Image,'/resource/'+name,callback):raise RuntimeError('image subscription failed')
 argv=['gz','sim','-s','-r','--headless-rendering','--seed','43','--iterations',str(req['simulation_iterations']),'-v','4',str(world)]
 commands.append({'argv':argv,'started_monotonic_ns':time.monotonic_ns()});save('commands.json',commands)
 operations=[]
 def state():
  path=native/'current-state.json';return json.loads(path.read_text()) if path.exists() else None
 def wait(predicate,label,timeout=40):
  deadline=time.monotonic()+timeout
  while time.monotonic()<deadline:
   if predicate():return
   if process.poll() is not None:raise RuntimeError('engine exited while '+label)
   time.sleep(.05)
  raise RuntimeError('timeout '+label)
 def service(endpoint,typ,request):
  cmd=['gz','service','-s','/world/resource_world/'+endpoint,'--reqtype',typ,'--reptype','gz.msgs.Boolean','--timeout','5000','--req',request];r=subprocess.run(cmd,text=True,capture_output=True,timeout=10);entry={'argv':cmd,'exit':r.returncode,'stdout':r.stdout,'stderr':r.stderr,'wall_monotonic_ns':time.monotonic_ns(),'meaning':'upstream Boolean acknowledgment; independent ECS observation required'};operations.append(entry);save('operations.json',operations)
  if r.returncode or 'data: true' not in r.stdout:raise RuntimeError('native service rejected: '+endpoint)
 def entities(name):return [e for e in (state() or {}).get('entities',[]) if e['kind']=='model' and e['name']==name]
 with (native/'engine.log').open('wb') as log:
  process=subprocess.Popen(argv,stdout=log,stderr=subprocess.STDOUT);save('process.json',{'pid':process.pid,'argv':argv,'pid_namespace':'task-owned Linux container'})
  try:
   wait(lambda:state() is not None,'initial ECS state');shutil.copyfile(native/'current-state.json',native/'initial-state.json')
   cmd=['gz','service','-s','/world/resource_world/generate_world_sdf','--reqtype','gz.msgs.SdfGeneratorConfig','--reptype','gz.msgs.StringMsg','--timeout','5000','--req','']
   expanded=subprocess.run(cmd,text=True,capture_output=True,timeout=10);save('effective-sdf-service.json',{'argv':cmd,'exit':expanded.returncode,'stdout':expanded.stdout,'stderr':expanded.stderr})
   message=Parse(expanded.stdout,StringMsg())
   if expanded.returncode or not message.data:raise RuntimeError('effective native SDF unavailable')
   (ROOT/'effective.sdf').write_text(message.data)
   wait(lambda:all(n>=3 for n in counts.values()),'full native image messages')
   if case in ['relative','package']:
    service('create','gz.msgs.EntityFactory','sdf_filename: "'+str(root/'spawn.sdf')+'" name: "runtime_box"')
    wait(lambda:entities('runtime_box'),'created runtime model');created=entities('runtime_box')[0];shutil.copyfile(native/'current-state.json',native/'created-state.json')
    service('remove','gz.msgs.Entity','id: '+str(created['id'])+' type: MODEL')
    wait(lambda:not entities('runtime_box'),'removed runtime model');shutil.copyfile(native/'current-state.json',native/'removed-state.json')
    mode=case;service('create','gz.msgs.EntityFactory','sdf_filename: "'+str(root/('expanded-'+mode+'.urdf'))+'" name: "urdf_'+mode+'" pose: { position: { x: 5 y: -5 z: 1 } }')
    wait(lambda:entities('urdf_'+mode),'created URDF model');shutil.copyfile(native/'current-state.json',native/'urdf-state.json')
    urdf_id=entities('urdf_'+mode)[0]['id'];service('remove','gz.msgs.Entity','id: '+str(urdf_id)+' type: MODEL');wait(lambda:not entities('urdf_'+mode),'removed URDF model');shutil.copyfile(native/'current-state.json',native/'urdf-removed-state.json')
   status=process.wait(timeout=120)
  finally:
   if process.poll() is None:
    process.terminate()
    try:process.wait(timeout=5)
    except subprocess.TimeoutExpired:process.kill();process.wait()
   exits.append({'argv':argv,'exit':process.returncode,'finished_monotonic_ns':time.monotonic_ns()});save('exits.json',exits)
 time.sleep(.2)
 for name in counts:node.unsubscribe('/resource/'+name)
 with lock:
  for stream in streams.values():stream.close()
  metadata.close()
 save('counts.json',counts)
 paths=[]
 for name in [ROOT/'mesh-loaded-maps.txt',native/'loaded-maps.txt']:
  if name.exists():paths.extend(Path(line.split()[-1]) for line in name.read_text().splitlines() if line.split()[-1].startswith('/'))
 save('loaded-library-identities.json',hashes(paths))
 renderer=list((ROOT/'home').rglob('ogre2.log'))
 for i,path in enumerate(renderer):shutil.copyfile(path,ROOT/('renderer-'+str(i)+'.log'))
 save('result.json',{'status':'completed' if case in ['relative','package'] else 'completed-negative-control','case':case,'engine_exit':status,'asset_preflight_exit':preflight,'images':counts,'scientific_claim':'blocked; reference asset construction only'})
 if status:raise RuntimeError('native engine exited nonzero')
except Exception as e:
 save('result.json',{'status':'failed','reason':str(e)});raise
