#!/usr/bin/env python3
"""Read-only Mach-O and residual-prefix audit of an assembled development payload."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

p = argparse.ArgumentParser()
p.add_argument('--assembly', required=True, type=Path)
p.add_argument('--output', required=True, type=Path)
a = p.parse_args()
a.output.mkdir(parents=True, exist_ok=False)
assembly = json.loads((a.assembly / 'assembly.json').read_text())
old = assembly['source_prefix'].encode()
root = a.assembly / 'payloads' / assembly['manifest']['ros_version']
images, residual, escaped = [], [], []
for path in sorted(root.rglob('*')):
    if not path.is_file() or path.is_symlink(): continue
    data = path.read_bytes()
    name = path.relative_to(root).as_posix()
    if old in data and not name.startswith(('conda-meta/', 'rosm-provenance/')):
        residual.append({'path': name, 'sha256': hashlib.sha256(data).hexdigest(), 'executable': bool(path.stat().st_mode & 0o111), 'classification': 'embedded original prefix; not proven inactive by this scoped smoke'})
    if data[:4] in [bytes.fromhex('cffaedfe'), bytes.fromhex('feedfacf'), bytes.fromhex('cafebabe'), bytes.fromhex('bebafeca')]: images.append(path)
with (a.output / 'macho-load-commands.txt').open('w') as log:
    for path in images:
        result = subprocess.run(['/usr/bin/otool', '-l', str(path)], capture_output=True, text=True)
        log.write(result.stdout + result.stderr)
        assert result.returncode == 0, str(path)
        # Header is the selected filename; LC_RPATH/LC_LOAD_* must not name the
        # original prefix or external developer package managers.
        for line in result.stdout.splitlines():
            value = line.strip()
            if value.startswith(('name /', 'path /')) and not value.startswith(('name /usr/lib/', 'name /System/Library/', 'path /usr/lib/', 'path /System/Library/')):
                escaped.append({'path': path.relative_to(root).as_posix(), 'load_command': value})
with (a.output / 'app-load-commands.txt').open('w') as log:
    for path in sorted((a.assembly / 'ROSM.app/Contents/MacOS').iterdir()):
        for cmd in [['/usr/bin/otool', '-l', str(path)], ['/usr/bin/codesign', '-dvv', str(path)]]:
            result = subprocess.run(cmd, capture_output=True, text=True)
            log.write(json.dumps(cmd) + '\n' + result.stdout + result.stderr)
(a.output / 'result.json').write_text(json.dumps({'macho_images': len(images), 'escaped_load_commands': escaped, 'residual_original_prefix': residual, 'scope': 'unsigned native runtime relocation; remaining embedded-prefix resource/tool paths and compiler workflows are not qualified'}, indent=2) + '\n')
assert not escaped, escaped
