#!/usr/bin/env python3
"""Execute a moved supervisor with an explicit and executable-relative asset tree.
The canary is a protocol fixture, not a claim of native ROS/package qualification.
"""
import argparse,hashlib,json,os,queue,shutil,subprocess,sys,threading,time
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();out=a.output.resolve();out.mkdir(parents=True,exist_ok=False)
app=out/'moved application ñ';(app/'bin').mkdir(parents=True);binary=app/'bin/rosm-supervisor';shutil.copyfile(a.binary,binary);binary.chmod(0o755)
assets=out/'explicit assets ñ'
for base in [app,assets]:
 for child in ['workers/reset','workers/harmonic','scripts','runtime-inputs']: (base/child).mkdir(parents=True)
 (base/'workers/ros_observer.py').write_text('''import hashlib,json,signal,sys,time\nfrom pathlib import Path\nc=json.loads(Path(sys.argv[1]).read_text());Path(c['selection']['cwd'],'selected-worker.json').write_text(json.dumps({'worker':__file__}))\nidentity=c['identity'];started=time.monotonic_ns()\nsignal.signal(signal.SIGINT,lambda *_:sys.exit(0))\nprint(json.dumps({'type':'hello','major':1,'minor':0,'role':'ros_observer','identity':identity,'operations':['graph','sample','list_parameters','get_parameters','set_parameters','set_parameters_atomically','get_lifecycle_state','get_available_transitions','change_lifecycle_state'],'dependencies':{'runtime_lock_sha256':c['effective']['runtime_lock_sha256']}}),flush=True)\nwhile True:\n print(json.dumps({'type':'heartbeat','stamp':{'identity':identity,'origin':'ros_observer','observed_ns':time.monotonic_ns()-started,'simulation_ns':None}}),flush=True);time.sleep(.1)\n''')
 # Root validation needs layout, while each actual entrypoint is checked on use.
 (base/'workers/workspace_program.py').write_text('# selected workspace program asset\n')
 (base/'workers/workspace_operation.py').write_text('# selected workspace operation asset\n')
prefix=out/'metadata-only-runtime'
for child in ['bin','conda-meta','lib/python3.12/site-packages/rclpy']:(prefix/child).mkdir(parents=True)
(prefix/'bin/python').symlink_to(sys.executable);(prefix/'lib/librmw_fastrtps_cpp.dylib').write_bytes(b'inert metadata; not loaded by canary')
lock=out/'runtime.lock';lock.write_text('version: 6\n')
(out/'provenance.json').write_text(json.dumps({'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'input_binary':str(a.binary.resolve()),'source_revision':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'fixture':'Copied supervisor and explicit/executable-relative canary assets; fake runtime is inert metadata and actual Python only; no ROS claim.'},indent=2))
results=[]
for case,explicit,expected in [('explicit',str(assets),assets),('relative',None,app),('invalid',str(out/'missing assets'),None)]:
 directory=out/case;directory.mkdir();selection={'runtime_prefix':str(prefix),'runtime_lock':str(lock),'overlays':[],'domain':86,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':str(directory),'context_generation':1,'run':None};source=directory/'selection.json';source.write_text(json.dumps(selection))
 env=dict(os.environ);env.pop('ROSM_REPOSITORY',None)
 if explicit is not None:env['ROSM_REPOSITORY']=explicit
 stderr=(directory/'stderr').open('wb');process=subprocess.Popen([str(binary),'ros-context',str(source),str(directory/'evidence')],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=stderr)
 events=[];q=queue.Queue()
 def consume(proc=process,dest=directory,received=events,queue_=q):
  with (dest/'events.jsonl').open('wb') as log:
   for line in proc.stdout:
    log.write(line);log.flush();data=json.loads(line);received.append(data);queue_.put(data)
 thread=threading.Thread(target=consume,daemon=True);thread.start();deadline=time.monotonic()+15;ready=False
 while time.monotonic()<deadline:
  try: item=q.get(timeout=.1)
  except queue.Empty:
   if process.poll() is not None:break
   continue
  if item['event']['type']=='ready':ready=True;break
 if ready:process.stdin.write(b'{"type":"stop"}\n');process.stdin.flush()
 elif process.poll() is None:process.stdin.close()
 process.wait(timeout=12);thread.join(timeout=2);stderr.close()
 marker=directory/'selected-worker.json';actual=json.loads(marker.read_text())['worker'] if marker.exists() else None
 result={'case':case,'ready':ready,'exit':process.returncode,'selected_worker':actual,'expected_worker':str(expected/'workers/ros_observer.py') if expected else None};results.append(result);(out/'result.json').write_text(json.dumps(results,indent=2)+'\n');print(json.dumps(result),flush=True)
 if expected:
  assert ready and actual==str(expected/'workers/ros_observer.py') and process.returncode==0,result
  cleanup=json.loads((directory/'evidence/supervisor/cleanup.json').read_text());assert cleanup['complete']
 else:
  assert not ready and actual is None and process.returncode!=0,result
  assert 'asset' in (directory/'stderr').read_text().lower(), 'invalid explicit root must fail without checkout fallback'
