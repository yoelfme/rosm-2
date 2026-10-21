#!/usr/bin/env python3
"""Rebuild every accepted generated input in an empty destination from frozen source."""
import sys
sys.dont_write_bytecode=True
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
from inputs import required

def digest(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def reconstruct(source,output):
 output.mkdir(parents=True,exist_ok=False);results=[]
 for family,names in required().items():
  original=source/'fixtures/reference'/family;out=output/family
  if family=='resources':command=[sys.executable,str(source/'scripts/resource-reference/generate.py'),'--output',str(out/'project')]
  else:
   out.mkdir()
   for name in ('LICENSE','engine-contract.json'):shutil.copyfile(original/name,out/name)
   command=[sys.executable,str(source/'scripts'/(family+'-reference')/'generate.py'),*(['--output'] if family=='perception' else []),str(out)]
  run=subprocess.run(command,capture_output=True,text=True)
  if family=='resources':shutil.copyfile(original/'README.md',out/'README.md')
  actual={p.relative_to(out).as_posix() for p in out.rglob('*') if p.is_file()}
  valid=run.returncode==0 and actual==set(names) and all(digest(original/n)==digest(out/n) for n in names)
  results.append({'family':family,'argv':command,'exit':run.returncode,'stdout':run.stdout,'stderr':run.stderr,'files':len(actual),'byte_identical':valid})
  if not valid:raise ValueError('clean reconstruction failed: '+json.dumps(results))
 return results
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('source',type=Path);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
 try:print(json.dumps(reconstruct(a.source,a.output),indent=2))
 except (ValueError,OSError) as e:print(json.dumps({'error':str(e)}));sys.exit(1)
