#!/usr/bin/env python3
"""Resealed counterexamples at the public checker using an actual native capture."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
p=argparse.ArgumentParser(description=__doc__);p.add_argument('capture',type=Path);p.add_argument('--missing-mesh',type=Path);args=p.parse_args()
checker=Path(__file__).resolve().with_name('check.py')
def check(path):return subprocess.run([sys.executable,str(checker),'capture',str(path)],capture_output=True,text=True)
def seal(root):
 index=json.loads((root/'index.json').read_text())
 for e in index['artifacts']:
  data=(root/e['path']).read_bytes();e.update(bytes=len(data),sha256=hashlib.sha256(data).hexdigest())
 (root/'index.json').write_text(json.dumps(index))
valid=check(args.capture);assert valid.returncode==0,valid.stdout+valid.stderr
for name in ['nested-pose','create-missing','raw-state-bool','raw-state-empty','image-omission']:
 with tempfile.TemporaryDirectory() as tmp:
  root=Path(tmp)/'capture';shutil.copytree(args.capture,root)
  if name=='nested-pose':
   path=root/'native/initial-state.json';state=json.loads(path.read_text())
   for e in state['entities']:
    if e['scoped_name'].endswith('outer::nested::body'):e['world_position_m'][0]+=.1
   path.write_text(json.dumps(state))
  elif name=='create-missing':
   path=root/'native/created-state.json';state=json.loads(path.read_text());state['entities']=[e for e in state['entities'] if e['name']!='runtime_box'];path.write_text(json.dumps(state))
  elif name.startswith('raw-state'):
   path=root/'native/states.jsonl.gz';states=[json.loads(x) for x in gzip.open(path,'rt')]
   if name=='raw-state-empty':states=[]
   else:states[-1]['entities'][0]['id']=True
   with gzip.open(path,'wt') as f:
    for state in states:f.write(json.dumps(state)+'\n')
  else:
   path=root/'native/images.jsonl.gz';lines=gzip.open(path,'rt').readlines()
   with gzip.open(path,'wt') as f:f.writelines(lines[1:])
  seal(root);r=check(root);assert r.returncode==1,name+': '+r.stdout+r.stderr
  print(name+': rejected')
print('Actual native capture accepted; five resealed semantic counterexamples rejected')
if args.missing_mesh:
 valid=check(args.missing_mesh);assert valid.returncode==0,valid.stdout+valid.stderr
 assert json.loads(valid.stdout)['original_attempt_status']=='failed'
 for name in ['missing-mesh-no-diagnostic','missing-mesh-relabeled-positive']:
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)/'capture';shutil.copytree(args.missing_mesh,root)
   if name=='missing-mesh-no-diagnostic':(root/'native/engine.log').write_text('Native process exited with code zero.\n')
   else:
    path=root/'request.json';request=json.loads(path.read_text());request['case']='relative';path.write_text(json.dumps(request))
   seal(root);r=check(root);assert r.returncode==1,name+': '+r.stdout+r.stderr
   print(name+': rejected')
 print('Missing-mesh native failure diagnosed; two resealed false-success counterexamples rejected')
