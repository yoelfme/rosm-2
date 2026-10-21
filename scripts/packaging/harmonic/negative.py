#!/usr/bin/env python3
"""Public-boundary negative controls on a task-owned APFS clone, never the input."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess

p=argparse.ArgumentParser();p.add_argument('--assembly',required=True,type=Path);p.add_argument('--output',required=True,type=Path);a=p.parse_args()
a.assembly=a.assembly.resolve();a.output=a.output.resolve();a.output.mkdir(parents=True,exist_ok=False)
manifest=json.loads((a.assembly/'release.json').read_text());root=a.output/manifest['payload_version']
subprocess.run(['/bin/cp','-cR',str(a.assembly/manifest['payload_version']),str(root)],check=True)
results=[]
try:
    for name,relative in [('missing-declared-mesh','share/rosm-harmonic/fixture/models/relocation_target/meshes/target.obj'),('corrupt-declared-texture','share/rosm-harmonic/fixture/models/relocation_target/materials/checker.png')]:
        path=root/relative;before=path.read_bytes();mode=path.stat().st_mode
        if name.startswith('missing'):path.unlink()
        else:path.write_bytes(before+b'corrupted')
        state=a.output/(name+'-state');command=[str(root/'bin/rosm-harmonic'),'--manifest',str(a.assembly/'release.json'),'--state-dir',str(state)]
        try:
            r=subprocess.run(command,cwd=a.output,env={'PATH':'/unselected/bin'},capture_output=True,text=True,timeout=90)
            result={'case':name,'argv':command,'returncode':r.returncode,'stdout':r.stdout,'stderr':r.stderr,'no_native_state_created':not state.exists()}
            (a.output/(name+'.json')).write_text(json.dumps(result,indent=2)+'\n')
            expected='file set changed' if name.startswith('missing') else 'digest mismatch'
            assert r.returncode!=0 and expected in r.stderr and not state.exists(),result
            results.append({'case':name,'result':'pass','rejected_before_native_launch':True})
        finally:path.write_bytes(before);path.chmod(mode)
finally:
    (a.output/'results.json').write_text(json.dumps(results,indent=2)+'\n')
    shutil.rmtree(root)
print(json.dumps(results,indent=2))
