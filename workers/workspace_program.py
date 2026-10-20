"""Activate only explicitly selected Python prefixes, then run the original source."""
import hashlib
import json
import runpy
import sys
from pathlib import Path
context = json.loads(Path(sys.argv[1]).read_text())
selection = context['selection']
prefix = Path(selection['runtime_prefix'])
for relative, expected in context['effective']['runtime_artifacts'].items():
    if hashlib.sha256((prefix / relative).read_bytes()).hexdigest() != expected:
        raise RuntimeError('runtime artifact changed after context resolution: ' + relative)
for overlay in context['effective']['overlays']:
    base = Path(overlay['prefix'])
    actual = {str(p.relative_to(base)): hashlib.sha256(p.read_bytes()).hexdigest()
              for p in base.rglob('*') if p.is_file() and '__pycache__' not in p.parts and p.suffix != '.pyc'}
    if actual != overlay['files']:
        raise RuntimeError('overlay changed after context resolution')
sys.path[:0] = [str(Path(p) / 'lib/python3.12/site-packages') for p in selection['overlays']] + [str(prefix / 'lib/python3.12/site-packages')]
script = Path(sys.argv[2])
sys.argv = sys.argv[2:]
sys.path.insert(0, str(script.parent))
runpy.run_path(str(script), run_name='__main__')
