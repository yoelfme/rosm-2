"""Compare mandatory parsed native defaults with source omissions, without changing assets."""
import xml.etree.ElementTree as ET
from inputs import need,number,vector,source_fields

def objects(world):
 result={}
 def walk(model,prefix=''):
  name=prefix+model.attrib['name']
  for link in model.findall('link'):result[name+'::'+link.attrib['name']]=(model,link)
  for child in model.findall('model'):walk(child,name+'::')
 for model in world.findall('model'):walk(model)
 return result

def validate(capture,family,request):
 effective=capture/'effective.sdf'
 if not effective.exists():return {'available':False,'reason':'negative case stopped before normal effective-world capture'}
 source=capture/'world.sdf' if family!='resource' else capture/'relocated/install/share/resource_fixture'/('package.sdf' if request['case']=='package' else 'relative.sdf')
 original=ET.parse(source).getroot().find('world');native=ET.parse(effective).getroot().find('world')
 need(original is not None and native is not None,'source/native world unavailable')
 src=objects(original);actual=objects(native);classified=[]
 for name,(model,link) in src.items():
  need(name in actual,'effective link missing: '+name);resolved=actual[name][1]
  if model.findtext('static')=='true' and link.find('inertial') is None:
   need(actual[name][0].findtext('static')=='true','native static state differs: '+name)
   if resolved.find('inertial') is not None:
    number(resolved,'inertial/mass',1)
    for axis in ('ixx','iyy','izz'):number(resolved,'inertial/inertia/'+axis,1)
    for axis in ('ixy','ixz','iyz'):number(resolved,'inertial/inertia/'+axis,0)
    classified.append({'link':name,'property':'inertial','source':'omitted static placeholder','native_serialization':'explicit readback','native':'mass1/diagonal1/off-diagonal0; no dynamic mass claim'})
   else:
    classified.append({'link':name,'property':'inertial','source':'omitted static placeholder','native_serialization':'omitted by native serialization','native_effective_readback':None,'native_model_static':True,'parser_placeholder_defaults':{'mass_kg':1,'inertia_diagonal_kg_m2':[1,1,1],'inertia_off_diagonal_kg_m2':[0,0,0],'pose':[0,0,0,0,0,0]},'evidence':{'path':'fixtures/reference/construction/default-evidence/pinned-defaults.json','entry':'inertial.sdf','schema_sha256':'bb2797c5d9e1e278ac5344151f6e6fa74f2c87c925051c3202bc6c78ecc9e54a'},'scope':'static nested link; parsed source default placeholders, not observed native inertia or a dynamic mass claim'})
  visuals={v.attrib['name']:v for v in resolved.findall('visual')}
  for visual in link.findall('visual'):
   material=visual.find('material');expanded=visuals[visual.attrib['name']].find('material')
   if material is None:
    classified.append({'link':name,'visual':visual.attrib['name'],'material':'missing source element; pinned SceneManager gz-grey fallback, not empty SDF material'})
   else:
    need(expanded is not None,'effective material missing')
    for field in ('specular','emissive'):
     if material.find(field) is None:
      if expanded.find(field) is not None:vector(expanded,field,[0,0,0,1])
      classified.append({'link':name,'visual':visual.attrib['name'],'property':field,'source':'omitted','native_serialization':'explicit readback' if expanded.find(field) is not None else 'omitted by native serialization','effective_value':[0,0,0,1],'evidence':'pinned SDFormat Material.cc/schema default; not claimed direct renderer readback'})
  sensors={s.attrib['name']:s for s in resolved.findall('sensor')}
  for sensor in link.findall('sensor'):
   if sensor.find('camera') is not None:
    current=sensors[sensor.attrib['name']];number(current,'camera/image/anti_aliasing',4)
    for field in ('k1','k2','k3','p1','p2'):number(current,'camera/distortion/'+field,0)
    classified.append({'link':name,'sensor':sensor.attrib['name'],'source_anti_aliasing':sensor.findtext('camera/image/anti_aliasing'),'parser_effective_anti_aliasing':4,'runtime_request_and_targets':'separate camera-bound render observation; effective scene samples are not inferred from parser4'})
 for light in native.findall('light'):number(light,'intensity',1)
 return {'available':True,'source_omission_classifications':classified,'effective_native_fields':source_fields(ET.parse(effective).getroot()),'unexercised_or_unused':'DART secondary PGS fallback invocation unobserved; joint stiffness/dissipation parsed but not implemented; material/backend and noise defaults bound to pinned source contract'}
