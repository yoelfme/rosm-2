#!/usr/bin/env python3
"""Independent source geometry/resource oracle; no candidate implementation."""
import argparse
import hashlib
import gzip
import json
import math
import re
from pathlib import Path
import struct
import sys
import xml.etree.ElementTree as ET
import zlib

def need(ok,message):
 if not ok:raise ValueError(message)
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def png(data):
 need(data[:8]==b'\x89PNG\r\n\x1a\n','invalid PNG signature');offset=8;payload=b'';dimensions=None
 while offset<len(data):
  count=struct.unpack_from('>I',data,offset)[0];kind=data[offset+4:offset+8];value=data[offset+8:offset+8+count]
  need(zlib.crc32(kind+value)&0xffffffff==struct.unpack_from('>I',data,offset+8+count)[0],'PNG CRC mismatch')
  if kind==b'IHDR':dimensions=struct.unpack('>IIBBBBB',value)
  elif kind==b'IDAT':payload+=value
  offset+=count+12
 need(offset==len(data) and dimensions is not None,'truncated PNG')
 return dimensions,zlib.decompress(payload)
def assets(root):
 obj=root/'meshes/panel.obj';need(obj.is_file(),'missing OBJ mesh: '+str(obj));lines=obj.read_text().splitlines();vertices=[];faces=[];normals=[];uv=[];materials=[]
 for line in lines:
  fields=line.split()
  if not fields:continue
  if fields[0]=='mtllib':
   material=obj.parent/fields[1];need(material.is_file(),'OBJ mtllib unresolved: '+str(material))
   for entry in material.read_text().splitlines():
    words=entry.split()
    if words and words[0]=='map_Kd':
     texture=material.parent/words[1];need(texture.is_file(),'MTL map_Kd diffuse texture unresolved: '+str(texture));materials.append(str(texture.relative_to(root)))
  elif fields[0]=='v':vertices.append(tuple(map(float,fields[1:])))
  elif fields[0]=='vn':normals.append(tuple(map(float,fields[1:])))
  elif fields[0]=='vt':uv.append(tuple(map(float,fields[1:])))
  elif fields[0]=='f':faces.append([tuple(map(int,v.split('/'))) for v in fields[1:]])
 need(len(faces)==100000 and len(vertices)==50451,'OBJ real triangle/vertex workload differs')
 need(normals==[(-1.,0.,0.)] and len(uv)==len(vertices),'OBJ normals/UV coordinates absent')
 area=0
 for face in faces:
  need(len(face)==3 and all(len(v)==3 and 1<=v[0]<=len(vertices) and 1<=v[1]<=len(uv) and v[2]==1 for v in face),'OBJ triangle index invalid')
  a,b,c=[vertices[v[0]-1] for v in face];cross=(b[1]-a[1])*(c[2]-a[2])-(b[2]-a[2])*(c[1]-a[1]);need(cross<0 and a[0]==b[0]==c[0]==0,'OBJ winding or plane differs');area-=cross/2
 need(abs(area-4)<1e-8,'OBJ area differs from independent 2m by 2m rectangle')
 stl=root/'meshes/panel.stl';need(stl.is_file(),'missing STL mesh: '+str(stl));data=stl.read_bytes();need(len(data)==5000084 and struct.unpack_from('<I',data,80)[0]==100000,'STL actual triangle workload differs');stl_area=0
 for i in range(100000):
  values=struct.unpack_from('<12fH',data,84+50*i);need(values[:3]==(-1.,0.,0.) and values[-1]==0,'STL normal or material attribute differs');a,b,c=values[3:6],values[6:9],values[9:12];need(a[0]==b[0]==c[0]==0,'STL plane differs');stl_area+=abs((b[1]-a[1])*(c[2]-a[2])-(b[2]-a[2])*(c[1]-a[1]))/2
 need(abs(stl_area-4)<1e-8,'STL area differs from independent rectangle')
 dimensions,pixels=png((root/'textures/checker.png').read_bytes());need(dimensions==(2048,2048,8,2,0,0,0),'PNG dimensions/layout differ');need(len(pixels)==2048*6145,'PNG decoded byte count differs')
 for y in range(2048):
  row=pixels[y*6145:(y+1)*6145];need(row[0]==0,'fixture PNG filter differs')
  for cell in range(8):
   color=bytes((230,230,230) if (cell+y//256)%2==0 else (25,80,200));need(row[1+cell*768:1+(cell+1)*768]==color*256,'complete texture pattern differs')
 for name,expected in json.loads((root/'assets.json').read_text())['assets'].items():need(sha(root/name)==expected,'resource/source hash differs: '+name)
 for description in ['relative.sdf','package.sdf']:
  tree=ET.parse(root/description);need(tree.getroot().get('version')=='1.9','source SDFormat version differs')
  for uri in tree.findall('.//mesh/uri'):
   relative=uri.text.removeprefix('package://resource_fixture/');need((root/relative).is_file(),'SDF mesh URI unresolved: '+uri.text)
 return {'construction':'valid','obj_triangles':len(faces),'stl_triangles':100000,'obj_area_m2':area,'stl_area_m2':stl_area,'texture_dimensions':list(dimensions[:2]),'diffuse_resources':materials,'scientific_claim':'blocked; asset construction is not calibrated fidelity'}

def urdf(path):
 tree=ET.parse(path);types={}
 for joint in tree.findall('joint'):
  kind=joint.get('type');need(kind in ['fixed','revolute','continuous','prismatic'],'unsupported URDF joint '+str(joint.get('name'))+': '+str(kind)+'; accepted fixed/revolute/continuous/prismatic subset only');types[joint.get('name')]=kind
 need(set(types.values())=={'fixed','revolute','continuous','prismatic'},'required joint subset incomplete')
 return {'construction':'valid','joint_types':types}

def protobuf(data):
 # Pinned gz.msgs10.Image wire fields: header1,width2,height3,step4,data5,pixel_format_type6.
 def varint(offset):
  value=0
  for shift in range(0,70,7):
   need(offset<len(data),'truncated protobuf varint');byte=data[offset];offset+=1;value|=(byte&127)<<shift
   if byte<128:return value,offset
  raise ValueError('oversized protobuf varint')
 fields={};offset=0
 while offset<len(data):
  tag,offset=varint(offset);key,wire=tag>>3,tag&7;need(key not in fields,'duplicate image field')
  if wire==0:value,offset=varint(offset)
  elif wire==2:
   length,offset=varint(offset);value=data[offset:offset+length];need(len(value)==length,'truncated protobuf bytes');offset+=length
  else:raise ValueError('unsupported image wire type '+str(wire))
  fields[key]=value
 return fields

def capture(root):
 index=json.loads((root/'index.json').read_text());entries=index['artifacts'];names=[x['path'] for x in entries];actual={p.relative_to(root).as_posix() for p in root.rglob('*') if p.is_file()}-{'index.json'}
 need(len(set(names))==len(names) and set(names)==actual,'capture artifact inventory differs')
 for entry in entries:
  path=root/entry['path'];need(path.resolve().is_relative_to(root.resolve()),'unsafe artifact path');need(path.stat().st_size==entry['bytes'] and sha(path)==entry['sha256'],'capture artifact changed: '+entry['path'])
 request=json.loads((root/'request.json').read_text());case=request['case'];result=json.loads((root/'result.json').read_text())
 relocation=json.loads((root/'relocation.json').read_text());need(relocation['original_root_exists'] is False and relocation['host_original_root_visible'] is False,'original root still available')
 before={k.split('/original-project/')[1]:v for k,v in relocation['source_hashes_before_move'].items()};after={k.split('/resource_fixture/')[1]:v for k,v in relocation['relocated_hashes'].items()};need(before==after,'relocation changed source bytes')
 if case=='missing-mesh' and result['status']=='failed':
  project=root/'relocated/install/share/resource_fixture';need(not (project/'meshes/panel.obj').exists(),'missing-mesh control still contains its mesh')
  failure=json.loads((root/'asset-preflight.json').read_text());need(failure['construction']=='invalid' and 'missing OBJ mesh' in failure['error'],'missing source was not diagnosed')
  meshtext=(root/'native-mesh.json').read_text();meshes=json.loads(meshtext[meshtext.index('{'):])['meshes'];need(any(m['path'].endswith('/panel.obj') and m['loaded'] is False for m in meshes),'native loader did not reject missing mesh')
  exits=json.loads((root/'exits.json').read_text());engine=[e for e in exits if e['argv'][:2]==['gz','sim']];need(len(engine)==1 and type(engine[0]['exit']) is int,'native startup exit observation absent')
  log=re.sub(r'\x1b\[[0-9;]*m','',(root/'native/engine.log').read_text());need('panel.obj' in log and 'could not be resolved' in log and 'Failed to load a world' in log,'native missing-resource parser error absent')
  need(not (root/'native/initial-state.json').exists() and result['reason']=='engine exited while initial ECS state','unexpected native missing-mesh failure mode')
  return {'construction':'valid-negative-control','case':case,'diagnostic':failure['error'],'original_attempt_status':'failed','native_engine_exit':engine[0]['exit'],'images':'not produced: native startup rejected missing mesh','scientific_claim':'blocked'}
 need(result['status'] in ['completed','completed-negative-control'],'native attempt incomplete')
 if case=='unsupported-joint':
  failure=json.loads((root/'unsupported-contract.json').read_text());need(failure['construction']=='invalid' and 'unsupported URDF joint' in failure['error'],'unsupported feature not diagnosed')
  return {'construction':'valid-negative-control','case':case,'diagnostic':failure['error'],'scientific_claim':'blocked'}
 preflight=json.loads((root/'asset-preflight.json').read_text());positive=case in ['relative','package']
 need(preflight['construction']==('valid' if positive else 'invalid'),'asset preflight contradicts case')
 project=root/'relocated/install/share/resource_fixture'
 if positive:source_geometry=assets(project)
 else:
  try:assets(project)
  except ValueError as error:
   expected={'missing-mesh':'missing OBJ mesh','broken-material':'mtllib','missing-texture':'map_Kd'}[case]
   need(expected in str(error),'negative input has an unexpected resource error')
  else:raise ValueError('negative resource input was silently accepted')
 native=root/'native';initial=json.loads((native/'initial-state.json').read_text());need(initial['physics']=={'engine':'gz-physics-dartsim-plugin','collision_detector':'bullet','solver':'dantzig','step_s':.001,'requested_rtf':1,'max_contacts':20},'effective physics differs')
 need(initial['dart_contact_defaults']=={'error_allowance_m':0,'error_reduction_parameter':.01,'max_error_reduction_velocity_m_s':.001,'constraint_force_mixing':1e-5},'effective DART contact defaults differ')
 states=[json.loads(line) for line in gzip.open(native/'states.jsonl.gz','rt')]
 need(states and states[0]['iteration']==1 and states[-1]['iteration']==request['simulation_iterations'] and states[-1]['sim_ns']==request['simulation_iterations']*1000000,'native observation window incomplete')
 for state in states+[initial]:
  for key in ['iteration','sim_ns','wall_monotonic_ns']:need(type(state[key]) is int and state[key]>0,'invalid native state clock/iteration')
  ids=[]
  for entity in state['entities']:
   need(type(entity['id']) is int and entity['id']>0 and entity['id'] not in ids,'invalid or duplicate native entity ID');ids.append(entity['id'])
   for field,size in [('world_position_m',3),('world_quaternion_wxyz',4)]:
    if field in entity:need(type(entity[field]) is list and len(entity[field])==size and all(type(v) in [int,float] and math.isfinite(v) for v in entity[field]),'invalid native pose vector')
 for a,b in zip(states,states[1:]):need(b['iteration']>a['iteration'] and b['sim_ns']>a['sim_ns'] and b['wall_monotonic_ns']>a['wall_monotonic_ns'],'native state order regressed')
 for name in (['initial-state.json','created-state.json','removed-state.json','urdf-state.json','urdf-removed-state.json'] if positive else ['initial-state.json']):
  snapshot=json.loads((native/name).read_text());need(snapshot in states,'named state is not an original native stream observation: '+name)
 report={'construction':'valid' if positive else 'valid-negative-control','case':case,'original_root_unavailable':True,'scientific_claim':'blocked; construction is not fidelity calibration','images':{}}
 metadata=[json.loads(line) for line in gzip.open(native/'images.jsonl.gz','rt')]
 for camera in ['obj','stl']:
  records=[m for m in metadata if m['camera']==camera];need(records,'native rendered image absent');samples=[];frames=0;last=None
  with gzip.open(native/(camera+'-images.pb.gz'),'rb') as stream:
   while size:=stream.read(4):
    need(len(size)==4,'truncated image framing');count=struct.unpack('<I',size)[0];blob=stream.read(count);need(len(blob)==count,'truncated image payload');f=protobuf(blob);need(f[2]==640 and f[3]==480 and f[4]==1920 and f[6]==3,'native image layout differs');need(len(f[5])==921600,'native RGB byte count differs')
    need(frames<len(records) and records[frames]['sequence']==frames+1 and hashlib.sha256(f[5]).hexdigest()==records[frames]['raw_rgb_sha256'],'image metadata/source correspondence differs');frames+=1;last=f[5]
   need(frames==len(records) and frames>=3,'missing native frames')
  # Analytic projection of visible checker cell centers: camera +X, image-right -Y.
  focal=320/math.tan(math.pi/6)
  for iz in range(1,7):
   for iy in range(8):
    y=-1+(iy+.5)*.25;z=-1+(iz+.5)*.25;u=round(320-focal*y/2);v=round(240-focal*z/2);rgb=list(last[(v*640+u)*3:(v*640+u)*3+3]);samples.append({'cell':[iy,iz],'pixel':[u,v],'rgb8':rgb})
  # Texture's two colors differ in saturation. Native lighting/quantization error remains descriptive.
  saturated=[s for s in samples if s['rgb8'][2]>s['rgb8'][0]];neutral=[s for s in samples if s['rgb8'][0]==s['rgb8'][1]==s['rgb8'][2]]
  if positive and camera=='obj':
   need(len(saturated)==24 and len(neutral)==24,'rendered diffuse checker absent or projected pattern differs')
   # Pinned Common5.9 OBJLoader.cc:229 maps source (u,v) to (u,1-v).
   for sample in samples:
    iy,iz=sample['cell'];r,g,b=sample['rgb8'];need((b>r)==((iy+iz)%2==0),'texture UV checker cell differs from independent projection')
  silhouette={str(u):list(last[(240*640+u)*3:(240*640+u)*3+3]) for u in [40,45,320,595,600]}
  if positive and camera=='stl':need(all(silhouette[str(u)][0]>max(silhouette['40'][0],silhouette['600'][0]) for u in [45,320,595]),'untextured STL panel absent from analytically projected silhouette')
  stamps=[int(r['message']['header']['stamp']['sec'])*10**9+int(r['message']['header']['stamp']['nsec']) for r in records]
  need(all(b>a for a,b in zip(stamps,stamps[1:])),'duplicate/regressing native image stamps')
  report['images'][camera]={'frames':frames,'width':640,'height':480,'first_sim_ns':stamps[0],'last_sim_ns':stamps[-1],'effective_interval_ns':sorted(set(b-a for a,b in zip(stamps,stamps[1:]))),'sampled_cell_centers':samples,'saturated_cells':len(saturated),'neutral_cells':len(neutral),'silhouette_row240':silhouette}
  need(frames==json.loads((root/'counts.json').read_text())[camera],'retained image count differs from capture collector')
 if positive:
  report['independent_source_geometry']=source_geometry
  meshtext=(root/'native-mesh.json').read_text();meshes=json.loads(meshtext[meshtext.index('{'):])['meshes'];need(len(meshes)==2,'native mesh observations missing')
  for mesh in meshes:need(mesh['loaded'] and mesh['triangles']==100000 and mesh['indices']==300000 and mesh['bounds_min_m']==[0,-1,-1] and mesh['bounds_max_m']==[0,1,1],'native mesh geometry differs')
  report['native_meshes']=meshes
  for name,expected in [('outer::nested::body',[3,9,1.2]),('outer::nested::body::marker',[2.75,9,1.45])]:
   values=[e for e in initial['entities'] if e['scoped_name']=='resource_world::'+name];need(len(values)==1,'nested entity identity absent/ambiguous');actual=values[0]['world_position_m'];need(max(abs(x-y) for x,y in zip(actual,expected))<1e-12,'nested transform differs from independent static oracle: '+name);report.setdefault('nested',{})[name]=values[0]
  created=json.loads((native/'created-state.json').read_text());removed=json.loads((native/'removed-state.json').read_text());models=[e for e in created['entities'] if e['kind']=='model' and e['name']=='runtime_box'];need(len(models)==1,'runtime create not observed');entity=models[0]['id'];need(entity not in {e['id'] for e in initial['entities']},'created entity already existed');need(not any('::runtime_box' in e['scoped_name'] for e in removed['entities']),'removed native entity or descendants survive');need(removed['wall_monotonic_ns']>created['wall_monotonic_ns'],'lifecycle order invalid')
  robot=json.loads((native/'urdf-state.json').read_text());joints={e['name']:e['joint_type_enum'] for e in robot['entities'] if e['kind']=='joint' and 'urdf_'+case in e['scoped_name']};need(joints=={'fixed':3,'revolute':6,'continuous':6,'prismatic':5},'native URDF joint types differ')
  # Independent URDF forward composition at zero joint displacement, no fitted pose.
  base=[5.,-5.,1.];fixed=[5.4,-5.,1.];rev=[fixed[0]+.4*math.cos(.2),fixed[1]+.4*math.sin(.2),1.]
  delta=[.4*math.cos(.2)*math.cos(.1),.4*math.sin(.2)*math.cos(.1),-.4*math.sin(.1)];cont=[a+b for a,b in zip(rev,delta)];slide=[a+b for a,b in zip(cont,delta)]
  report['urdf_link_positions_m']={}
  for name,expected in zip(['base','fixed_link','revolute_link','continuous_link','prismatic_link'],[base,fixed,rev,cont,slide]):
   selected=[e for e in robot['entities'] if e['scoped_name']=='resource_world::urdf_'+case+'::'+name];need(len(selected)==1 and selected[0]['kind']=='link','native URDF link missing');actual=selected[0]['world_position_m'];need(max(abs(a-b) for a,b in zip(actual,expected))<1e-12,'URDF frame composition differs: '+name);report['urdf_link_positions_m'][name]=actual
  final=json.loads((native/'urdf-removed-state.json').read_text());need(not any('::urdf_'+case in e['scoped_name'] for e in final['entities']),'URDF removal not observed');need({e['id'] for e in initial['entities']}=={e['id'] for e in final['entities']},'unrelated native entity inventory changed')
  report['lifecycle']={'created_id':entity,'removed_id_absent':True,'native_urdf_joint_type_enums':joints,'unrelated_entities_preserved':True}
 else:report['diagnostic']=preflight['error']
 return report

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['assets','urdf','capture']);p.add_argument('path',type=Path);a=p.parse_args()
 try:result={'assets':assets,'urdf':urdf,'capture':capture}[a.mode](a.path);print(json.dumps(result,indent=2,allow_nan=False));return 0
 except (ValueError,OSError,KeyError,struct.error,ET.ParseError) as e:print(json.dumps({'construction':'invalid','scientific_claim':'blocked','error':str(e)}));return 1
if __name__=='__main__':sys.exit(main())
