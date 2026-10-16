#!/usr/bin/env python3
"""One immutable resource construction attempt in the pinned upstream container."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import time
HERE=Path(__file__).resolve().parent;REPO=HERE.parents[1]
IMAGE='sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3'
def save(p,v):p.write_text(json.dumps(v,indent=2)+'\n')
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);p.add_argument('--case',choices=['relative','package','missing-mesh','broken-material','missing-texture','unsupported-joint'],required=True);a=p.parse_args();out=a.output.resolve();out.mkdir(parents=True,exist_ok=False)
 shutil.copytree(HERE,out/'source',ignore=shutil.ignore_patterns('__pycache__'));shutil.copytree(REPO/'fixtures/reference/resources/project',out/'original-project')
 save(out/'source-state.json',{'revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=REPO,text=True).strip(),'dirty_status':subprocess.check_output(['git','status','--short'],cwd=REPO,text=True)})
 save(out/'request.json',{'case':a.case,'seed':43,'simulation_iterations':4000,'original_project_path':'/evidence/original-project','relocated_project_path':'/evidence/relocated/install/share/resource_fixture','host_original_path':str(REPO/'fixtures/reference/resources/project'),'role':'reference construction only'})
 name='rosm-issue43-'+str(time.time_ns());command=['docker','run','--rm','--name',name,'--label','rosm.task=issue43','--network','none','--env','GZ_PARTITION='+name,'--env','HOME=/evidence/home','--mount',f'type=bind,src={out},dst=/evidence','--mount',f'type=bind,src={out / "source"},dst=/source,readonly',IMAGE,'bash','-lc','source /opt/ros/jazzy/setup.bash && python3 /source/container.py']
 save(out/'host.json',{'os':platform.platform(),'arch':platform.machine(),'image':IMAGE,'argv':command});status=1
 try:
  with (out/'container.log').open('wb') as log:status=subprocess.run(command,stdout=log,stderr=subprocess.STDOUT,timeout=300).returncode
 except Exception as e:
  save(out/'launcher-error.json',{'reason':str(e)});subprocess.run(['docker','stop','--time','5',name],capture_output=True)
 finally:
  save(out/'attempt.json',{'status':'completed' if status==0 else 'failed','launcher_exit':status,'scientific_claim':'blocked; construction only'})
  save(out/'index.json',{'schema_version':1,'kind':'resource-reference-construction','artifacts':[{'path':p.relative_to(out).as_posix(),'bytes':p.stat().st_size,'sha256':hashlib.sha256(p.read_bytes()).hexdigest()} for p in sorted(out.rglob('*')) if p.is_file()]})
 print(out);return status
if __name__=='__main__':sys.exit(main())
