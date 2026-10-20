#!/usr/bin/env python3
"""Public CLI proof: a normal, fast-daemonizing program retains private ownership."""
import argparse, hashlib, json, os, signal, subprocess, time
from pathlib import Path
p=argparse.ArgumentParser()
for name in ['workspace','selection','build','binary','output']:p.add_argument('--'+name,type=Path,required=True)
a=p.parse_args()
for name,value in vars(a).items():setattr(a,name,value.resolve())
a.output.mkdir(parents=True,exist_ok=False)
root=Path(__file__).resolve().parents[1]
source=a.workspace/'src/ordinary_program/fast_daemon.py'
marker=a.output/'daemon.json'
source.write_text('''import os,sys
if os.fork(): os._exit(0)
os.setsid()
if os.fork(): os._exit(0)
os.execv(sys.executable,[sys.executable,'-I','-B','-c',"import os,json,time,pathlib;pathlib.Path(os.environ['DAEMON_RECEIPT']).write_text(json.dumps({'pid':os.getpid(),'token_present':bool(os.environ.get('ROSM_OWNERSHIP_TOKEN'))}));time.sleep(120)"])
'''.replace("import os,sys", "import os,sys\nos.environ['DAEMON_RECEIPT']="+repr(str(marker))))
command=[str(a.binary),'run',str(a.workspace),str(a.selection),str(a.build),str(a.output/'run'),str(source)]
(a.output/'provenance.json').write_text(json.dumps({'revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip(),'working_tree':subprocess.check_output(['git','status','--short'],cwd=root,text=True),'command':command,'binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest()},indent=2))
owner=None;pid=None
try:
 with (a.output/'stdout').open('w') as out,(a.output/'stderr').open('w') as err:
  owner=subprocess.Popen(command,stdin=subprocess.PIPE,stdout=out,stderr=err)
  deadline=time.monotonic()+20
  while not marker.exists() and time.monotonic()<deadline:time.sleep(.02)
  assert marker.exists(),'daemon did not execute'
  receipt=json.loads(marker.read_text());pid=receipt['pid']
  assert receipt['token_present'],'private ownership token lost before ordinary subprocess'
  owner_status=owner.wait(timeout=15)
  assert json.loads((a.output/'run/exit.json').read_text())['returncode']==0,'selected parent did not exit normally'
  state=subprocess.run(['/bin/ps','-o','stat=','-p',str(pid)],capture_output=True,text=True).stdout.strip()
  assert not state or state.startswith('Z'),'daemon survived normal program completion'
  cleanup=json.loads((a.output/'run/supervisor/cleanup.json').read_text());assert cleanup['complete']
  token=json.loads((a.output/'run/supervisor/ownership.json').read_text())['marker']
  for name in ['command.json','context.json','launch.json','operation.json','program.json','stdout.log','stderr.log']:
   assert token not in (a.output/'run'/name).read_text(),name
  (a.output/'result.json').write_text(json.dumps({'passed':['private inherited ownership','fast setsid double-fork exec','normal exit cleans daemon','complete cleanup receipt','no token in public metadata/output']}))
finally:
 if owner and owner.poll() is None:owner.kill();owner.wait()
 if pid:
  try:os.kill(pid,signal.SIGKILL)
  except ProcessLookupError:pass
print(a.output)
