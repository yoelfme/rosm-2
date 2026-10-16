#!/usr/bin/env python3
"""Capture one immutable J1/J2 reference attempt, preserving failed attempts."""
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
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);p.add_argument('--variant',choices=['J1','J2'],required=True);p.add_argument('--case',choices=['motion','stop','limits','pendulum','freefall'],required=True);p.add_argument('--seed',type=int,required=True);p.add_argument('--abort-after-steps',type=int,default=0);a=p.parse_args()
 if not 0<=a.seed<=4294967295:p.error('uint32 seed required')
 planned={'motion':20000,'stop':10000,'limits':10000,'pendulum':8000,'freefall':1200}[a.case]
 if a.abort_after_steps and not 0<a.abort_after_steps<planned:p.error('abort steps must precede planned completion')
 out=a.output.resolve();out.mkdir(parents=True,exist_ok=False);source=out/'source';shutil.copytree(HERE,source,ignore=shutil.ignore_patterns('__pycache__'))
 assets=REPO/'fixtures/reference/mechanism';shutil.copyfile(assets/f'{a.variant}-{a.case}.sdf',out/'world.sdf');shutil.copyfile(assets/f'{a.variant}.json',out/'profile.json');shutil.copyfile(assets/'engine-contract.json',out/'engine-contract.json')
 save(out/'source-state.json',{'revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=REPO,text=True).strip(),'dirty_status':subprocess.check_output(['git','status','--short'],cwd=REPO,text=True),'source_snapshot':'exact source directory hashed in index, revision may precede ongoing work'})
 req={'variant':a.variant,'case':a.case,'seed':a.seed,'planned_iterations':planned,'iterations':a.abort_after_steps or planned,'aborted':bool(a.abort_after_steps),'warmup_sim_s':0,'transport_warmup_paused_wall_s':2};save(out/'request.json',req)
 name='rosm-issue41-'+str(time.time_ns());command=['docker','run','--rm','--name',name,'--label','rosm.task=issue41','--network','none','--env','GZ_PARTITION='+name,'--env','HOME=/evidence/home','--mount',f'type=bind,src={out},dst=/evidence','--mount',f'type=bind,src={source},dst=/source,readonly',IMAGE,'bash','-lc','source /opt/ros/jazzy/setup.bash && python3 /source/container.py']
 save(out/'environment.json',{'image':IMAGE,'host_os':platform.platform(),'host_arch':platform.machine(),'role':'independent upstream reference construction, not native performance, candidate fidelity, or LAN peer','clock_domains':{'host':'Python monotonic duration only','container':'Linux CLOCK_MONOTONIC receipt/truth wall stamps','simulation':'Gazebo header/UpdateInfo simTime; no host epoch alignment'},'command':command})
 status=1
 try:
  with (out/'container.log').open('wb') as log:status=subprocess.run(command,stdout=log,stderr=subprocess.STDOUT,timeout=600).returncode
 except Exception as e:save(out/'launcher-error.json',{'reason':str(e)});subprocess.run(['docker','stop','--time','5',name],capture_output=True)
 finally:
  save(out/'attempt.json',{'status':'aborted' if a.abort_after_steps else 'completed' if status==0 else 'failed','launcher_exit':status,'construction_acceptance':'pending checker','release_gate':'blocked; no calibrated margins or candidate comparison'})
  artifacts=[]
  for path in sorted(out.rglob('*')):
   if path.is_file():artifacts.append({'path':path.relative_to(out).as_posix(),'bytes':path.stat().st_size,'sha256':hashlib.sha256(path.read_bytes()).hexdigest()})
  save(out/'index.json',{'schema_version':1,'kind':'mechanism-reference-construction','artifacts':artifacts})
 print(out)
 return status
if __name__=='__main__':sys.exit(main())
