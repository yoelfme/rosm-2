#!/usr/bin/env python3
"""Create honestly blocked, frame-specific proposals bound to actual construction."""
import sys
sys.dont_write_bytecode=True
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess

def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def save(p,v):p.parent.mkdir(parents=True,exist_ok=True);p.write_text(json.dumps(v,indent=2,allow_nan=False)+'\n')
def create(package,analysis,report,native_archive,output):
 output.mkdir(parents=True,exist_ok=False)
 sys.path.insert(0,str(analysis/'scripts/reference-registration'))
 from contract import template,identity
 core=json.loads((package/'package.json').read_text())
 asset_map={p.relative_to(package).as_posix():sha(p) for p in sorted(package.rglob('*')) if p.is_file()}
 analyzer=analysis/'scripts/reference-registration'
 analyzer_map={p.name:sha(p) for p in analyzer.glob('*.py')}
 history=report['history'];exposed=set()
 for family in history.values():
  for trial in family['attempts'].values():
   seed=trial.get('request.json',{}).get('seed')
   if type(seed) is int:exposed.add(seed)
 for trial in report['representatives'].values():exposed.add(trial['request']['seed'])
 source={'archive_sha256':sha(native_archive),'capture_revision':core['source_revision'],'ledger_index_sha256':sha(package.parent/'capture-ledger.json'),'capture_analyzer_sha256':sha(analysis/'scripts/reference-construction/package.py'),'package_lock_sha256':report['package_lock_sha256'],'loaded_library_set_sha256':sha(output.parent/'loaded-libraries.json'),'image_sha256':'c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3'}
 results=[]
 # Each frame has its own draft because schema-v1 has one observation frame.
 groups={
  'wheeled':{'world':[('motion_world_residual','complete-trial trajectory of world pose minus independently prescribed path','m'),('contact_penetration','complete-trial distribution of observed contact depths','m')],'planar':[('scan_range_geometry','complete-trial range residuals and finite/nonfinite classes against analytic intersections','m')],'multi':[('multilayer_cloud_geometry','complete-trial XYZ residuals and classes against independent scan geometry','m')],'chassis':[('imu_noise_timing','complete-trial sensor-local inertial noise and timestamp distribution','m/s2')]},
  'mechanism':{'world':[('mechanism_freefall_contact','complete-trial independent gravity/rest/contact residuals','m')],'joint':[('joint_motion_limit_stop','complete-trial joint trajectory, effort mode, limit and stop response','rad')],'slider':[('slider_motion_limit_stop','complete-trial prismatic trajectory, limit and stop response','m')]},
  'perception':{'camera_optical':[('depth_cloud_projection','complete-trial depth and optical cloud residuals, classes and occlusion against independent rays','m'),('rgb_noise_color','complete-trial RGB channel/color/noise statistics after frozen native conversion','RGB8')],'world':[('camera_frame_timing','complete-trial source stamps, source-to-cloud mapping and rigid frame composition','s')]},
  'resource':{'world':[('resource_discrete_semantics','independent exact geometry topology, resource resolution, nested composition and native entity lifecycle','discrete')]}}
 for name,record in report['representatives'].items():
  req=record['request'];family='resource' if name.startswith('final-resource') else 'wheeled' if req['variant'].startswith('W') else 'mechanism' if req['variant'].startswith('J') else 'perception'
  if family=='resource' and req['case'] not in ('relative','package'):continue
  config=req.get('variant','resource-subset');condition=req.get('condition',req['case'] if 'case' in req else 'unknown')
  duration=60 if family=='wheeled' else 20 if family=='mechanism' else 6 if family=='perception' else 4
  for frame,metrics in groups[family].items():
   draft=template();body=draft['body'];body['source']=source;body['profile']={'id':'construction-v1-'+config,'configuration':config,'condition':condition,'assets':asset_map};body['analyzer']={'id':'generic-registration-proposals-v1','sources':analyzer_map}
   body['observation']={'frame':frame,'length_unit':'m','time_unit':'s','sample_unit':'whole-trial','step_ns':1000000,'settling_s':0,'measurement_start_s':.001,'measurement_end_s':duration,'alignment':'absolute simulation stamps; no fitted time shift; construction window only','precision':'native JSON doubles and retained float32/RGB8 source arrays; method-specific precision remains a proposal'}
   body['trial_plan']={'independent_seeds':[],'repeat_seed':req['seed'],'repeat_count':3,'held_out_seeds':[],'previously_exposed_seeds':sorted(exposed)}
   body['metrics']=[{'id':key,'formula':formula,'unit':unit,'frame':frame,'sample_unit':'whole-trial','engineering_limit':None,'margin':None,'anticipated_effect':None,'design':None} for key,formula,unit in metrics]
   body['multiplicity']['family']=[m['id'] for m in body['metrics']];draft['registration_id']=identity(body);draft['approval_claims']=[]
   path=output/(name+'-'+frame+'.json');save(path,draft)
   before={str(p.relative_to(analysis)):sha(p) for p in analysis.rglob('*') if p.is_file()}
   command=[sys.executable,str(analyzer/'cli.py'),'validate-draft',str(path),'--profile-root',str(package),'--analyzer-root',str(analyzer)]
   run=subprocess.run(command,capture_output=True,text=True)
   after={str(p.relative_to(analysis)):sha(p) for p in analysis.rglob('*') if p.is_file()}
   if before!=after:raise ValueError('generic validation mutated frozen analysis source')
   if run.returncode!=2:raise ValueError('draft failed: '+run.stdout+run.stderr)
   response=json.loads(run.stdout)
   if response['scientific_claim']!='blocked' or response['analysis']!='not_run':raise ValueError('draft exceeded proposal scope')
   results.append({'draft':path.name,'registration_id':draft['registration_id'],'argv':command,'exit':run.returncode,'response':response,'source_inventory_unchanged':True})
 save(output/'validation-results.json',results)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for key in ('package','analysis','report','native-archive','output'):p.add_argument('--'+key,type=Path,required=True)
 a=p.parse_args();create(a.package,a.analysis,json.loads(a.report.read_text()),a.native_archive,a.output)
