"""Aggregate construction seam, stricter than generic registration file validation."""
import gzip
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import xml.etree.ElementTree as ET
from inputs import validate,required,source_fields
from history import PINS,file_digest,verify as verify_history
from effective import validate as effective_settings
from check import observations,need,load
sys.path.insert(0,str(Path(__file__).resolve().parent.parent))
from reference_common.integrity import verify_capture

def manifest_files(source):
 m=load(source/'construction-source.json')
 need(not any(p.is_symlink() for p in source.rglob('*')),'unsafe source symlink')
 actual={p.relative_to(source).as_posix() for p in source.rglob('*') if p.is_file()}-{'construction-source.json'}
 need(actual==set(m['files']),'frozen source file inventory differs')
 for name,sha in m['files'].items():
  path=source/name;need(not path.is_symlink() and path.resolve().is_relative_to(source.resolve()),'unsafe source path')
  need(file_digest(path)==sha,'frozen source bytes differ: '+name)
 return m

def check_capture_source(capture,family,source,manifest):
 index=verify_capture(capture);state=load(capture/'source-state.json')
 catalog=load(Path(__file__).with_name('accepted-source-versions.json'))
 need(state['revision'] in catalog and state['dirty_status']=='','representative source revision/clean state differs')
 need(file_digest(capture/'construction-source.json')==catalog[state['revision']]['manifest_sha256'],'capture frozen source identity differs')
 executed=load(capture/'construction-source.json')
 need(executed['revision']==state['revision'],'executed manifest revision differs')
 for name,sha in manifest['files'].items():
  family_prefix='scripts/'+family+'-reference/';common_prefix='scripts/reference_common/'
  if name.startswith(family_prefix):target=capture/'source'/name[len(family_prefix):]
  elif name.startswith(common_prefix):target=capture/'source/reference_common'/name[len(common_prefix):]
  else:continue
  need(executed['files'].get(name)==sha,'family/shared source changed across versions: '+name)
  need(file_digest(target)==sha,'executed source snapshot differs: '+name)
 request=load(capture/'request.json')
 if family!='resource':
  variant=request['variant'];condition=request.get('condition',request.get('case'))
  expected=source/'fixtures/reference'/family
  for old,new in [(variant+'-'+condition+'.sdf','world.sdf'),(variant+('-'+condition if family=='perception' else '')+'.json','profile.json'),('engine-contract.json','engine-contract.json')]:need(file_digest(expected/old)==file_digest(capture/new),'capture profile differs: '+old)
 else:
  # Missing-resource negative controls deliberately mutate the relocated copy.
  for name in required()['resources']:
   if name.startswith('project/'):
    need(load(capture/'relocation.json')['source_hashes_before_move']['/evidence/original-project/'+name[8:]]==file_digest(source/'fixtures/reference/resources'/name),'original resource project differs: '+name)
 return index

def expected_matrix():
 rows={}
 for family,prefix in [('wheeled','W'),('mechanism','J')]:
  for i in (1,2):rows['final-'+prefix+str(i)+'-motion']=(family,{'variant':prefix+str(i),'case':'motion'})
 for variant in ('P1','P2'):
  for condition in ('noise','deterministic'):rows['final-'+variant+'-'+condition]=('perception',{'variant':variant,'condition':condition})
 for case in ('relative','package','missing-mesh','broken-material','missing-texture','unsupported-joint'):rows['final-v3-resource-'+case]=('resource',{'case':case})
 return rows

def verify(package,captures,archive_paths,run_checkers=True):
 core=load(package/'package.json');source=package/'source';manifest=manifest_files(source)
 need(core['source_revision']==manifest['revision'] and core['source_manifest_sha256']==file_digest(source/'construction-source.json'),'package source binding differs')
 need(core['profiles']==['W1','W2','J1','J2','P1','P2'] and core['required_inputs']==required(),'aggregate required inventory differs')
 catalog=load(Path(__file__).with_name('accepted-source-versions.json'))
 need(manifest['revision'] in catalog and catalog[manifest['revision']]['version']=='v3' and file_digest(source/'construction-source.json')==catalog[manifest['revision']]['manifest_sha256'],'final construction source pin differs')
 inputs=validate(source)
 matrix=expected_matrix();reports={};libraries={};lock_hash=None;ledger=[]
 actual={p.name for p in captures.iterdir() if p.is_dir()}
 retained={'attempt-001-P1-noise','final-resource-relative','final-resource-package'}|{'final-v2-resource-'+case for case in ('relative','package','missing-mesh','broken-material','missing-texture','unsupported-joint')}
 need(actual==set(matrix)|retained,'complete issue45 attempt inventory differs: '+str(actual^(set(matrix)|retained)))
 history=verify_history(package,archive_paths)
 pins=load(Path(__file__).with_name('accepted-captures.json'))
 need(set(pins)==actual,'frozen capture index inventory differs')
 # Every attempt directory is indexed, including early, failed and superseded work.
 for path in sorted(captures.iterdir()):
  need(path.is_dir(),'undeclared capture-root file')
  need(file_digest(path/'index.json')==pins[path.name]['index_sha256'],'frozen original attempt index differs: '+path.name)
  need(load(path/'attempt.json')['launcher_exit']==pins[path.name]['launcher_exit'] and load(path/'source-state.json')['revision']==pins[path.name]['source_revision'],'original attempt status/source differs: '+path.name)
  verify_capture(path);ledger.append({'id':path.name,'index_sha256':file_digest(path/'index.json'),'attempt':load(path/'attempt.json'),'source':load(path/'source-state.json')})
 for name,(family,fields) in matrix.items():
  capture=captures/name;check_capture_source(capture,family,source,manifest);request=load(capture/'request.json')
  need(all(request.get(k)==v for k,v in fields.items()),'representative identity differs: '+name)
  expected_exit=1 if family=='resource' and fields['case']=='missing-mesh' else 0
  need(load(capture/'attempt.json')['launcher_exit']==expected_exit,'original attempt exit differs: '+name)
  command=[sys.executable,str(source/'scripts'/(family+'-reference')/'check.py'),*(['capture'] if family=='resource' else []),str(capture)]
  result=subprocess.run(command,capture_output=True,text=True) if run_checkers else None
  if result:need(result.returncode==0,'native construction checker failed '+name+': '+result.stdout+result.stderr)
  report={'family':family,'source_revision':load(capture/'source-state.json')['revision'],'source_manifest_sha256':file_digest(capture/'construction-source.json'),'executed_family_and_shared_bytes_match_final_source':True,'request':request,'check_command':command,'checker_exit':result.returncode if result else None,'checker_stdout':result.stdout if result else None,'checker_stderr':result.stderr if result else None}
  if family in ('wheeled','perception') or (family=='resource' and fields['case'] in ('relative','package','broken-material','missing-texture')):report['observations']=observations(capture,family)
  if family=='resource' and fields['case']!='unsupported-joint':
   finalization=load(capture/'image-finalization.json');need(finalization['streams_closed'] is True and not finalization['errors'] and finalization['received_counts']==load(capture/'counts.json'),'resource streams were not finalized')
   report['image_finalization']=finalization
  report['effective_settings']=effective_settings(capture,family,request)
  loaded_path=capture/('loaded-library-identities.json' if family=='resource' else 'loaded-libraries.json')
  if loaded_path.exists():
   loaded=load(loaded_path)
   for path,sha in loaded.items():
    if path.startswith(('/evidence/','/tmp/')):continue
    need(path not in libraries or libraries[path]==sha,'shared dependency changed: '+path);libraries[path]=sha
  package_lock=capture/'packages.lock.tsv'
  if package_lock.exists():
   sha=file_digest(package_lock);need(lock_hash is None or lock_hash==sha,'package lock differs across captures');lock_hash=sha
  reports[name]=report
 need(load(captures/'final-resource-package/attempt.json')['launcher_exit']==1 and load(captures/'final-resource-package/result.json')['status']=='failed','original transient-snapshot failure relabeled')
 # Named plugins are tied to actual loaded library paths rather than declarations alone.
 for plugin in ('physics','user-commands','scene-broadcaster','sensors','imu','contact','diff-drive','joint-state-publisher','joint-controller'):
  need(any('libgz-sim8-'+plugin+'-system.so.8.15.0' in path for path in libraries),'required native system binary missing: '+plugin)
 return {'construction':'READY FOR CALIBRATION','scientific_claim':'blocked','source_revision':manifest['revision'],'history':history,'attempt_ledger':ledger,'representatives':reports,'loaded_libraries':libraries,'package_lock_sha256':lock_hash,'input_profiles':inputs['profiles'],'scope':'complete reference construction and representative execution; calibration, approved limits, numerical methods, power and human approvals absent; G1-G7 remain blocked'}
