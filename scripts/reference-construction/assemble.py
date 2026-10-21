#!/usr/bin/env python3
"""Freeze clean source and required inputs; native evidence is verified separately."""
import sys
sys.dont_write_bytecode=True
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
from inputs import required,validate
HERE=Path(__file__).resolve().parent;REPO=HERE.parents[1]
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def save(p,v):p.parent.mkdir(parents=True,exist_ok=True);p.write_text(json.dumps(v,indent=2,allow_nan=False)+'\n')
def assemble(output):
 if subprocess.check_output(['git','status','--porcelain'],cwd=REPO,text=True):raise ValueError('construction source must be clean and committed')
 revision=subprocess.check_output(['git','rev-parse','HEAD'],cwd=REPO,text=True).strip()
 checked=validate(REPO);output.mkdir(parents=True,exist_ok=False)
 paths=subprocess.check_output(['git','ls-files','scripts/reference_common','scripts/reference-construction','scripts/reference-registration','scripts/wheeled-reference','scripts/mechanism-reference','scripts/perception-reference','scripts/resource-reference','fixtures/reference/freefall','fixtures/reference/wheeled','fixtures/reference/mechanism','fixtures/reference/perception','fixtures/reference/resources','fixtures/reference/construction','SPEC.md','ROADMAP.md','docs/product/release-gates.md'],cwd=REPO,text=True).splitlines()
 source=output/'source'
 for name in paths:
  target=source/name;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(REPO/name,target)
 mapping={name:sha(source/name) for name in paths}
 save(source/'construction-source.json',{'schema_version':1,'revision':revision,'files':mapping,'role':'exact committed reconstruction inputs; no enclosing Git repository required'})
 save(output/'input-settings.json',checked)
 for family in ('wheeled','mechanism','perception','resource'):
  origin=REPO/'docs/validation'/(family+'-reference-2026-10-16');destination=output/'historical'/family;destination.mkdir(parents=True)
  for p in origin.glob('*'):
   if p.is_file():shutil.copyfile(p,destination/p.name)
 save(output/'package.json',{'schema_version':1,'kind':'rosm.reference-construction','source_revision':revision,'source_manifest_sha256':sha(source/'construction-source.json'),'profiles':['W1','W2','J1','J2','P1','P2'],'required_inputs':required(),'scientific_claim':'blocked','status':'inputs-frozen; representative execution and complete verification required'})
 print(output)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
 try:assemble(a.output)
 except (ValueError,OSError) as e:print(str(e));sys.exit(1)
