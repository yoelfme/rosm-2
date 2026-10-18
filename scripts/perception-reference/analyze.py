#!/usr/bin/env python3
"""Independent full-array ray/geometry, semantics and source-identity analysis.

Numerical camera/rendering differences are descriptive, never calibrated fidelity
passes. Discrete wire/layout/metadata/coverage failures reject construction.
"""
import gzip
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import sys
# Archived entrypoints must never write bytecode into their sealed source tree.
sys.dont_write_bytecode = True
import xml.etree.ElementTree as ET
import numpy as np
from rclpy.serialization import deserialize_message
from sensor_msgs.msg import PointCloud2
from tf2_msgs.msg import TFMessage

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from reference_common.integrity import verify_capture

def require(condition,reason):
 if not condition:raise ValueError(reason)
def digest(data):return hashlib.sha256(data).hexdigest()
def ns(stamp):return int(stamp['sec'])*1000000000+int(stamp['nsec'])
def frame_id(message):return next((x['value'][0] for x in message['header']['data'] if x['key']=='frame_id'),None)
def sequence(message):return int(next(x['value'][0] for x in message['header']['data'] if x['key']=='seq'))
def json_file(root,name):return json.loads((root/name).read_text())
def stream(root,name):
 with gzip.open(root/(name+'.jsonl.gz'),'rt') as metadata,gzip.open(root/(name+'.data.gz'),'rb') as arrays:
  for index,line in enumerate(metadata,1):
   row=json.loads(line);data=arrays.read(row['data_bytes'])
   require(row['sequence']==index,name+' capture sequence')
   require(len(data)==row['data_bytes'] and digest(data)==row['data_sha256'],name+' raw bytes/hash')
   yield row,data
  require(not arrays.read(1),name+' unindexed trailing array bytes')
def distribution(values):
 a=np.asarray(values,dtype=np.float64);a=a[np.isfinite(a)]
 return {'n':int(a.size),'mean':float(a.mean()),'stddev_population':float(a.std()),'min':float(a.min()),'max':float(a.max()),'q01_q50_q99':np.quantile(a,[.01,.5,.99]).tolist()} if a.size else {'n':0}
def cadence(stamps):
 stamps=np.asarray(stamps,dtype=np.int64);d=np.diff(stamps)
 return {'count':len(stamps),'first_sim_ns':int(stamps[0]),'last_sim_ns':int(stamps[-1]),'intervals_ns':{str(int(k)):int(v) for k,v in zip(*np.unique(d,return_counts=True))},'rate_over_span_hz':float((len(stamps)-1)*1e9/(stamps[-1]-stamps[0])) if stamps[-1]>stamps[0] else None}
def interior(ids):
 result=np.ones(ids.shape,dtype=bool)
 # Two-pixel raster/AA boundary exclusion is explicit instrumentation support,
 # not a camera error tolerance. All boundary class counts are also retained.
 for shift in [-2,-1,1,2]:result&=(ids==np.roll(ids,shift,0))&(ids==np.roll(ids,shift,1))
 result[:2]=False;result[-2:]=False;result[:,:2]=False;result[:,-2:]=False
 return result

def ray_box(origin,directions,center,size):
 lower=np.asarray(center)-np.asarray(size)/2;upper=np.asarray(center)+np.asarray(size)/2
 with np.errstate(divide='ignore',invalid='ignore'):
  a=(lower-origin)/directions;b=(upper-origin)/directions
  near=np.maximum.reduce(np.minimum(a,b),axis=2);far=np.minimum.reduce(np.maximum(a,b),axis=2)
 return np.where((far>=near)&(near>0),near,np.inf)

def check(root):
 verify_capture(root)
 request=json_file(root,'request.json');profile=json_file(root,'profile.json');variant=profile['variant'];condition=profile['condition'];require(variant in ['P1','P2'] and condition in ['deterministic','noise'],'unknown accepted configuration')
 require(json_file(root,'attempt.json')['status']=='completed' and not request['aborted'],'incomplete attempt')
 require(json_file(root,'capture-result.json')=={'status':'completed','engine_exit':0},'native process completion')
 duration_ns=6000000000
 if 'pilot' in request:
  pilot=request['pilot'];require(pilot['version']==3 and pilot['settling_s']==0 and pilot['measurement_s']==60 and request['warmup_sim_s']==0 and request['iterations']==request['planned_iterations']==60000,'unsupported provisional perception pilot window')
  duration_ns=60000000000
 w,h=(640,480) if variant=='P1' else (320,240);require(profile['dimensions']==[w,h],'accepted full resolution')
 position=np.array([0,0,1] if variant=='P1' else [.2,.1,1.2]);yaw=0 if variant=='P1' else math.pi/12;require(profile['sensor_pose_xyz_rpy']==list(position)+[0,0,yaw],'accepted pose')
 focal=w/(2*math.tan(math.pi/6));R=np.array([[math.cos(yaw),-math.sin(yaw),0],[math.sin(yaw),math.cos(yaw),0],[0,0,1]])
 effective=ET.parse(root/'effective.sdf').getroot();sensors=effective.findall("world/model[@name='sensor_rig']/link/sensor")
 require(len(sensors)==2,'RGB/depth sensors absent')
 for sensor in sensors:
  name=sensor.attrib['name'];require(sensor.findtext('update_rate')=='15','accepted sensor rate');cam=sensor.find('camera');require(int(cam.findtext('image/width'))==w and int(cam.findtext('image/height'))==h,'effective resolution');require(float(cam.findtext('horizontal_fov'))==math.pi/3,'effective FOV');require([float(cam.findtext('clip/'+x)) for x in ['near','far']]==[.1,10.],'effective clips');require(cam.findtext('optical_frame_id')=='camera_optical','optical frame mapping absent');require(float(cam.findtext('noise/stddev'))==({'rgb':.01,'depth':.002}[name] if condition=='noise' else 0),'effective noise changed')
 # Expanded runtime geometry must preserve the independently declared inputs.
 for obj in profile['objects']:
  model=effective.find("world/model[@name='"+obj['name']+"']");require(model is not None,'effective target missing '+obj['name'])
  actual_pose=np.array([float(x) for x in model.findtext('pose').split()[:3]]);actual_size=np.array([float(x) for x in model.findtext('link/visual/geometry/box/size').split()])
  require(np.all(abs(actual_pose-np.array(obj['center']))<=4*abs(np.spacing(np.array(obj['center'])))),'effective target pose changed '+obj['name']);require(np.array_equal(actual_size,np.array(obj['size'])),'effective target geometry changed '+obj['name'])
 require(len(effective.findall("world/model"))>=66,'common scene incomplete')
 occluder=next(obj for obj in profile['objects'] if obj['name']=='occluder');require(occluder['size']==[.02,.5,.5] and occluder['velocity']==[0,.25,0],'accepted moving occluder geometry/rate')
 engine=json_file(root,'effective.json');require(engine['engine']=='gz-physics-dartsim-plugin' and engine['solver']=='dantzig' and engine['collision_detector']=='bullet' and engine['step_s']==.001 and engine['gravity_m_s2']==[0.,0.,-9.8],'effective DART contract')
 renderer=(root/'home/.gz/rendering/ogre2.log').read_text();require('GL_RENDERER = llvmpipe' in renderer and 'OpenGL 3+ Rendering Subsystem' in renderer,'renderer missing or silently substituted')
 libraries=json_file(root,'loaded-libraries.json');require(any('gz-rendering8-ogre2' in x for x in libraries) and any('gz-sensors8' in x for x in libraries),'loaded native sensor/renderer provenance')
 infos={}
 for name in ['rgb-info','depth-info']:
  rows=list(stream(root,name));require(len(rows)>1,name+' absent');stamps=[]
  for row,_ in rows:
   m=row['message'];require([m['width'],m['height']]==[w,h] and frame_id(m)=='camera_optical','CameraInfo dimensions/frame');K=m['intrinsics']['k'];require(K[2]==w/2 and K[5]==h/2 and K[1]==K[3]==K[6]==K[7]==0 and K[8]==1,'CameraInfo optical intrinsics');require(abs(K[0]-focal)<=4*float(np.spacing(np.float32(focal))) and abs(K[4]-focal)<=4*float(np.spacing(np.float32(focal))),'CameraInfo FOV representation');require(m['distortion']['k']==[0.]*5,'unexpected distortion');stamps.append(ns(m['header']['stamp']))
  infos[name]={'rows':rows,'K':rows[0][0]['message']['intrinsics']['k'],'cadence':cadence(stamps)}
 tf=list(stream(root,'tf-received'));require(tf,'actual optical TF subscription absent');transforms=deserialize_message(tf[0][1],TFMessage).transforms
 require([(t.header.frame_id,t.child_frame_id) for t in transforms]==[('world','camera_body'),('camera_body','camera_optical')],'TF connectivity')
 t=transforms[0].transform;require([t.translation.x,t.translation.y,t.translation.z]==position.tolist(),'TF world position');require([t.rotation.x,t.rotation.y,t.rotation.z,t.rotation.w]==[0.,0.,math.sin(yaw/2),math.cos(yaw/2)],'TF yaw')
 q=transforms[1].transform.rotation;require([q.x,q.y,q.z,q.w]==[-.5,.5,-.5,.5],'optical basis: right=-bodyY down=-bodyZ forward=bodyX')
 truth={}
 with gzip.open(root/'truth.jsonl.gz','rt') as f:
  for line in f:
   row=json.loads(line);require(row['frame']=='world' and row['dt_ns']==1000000,'truth frame/step');require(row['rig']['position_m']==position.tolist(),'native rig pose');require(np.allclose(row['rig']['quaternion_wxyz'],[math.cos(yaw/2),0,0,math.sin(yaw/2)],rtol=0,atol=4*np.finfo(float).eps),'native optical parent orientation');truth[row['sim_ns']]=row
 require(len(truth)==request['iterations'] and max(truth)==request['iterations']*1000000,'complete native 1ms truth')
 occluder_errors=[abs(row['occluder']['position_m'][1]-(-.85+.25*t/1e9)) for t,row in truth.items()]
 # Independent ray oracle uses analytic accepted FOV, sensor pose, SDF geometry.
 v,u=np.mgrid[0:h,0:w];camera=np.stack([np.ones((h,w)),-(u+.5-w/2)/focal,-(v+.5-h/2)/focal],axis=-1);rays=camera@R.T
 objects=profile['objects'];names=[obj['name'] for obj in objects];require(all(n in names for n in ['target_near','target_mid','white','red','green','blue','occluder','beyond_far']),'target construction incomplete')
 for name,distance in [('target_near',.5),('target_mid',2.),('white',5.)]:
  obj=objects[names.index(name)];require(Decimal(str(obj['center'][0]))-Decimal(str(obj['size'][0]))/2==Decimal(str(distance)),'declared target front distance')
 static=np.full((h,w),np.inf);ids=np.full((h,w),-1,dtype=np.int16)
 for i,obj in enumerate(objects):
  if obj['name']=='occluder':continue
  t=ray_box(position,rays,obj['center'],obj['size']);closer=t<static;static[closer]=t[closer];ids[closer]=i
 # Ground and common boxes are also part of the expected nearest geometry.
 with np.errstate(divide='ignore',invalid='ignore'):ground=-position[2]/rays[:,:,2]
 point=position+rays*ground[:,:,None];ground=np.where((ground>0)&(abs(point[:,:,0])<=10)&(abs(point[:,:,1])<=10),ground,np.inf)
 closer=ground<static;static[closer]=ground[closer];ids[closer]=-2
 for i in range(5):
  for j in range(4):
   t=ray_box(position,rays,[-4+i,-2+j,.25],[.5]*3);closer=t<static;static[closer]=t[closer];ids[closer]=-3
 depth={};rgb={};timing={};frame_metrics=[];object_depth={};object_color={};noise_probe=[];clip_observations={'near_pixels':0,'far_pixels':0}
 for name,kind,step,dtype,channels in [('rgb','RGB_INT8',w*3,'u1',3),('depth','R_FLOAT32',w*4,'<f4',1)]:
  rows=[];stamps=[];native_sequences=[]
  for row,data in stream(root,name):
   m=row['message'];require([m['width'],m['height'],m['step'],m['pixel_format_type']]==[w,h,step,kind],name+' format/layout');require(frame_id(m)=='camera_optical',name+' optical frame');require(len(data)==step*h,name+' full array');stamp=ns(m['header']['stamp']);require(stamp not in (rgb if name=='rgb' else depth),'duplicate sensor acquisition stamp');array=np.frombuffer(data,dtype=dtype).reshape((h,w,channels) if channels==3 else (h,w));(rgb if name=='rgb' else depth)[stamp]=(row,array);stamps.append(stamp);native_sequences.append(sequence(m));rows.append(row)
  require(len(rows)>=duration_ns*15//1000000000,name+' missing accepted-rate frames');require(native_sequences==list(range(native_sequences[0],native_sequences[0]+len(rows))),name+' native sequence gaps');require(stamps==sorted(stamps),name+' acquisition order');require(set(np.diff(stamps))<={66000000,67000000},name+' actual 15Hz acquisition cadence');timing[name]=cadence(stamps)
 require(set(rgb)==set(depth),'RGB/depth acquisition alignment')
 for stamp,(row,z) in depth.items():
  center=truth[stamp]['occluder']['position_m'] if stamp else objects[names.index('occluder')]['center']
  occ=ray_box(position,rays,center,[.02,.5,.5]);expected=static.copy();labels=ids.copy();mask=occ<expected;expected[mask]=occ[mask];labels[mask]=names.index('occluder')
  in_range=(expected>=.1)&(expected*np.linalg.norm(rays,axis=2)<10);valid=np.isfinite(z);inside=interior(labels);both=valid&in_range&inside
  errors=z[both].astype(float)-expected[both]
  # Compare observed depth with the independently declared occluder plane and
  # static scene. Nearest-plane identity uses geometric separation, not a fitted
  # numerical acceptance margin. Retain full edge disagreements descriptively.
  plane=(center[0]-.01-position[0])/rays[:,:,0]
  with np.errstate(invalid='ignore'):
   observed_occluder=valid&(abs(z-plane)<abs(z-static))
  expected_occluder=mask
  union=np.logical_or(observed_occluder,expected_occluder).sum()
  boundary={'predicted_pixels':int(expected_occluder.sum()),'observed_nearest_plane_pixels':int(observed_occluder.sum()),'intersection_over_union':float(np.logical_and(observed_occluder,expected_occluder).sum()/union) if union else None,'xor_pixels':int(np.logical_xor(observed_occluder,expected_occluder).sum())}
  frame_metrics.append({'source_sequence':row['sequence'],'sim_ns':stamp,'depth_classes':{'finite':int(valid.sum()),'positive_infinity':int(np.isposinf(z).sum()),'negative_infinity':int(np.isneginf(z).sum()),'nan':int(np.isnan(z).sum())},'expected_finite':int(in_range.sum()),'class_confusion_all_pixels':{'expected_finite_observed_nonfinite':int((in_range&~valid).sum()),'expected_nonfinite_observed_finite':int((~in_range&valid).sum())},'interior_depth_error_m':distribution(errors),'occlusion_boundary':boundary,'expected_occluder_pixels':int(mask.sum()),'occluder_interior_depth_error_m':distribution(z[mask&inside&valid]-expected[mask&inside&valid])})
  near_mask=(labels==names.index('near_clip_'+variant))&inside
  far_mask=(labels==names.index('beyond_far'))&inside
  clip_observations['near_pixels']+=int(near_mask.sum());clip_observations['far_pixels']+=int(far_mask.sum())
  require(np.isneginf(z[near_mask]).all(),'near clip control nonfinite class')
  require(np.isposinf(z[far_mask]).all(),'far clip control nonfinite class')
  colors=rgb[stamp][1]
  for name in ['target_near','target_mid','white','red','green','blue','checker_2_2','checker_2_3','occluder']:
   interior_mask=(labels==names.index(name))&inside
   if interior_mask.sum()<4:continue
   object_depth.setdefault(name,[]).append({'sim_ns':stamp,'n':int(interior_mask.sum()),'median_depth_m':float(np.median(z[interior_mask])),'median_expected_m':float(np.median(expected[interior_mask])),'residual':distribution(z[interior_mask&valid]-expected[interior_mask&valid])})
   object_color.setdefault(name,[]).append({'sim_ns':stamp,'n':int(interior_mask.sum()),'channel_mean':colors[interior_mask].mean(axis=0).tolist(),'channel_median':np.median(colors[interior_mask],axis=0).tolist(),'channel_stddev':colors[interior_mask].std(axis=0).tolist()})
  # Fixed upper-center background: output-level noise quantization stats, not iid trials.
  noise_probe.append({'sim_ns':stamp,'rgb_pixel_30_320_scaled':colors[30*h//480,320*w//640,:].tolist()})
 for name in ['target_near','target_mid','white','red','green','blue','checker_2_2','checker_2_3','occluder']:require(name in object_color,'independent projected target never visible: '+name)
 for name,channel in [('red',0),('green',1),('blue',2)]:
  sample=max(object_color[name],key=lambda row:row['n']);median=sample['channel_median'];require(median[channel]>max(median[(channel+1)%3],median[(channel+2)%3]),'wrong RGB channels/projected '+name)
 white=max(object_color['white'],key=lambda row:row['n'])['channel_median'];require(min(white)>0 and max(white)==min(white),'white channel semantics')
 black=max(object_color['checker_2_2'],key=lambda row:row['n'])['channel_median'];bright=max(object_color['checker_2_3'],key=lambda row:row['n'])['channel_median'];require(sum(bright)>sum(black),'checkerboard projection/color orientation')
 for name in ['target_near','target_mid','white']:require(all(math.isfinite(r['median_depth_m']) and r['median_depth_m']>0 for r in object_depth[name]),'target finite forward depth '+name)
 require(clip_observations['near_pixels']>0 and clip_observations['far_pixels']>0,'independent clipping controls not observed')
 target_medians=[np.median([r['median_depth_m'] for r in object_depth[name]]) for name in ['target_near','target_mid','white']]
 require(0<target_medians[0]<target_medians[1]<target_medians[2],'known target forward-depth ordering')
 # Full observed ROS CDR stream, paired with recorded actual publication sequence.
 published=list(stream(root,'cloud-published'));received=list(stream(root,'cloud-received'));require(len(published)==len(received)==60,'actual 10Hz ROS cloud delivery completeness')
 source_by_sequence={row['sequence']:(stamp,row,array) for stamp,(row,array) in depth.items()};cloud_metrics=[]
 for (mapping,payload),(observed,wire) in zip(published,received):
  cloud=deserialize_message(wire,PointCloud2);require(deserialize_message(payload,PointCloud2)==cloud,'published/observed cloud fields or arrays differ');require(mapping['source_sequence'] in source_by_sequence,'cloud source mapping missing');source_stamp,source,z=source_by_sequence[mapping['source_sequence']]
  require(mapping['source_sha256']==source['data_sha256'] and mapping['source_sim_ns']==source_stamp,'cloud source identity lost');require(mapping['source_receipt_monotonic_ns']==source['wall_monotonic_ns'],'cloud source receipt identity');eligible=[item for item in source_by_sequence.values() if item[0]<=mapping['publication_sim_ns'] and item[1]['wall_monotonic_ns']<=mapping['wall_monotonic_ns']];require(source_stamp==max(item[0] for item in eligible),'cloud did not select latest received eligible source');require(cloud.header.stamp.sec*1000000000+cloud.header.stamp.nanosec==source_stamp,'fabricated cloud acquisition stamp');require(mapping['source_receipt_monotonic_ns']<=mapping['wall_monotonic_ns'] and source_stamp<=mapping['publication_sim_ns'],'cloud uses future source');require(cloud.header.frame_id=='camera_optical','cloud optical frame');require([cloud.width,cloud.height,cloud.point_step,cloud.row_step,cloud.is_bigendian]==[w,h,12,w*12,False],'cloud layout');require([(f.name,f.offset,f.datatype,f.count) for f in cloud.fields]==[('x',0,7,1),('y',4,7,1),('z',8,7,1)],'cloud fields');xyz=np.frombuffer(cloud.data,dtype='<f4').reshape(h,w,3);finite=np.isfinite(z);require(np.array_equal(xyz[:,:,2][finite],z[finite]),'cloud forward depth changed');require(np.isnan(xyz[~finite]).all() and np.isfinite(xyz[finite]).all(),'cloud invalid-depth mapping');require(cloud.is_dense==bool(finite.all()),'cloud dense metadata')
  K=infos['depth-info']['K'];directions=np.stack([(u+.5-K[2])/K[0],(v+.5-K[5])/K[4],np.ones((h,w))],axis=-1);expected_xyz=(directions*np.where(np.isfinite(z),z,0)[:,:,None]).astype('<f4')
  # Up to one float32 ULP allows expression association; this is representation,
  # not a physical sensor fidelity margin. Independent native ray errors above
  # prevent a self-consistent but geometrically wrong converter becoming oracle.
  delta=abs(xyz[finite].astype(float)-expected_xyz[finite].astype(float));ulp=abs(np.spacing(expected_xyz[finite]));require(np.all(delta<=ulp),'cloud projection/axis reconstruction')
  cloud_metrics.append({'publication_sim_ns':mapping['publication_sim_ns'],'source_sim_ns':source_stamp,'source_sequence':mapping['source_sequence'],'source_age_ns':mapping['publication_sim_ns']-source_stamp,'maximum_conversion_difference_m':float(delta.max())})
 require([m['publication_sim_ns'] for m in cloud_metrics]==list(range(100000000,duration_ns+1,100000000)),'cloud actual simulation publication cadence')
 clocks=[row['sim_ns'] for row,_ in stream(root,'ros-clock')];require(clocks==list(range(10000000,duration_ns+1,10000000)),'actual 100Hz ROS clock delivery')
 native_clock=[ns(row['message']['sim']) for row,_ in stream(root,'native-clock')];require(sorted(set(native_clock))==list(range(0,duration_ns+1,1000000)),'native 1kHz clock coverage')
 return {'schema_version':1,'construction':'valid_descriptive_only','release_gate':'blocked','variant':variant,'condition':condition,'source_revision':json_file(root,'source-state.json')['revision'],'source_dirty':json_file(root,'source-state.json')['dirty_status'],'scope':'independent pinned upstream construction only; no accepted numerical fidelity margins, noise calibration, native performance, viewport or LAN claims','native_cadence':timing,'camera_info':{k:{'K':v['K'],'cadence':v['cadence']} for k,v in infos.items()},'native_clock':cadence(native_clock),'ros_clock':cadence(clocks),'cloud_publication_cadence':cadence([m['publication_sim_ns'] for m in cloud_metrics]),'cloud_source_cadence':cadence([m['source_sim_ns'] for m in cloud_metrics]),'cloud_mapping':cloud_metrics,'occluder_command_vs_native_pose_error_m':distribution(occluder_errors),'frames':frame_metrics,'projected_targets_depth':object_depth,'projected_targets_color':object_color,'output_noise_probe':noise_probe,'noise_limit':'configuration sigma is upstream Gaussian input before documented shader/color conversion; observed RGB8 is quantized, nonlinear and channel-correlated. Frame/pixel samples are not independent trials.','optical_basis':'x right=-bodyY, y down=-bodyZ, z forward=bodyX; TF observed via actual ROS subscription','clipping_controls':clip_observations,'nonfinite_limit':'complete class histograms retained; absent classes are not invented. Depth cloud maps every nonfinite source to NaN XYZ. Clipping boundary residuals descriptive.'}
if __name__=='__main__':
 try:print(json.dumps(check(Path(sys.argv[1])),indent=2,allow_nan=False))
 except Exception as error:print(json.dumps({'construction':'invalid','release_gate':'blocked','reason':str(error)},indent=2));sys.exit(1)
