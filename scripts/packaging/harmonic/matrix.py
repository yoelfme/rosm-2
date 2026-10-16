#!/usr/bin/env python3
"""Move one artifact and exercise its public entrypoint with development reads denied."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys

HERE=Path(__file__).resolve().parent
p=argparse.ArgumentParser();p.add_argument('--assembly',required=True,type=Path);p.add_argument('--output',required=True,type=Path);p.add_argument('--deny-source',required=True,type=Path);p.add_argument('--denied-probe',required=True,type=Path);p.add_argument('--user-payload-root',required=True,type=Path);p.add_argument('--case',choices=['versions','native','all'],default='all');a=p.parse_args()
a.assembly=a.assembly.resolve();a.output=a.output.resolve();a.output.mkdir(parents=True,exist_ok=False)
manifest=json.loads((a.assembly/'release.json').read_text());payload=a.assembly/manifest['payload_version'];original=payload
profile=a.output/'denied-prefixes.sb'
denied=[str(a.deny_source.resolve()),'/opt/homebrew','/usr/local','/Library/Frameworks/Python.framework']
shared=[str(Path.home()/'.gz'),str(Path.home()/'.ignition'),str(Path.home()/'Library/Caches/gz')]
profile.write_text('(version 1)\n(allow default)\n(deny file-read* '+' '.join('(subpath '+json.dumps(v)+')' for v in denied)+')\n(deny file-write* '+' '.join('(subpath '+json.dumps(v)+')' for v in shared)+')\n')
prefix=['/usr/bin/sandbox-exec','-f',str(profile)]
control=prefix+['/bin/cat',str(a.denied_probe.resolve())]
r=subprocess.run(control,capture_output=True,text=True,cwd=a.output)
(a.output/'denial-control.json').write_text(json.dumps({'argv':control,'returncode':r.returncode,'stdout':r.stdout,'stderr':r.stderr},indent=2)+'\n')
assert r.returncode!=0 and 'Operation not permitted' in r.stderr
results=[]
try:
    cases=[('intended',a.user_payload_root.expanduser()/manifest['payload_version']),('unicode',a.output/'Otro usuario José/Library/Application Support/ROSM/runtimes'/manifest['payload_version'])]
    for name,destination in cases:
        destination=destination.resolve()
        if destination.exists():raise RuntimeError('Refusing to replace an existing runtime')
        destination.parent.mkdir(parents=True,exist_ok=True);shutil.move(payload,destination);payload=destination
        for mode in (['versions','probe'] if a.case=='all' else ['probe'] if a.case=='native' else ['versions']):
            state=a.output/(name+'-'+mode);command=prefix+[str(payload/'bin/rosm-harmonic'),'--manifest',str(a.assembly/'release.json'),'--state-dir',str(state),'--mode',mode]
            child=subprocess.Popen(command,cwd=a.output,env={'PATH':'/unselected/bin','CONDA_PREFIX':'/unselected/conda','GZ_SIM_RESOURCE_PATH':'/unselected/resources','DYLD_LIBRARY_PATH':'/unselected/lib'},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
            try:stdout,stderr=child.communicate(timeout=180)
            except subprocess.TimeoutExpired:
                child.terminate()
                try:stdout,stderr=child.communicate(timeout=30)
                except subprocess.TimeoutExpired:
                    # Only this invocation's recorded child sessions are owned.
                    record=json.loads((state/'launch.json').read_text()) if (state/'launch.json').exists() else {}
                    for field in ['server_pid','observer_pid']:
                        if field in record:
                            try:os.killpg(record[field],signal.SIGKILL)
                            except ProcessLookupError:pass
                    child.kill();stdout,stderr=child.communicate(timeout=5)
                (a.output/(name+'-'+mode+'-timeout.json')).write_text(json.dumps({'argv':command,'stdout':stdout,'stderr':stderr,'returncode':child.returncode},indent=2)+'\n')
                raise RuntimeError('Development entrypoint exceeded the bounded relocation deadline')
            r=subprocess.CompletedProcess(command,child.returncode,stdout,stderr)
            (a.output/(name+'-'+mode+'-entrypoint.json')).write_text(json.dumps({'argv':command,'returncode':r.returncode,'stdout':r.stdout,'stderr':r.stderr},indent=2)+'\n')
            assert r.returncode==0,r.stderr
            if mode=='versions':assert (state/'server.stdout').read_text().strip()=='8.10.0'
            else:
                analysis=subprocess.run([sys.executable,str(HERE/'check.py'),'--state',str(state)],capture_output=True,text=True)
                (a.output/(name+'-check.json')).write_text(json.dumps({'returncode':analysis.returncode,'stdout':analysis.stdout,'stderr':analysis.stderr},indent=2)+'\n');assert analysis.returncode==0,analysis.stdout+analysis.stderr
            launch=json.loads((state/'launch.json').read_text());alive=[]
            for field in ['server_pid','observer_pid']:
                if field in launch and subprocess.run(['/bin/ps','-p',str(launch[field]),'-o','pid='],capture_output=True).returncode==0:alive.append(launch[field])
            assert not alive,alive
            results.append({'case':name,'mode':mode,'result':'pass','payload':str(payload),'artifact_index_sha256':manifest['artifact_index_sha256'],'owned_pids_absent':True,'denied_read_prefixes':denied,'denied_shared_log_writes':shared})
except Exception as error:(a.output/'failure.txt').write_text(repr(error)+'\n');raise
finally:
    if payload.exists() and payload!=original:shutil.move(payload,original)
    (a.output/'results.json').write_text(json.dumps(results,indent=2)+'\n')
