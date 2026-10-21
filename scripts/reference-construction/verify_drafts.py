#!/usr/bin/env python3
"""Join blocked proposal identities to the independently checked native archive."""
import sys
sys.dont_write_bytecode=True
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from archive import file_identity,verify as verify_archive
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/'reference-registration'))
from contract import template,identity

def load(path):return json.loads(path.read_text())
def need(ok,message):
 if not ok:raise ValueError(message)
def sha(path):return file_identity(path)[1]
def files(root):
 need(not any(p.is_symlink() for p in root.rglob('*')),'unsafe proposal dependency symlink')
 return {p.relative_to(root).as_posix():sha(p) for p in root.rglob('*') if p.is_file()}
def verify(package,artifacts,drafts,native_archive,native_index):
 pins=load(HERE/'accepted-analysis-inputs.json')
 need(sha(native_index)==pins['native_index_sha256'],'native archive index differs')
 need(sha(native_archive)==pins['native_archive_sha256'],'native archive differs')
 for name,digest in pins['artifacts'].items():need(sha(artifacts/name)==digest,'verified proposal dependency differs: '+name)
 report=load(artifacts/'construction-report.json');index=load(native_index)
 profile=files(package);archived={e['path'][len('package-v3/'):]:e['sha256'] for e in index['members'] if e['path'].startswith('package-v3/')}
 need(profile==archived,'proposal profile differs from frozen native archive')
 analyzer=HERE.parent/'reference-registration';analyzer_map={p.name:sha(p) for p in analyzer.glob('*.py')}
 expected={};frames={'wheeled':['world','planar','multi','chassis'],'mechanism':['world','joint','slider'],'perception':['camera_optical','world'],'resource':['world']}
 exposed=set(template()['body']['trial_plan']['previously_exposed_seeds'])
 for history in report['history'].values():
  for trial in history['attempts'].values():
   seed=trial.get('request.json',{}).get('seed')
   if type(seed) is int:exposed.add(seed)
 for name,record in report['representatives'].items():
  req=record['request'];family=record['family'];exposed.add(req['seed'])
  if family=='resource' and req['case'] not in ('relative','package'):continue
  for frame in frames[family]:expected[name+'-'+frame+'.json']=(record,frame)
 need({p.name for p in drafts.iterdir()}==set(expected)|{'validation-results.json'},'complete blocked proposal inventory differs')
 results=[];before=files(HERE.parents[1])
 for name,(record,frame) in expected.items():
  draft=load(drafts/name);body=draft['body'];req=record['request']
  source={'archive_sha256':pins['native_archive_sha256'],'capture_revision':record['source_revision'],'ledger_index_sha256':pins['artifacts']['capture-ledger.json'],'capture_analyzer_sha256':sha(HERE/'package.py'),'package_lock_sha256':report['package_lock_sha256'],'loaded_library_set_sha256':pins['artifacts']['loaded-libraries.json'],'image_sha256':'c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3'}
  need(body['source']==source,'draft source provenance differs: '+name)
  config=req.get('variant','resource-subset');condition=req.get('condition',req.get('case'))
  need(body['profile']=={'id':'construction-v1-'+config,'configuration':config,'condition':condition,'assets':profile},'draft profile binding differs')
  need(body['analyzer']=={'id':'generic-registration-proposals-v1','sources':analyzer_map},'draft analyzer binding differs')
  duration={'wheeled':60,'mechanism':20,'perception':6,'resource':4}[record['family']]
  observation={'frame':frame,'length_unit':'m','time_unit':'s','sample_unit':'whole-trial','step_ns':1000000,'settling_s':0,'measurement_start_s':.001,'measurement_end_s':duration,'alignment':'absolute simulation stamps; no fitted time shift; construction window only','precision':'native JSON doubles and retained float32/RGB8 source arrays; method-specific precision remains a proposal'}
  need(body['observation']==observation,'complete draft observation differs from construction')
  need(body['trial_plan']=={'independent_seeds':[],'repeat_seed':req['seed'],'repeat_count':3,'held_out_seeds':[],'previously_exposed_seeds':sorted(exposed)},'draft invented or omitted trial-plan evidence')
  need(not draft['approval_claims'] and all(m[k] is None for m in body['metrics'] for k in ('engineering_limit','margin','anticipated_effect','design')),'construction draft contains scientific parameters or approvals')
  need(draft['registration_id']==identity(body),'draft identity differs')
  command=[sys.executable,str(analyzer/'cli.py'),'validate-draft',str(drafts/name),'--profile-root',str(package),'--analyzer-root',str(analyzer)]
  run=subprocess.run(command,capture_output=True,text=True);need(run.returncode==2,'generic proposal boundary failed: '+run.stdout+run.stderr)
  response=json.loads(run.stdout);need(response['scientific_claim']=='blocked' and response['analysis']=='not_run','proposal exceeded construction scope')
  results.append({'draft':name,'registration_id':draft['registration_id'],'exit':run.returncode,'scientific_claim':'blocked','analysis':'not_run'})
 need(files(HERE.parents[1])==before,'proposal checking mutated frozen source')
 archive=verify_archive(native_archive,index)
 return {'construction':'READY FOR CALIBRATION','scientific_claim':'blocked','proposals':results,'native_archive':archive,'source_inventory_unchanged':True,'scope':'exact source/archive/profile/ledger/analyzer bindings and schema-valid proposals; no numerical analysis or approval'}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for key in ('package','artifacts','drafts','native-archive','native-index'):p.add_argument('--'+key,type=Path,required=True)
 a=p.parse_args()
 try:print(json.dumps(verify(a.package,a.artifacts,a.drafts,a.native_archive,a.native_index),indent=2))
 except (OSError,ValueError,KeyError,TypeError) as error:print(json.dumps({'construction':'invalid','scientific_claim':'blocked','error':str(error)}));sys.exit(1)
