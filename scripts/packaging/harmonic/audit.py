#!/usr/bin/env python3
"""Capture the complete copied closure's Mach-O commands and residual prefixes."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

p=argparse.ArgumentParser();p.add_argument('--assembly',required=True,type=Path);p.add_argument('--output',required=True,type=Path);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=False)
assembly=json.loads((a.assembly/'assembly.json').read_text());root=a.assembly/assembly['manifest']['payload_version'];source=assembly['source_prefix'];images=[];residual=[];outside=[]
for path in sorted(root.rglob('*')):
    if not path.is_file() or path.is_symlink():continue
    data=path.read_bytes();name=str(path.relative_to(root))
    if source.encode() in data and not name.startswith(('conda-meta/','rosm-provenance/')):residual.append({'path':name,'sha256':hashlib.sha256(data).hexdigest(),'classification':'embedded original prefix; used-resource independence needs the denied-prefix native case'})
    thin=data[:4] in [bytes.fromhex(v) for v in ['cffaedfe','feedfacf']]
    # Java class files share FAT_MAGIC; their version is not a Mach-O arch count.
    fat=(data[:4]==bytes.fromhex('cafebabe') and 0<int.from_bytes(data[4:8],'big')<=32) or (data[:4]==bytes.fromhex('bebafeca') and 0<int.from_bytes(data[4:8],'little')<=32)
    if thin or fat:images.append(path)
with (a.output/'macho-load-commands.txt').open('w') as log:
    for path in images:
        cmd=['/usr/bin/otool','-l',str(path)];r=subprocess.run(cmd,capture_output=True,text=True);log.write(r.stdout+r.stderr);assert r.returncode==0,str(path)
        for line in r.stdout.splitlines():
            value=line.strip()
            if value.startswith(('name /','path /')) and not value.startswith(('name /usr/lib/','name /System/Library/','path /usr/lib/','path /System/Library/')):outside.append({'path':str(path.relative_to(root)),'load_command':value})
(a.output/'result.json').write_text(json.dumps({'images':len(images),'non_system_absolute_load_commands':outside,'residual_prefixes':residual},indent=2)+'\n')
print(json.dumps({'images':len(images),'outside_count':len(outside),'residual_count':len(residual)}));raise SystemExit(1 if outside else 0)
