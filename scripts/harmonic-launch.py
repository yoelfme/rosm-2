#!/usr/bin/env python3
"""Create an explicit native launch; never install or inherit a ROS closure."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import time

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--prefix', type=Path, required=True)
parser.add_argument('--native', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
parser.add_argument('--run-id', default='harmonic-control')
args = parser.parse_args()
prefix, native = args.prefix.resolve(), args.native.resolve()
for path in [prefix/'bin/python3.12', prefix/'bin/gz', native]:
    if not path.is_file():
        raise SystemExit(f'missing native prerequisite: {path}')
if not re.fullmatch(r'[A-Za-z0-9_-]{1,80}', args.run_id):
    raise SystemExit('run-id must contain 1-80 letters, digits, underscore or dash')
lock = ROOT/'runtime-inputs/harmonic/pixi.lock'
identity = {'context_id': 'harmonic-control', 'context_generation': 1,
            'run': {'id': args.run_id, 'generation': 1}}
spec = {'identity': identity, 'role': 'harmonic', 'required_operations': ['observe', 'pause', 'resume'],
        'executable': str(prefix/'bin/python3.12'),
        'args': [str(ROOT/'workers/harmonic/worker.py'), str(args.output.resolve()),
                 str(native), str(ROOT/'workers/harmonic/minimal.sdf')],
        'cwd': str(ROOT), 'runtime_lock_sha256': hashlib.sha256(lock.read_bytes()).hexdigest(),
        'closure': 'harmonic',
        'environment': {'PATH': str(prefix/'bin')+':/usr/bin:/bin', 'CONDA_PREFIX': str(prefix),
                        'GZ_PARTITION': 'rosm-harmonic-'+args.run_id+'-'+str(time.time_ns()),
                        'GZ_IP': '127.0.0.1', 'PYTHONUNBUFFERED': '1',
                        'PYTHONDONTWRITEBYTECODE': '1'}}
with args.output.open('x') as output:
    json.dump(spec, output, indent=2)
    output.write('\n')
