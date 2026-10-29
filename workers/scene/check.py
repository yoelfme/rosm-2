#!/usr/bin/env python3
"""Exercise the public scene CLI against a separately supervised real physics world."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
p = argparse.ArgumentParser()
p.add_argument('--prefix', type=Path, required=True)
p.add_argument('--harmonic-native', type=Path, required=True)
p.add_argument('--scene-native', type=Path, required=True)
p.add_argument('--output', type=Path, required=True)
p.add_argument('--case', choices=['check','producer-death','leases','meshes','burger'], default='check')
# Entries of GZ_SIM_RESOURCE_PATH beyond the worker fixtures folder (#183): the example environment's models folder for the burger case.
p.add_argument('--resource-path', type=Path, action='append', default=[])
a = p.parse_args()
a.output = a.output.resolve()
a.output.mkdir()
revision = subprocess.run(['git','rev-parse','HEAD'], cwd=ROOT, text=True, capture_output=True, check=True).stdout.strip()
status = subprocess.run(['git','status','--porcelain'], cwd=ROOT, text=True, capture_output=True, check=True).stdout
sources = [*ROOT.glob('workers/scene/*'), *ROOT.glob('crates/rosm-scene/src/**/*.rs')]
(a.output/'invocation.json').write_text(json.dumps({'revision':revision,'worktree_status':status,
    'argv':__import__('sys').argv,'source_sha256':{str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in sources if p.is_file()}},indent=2))
launch = a.output / 'physics-launch.json'
subprocess.run(['python3', str(ROOT/'scripts/harmonic-launch.py'), '--prefix', str(a.prefix),
                '--native', str(a.harmonic_native), '--output', str(launch), '--run-id', 'scene-check'], check=True)
spec = json.loads(launch.read_text())
WORLDS = {'meshes': ('meshes.sdf', 'rosm_meshes'), 'burger': ('burger.sdf', 'rosm_burger')}
world_file, world_name = WORLDS.get(a.case, ('world.sdf', 'rosm_control'))
spec['args'][-1] = str(ROOT/'workers/scene'/world_file)
resource_paths = [str(ROOT/'workers/scene/fixtures'), *(str(p.resolve()) for p in a.resource_path)]
spec['environment']['GZ_SIM_RESOURCE_PATH'] = ':'.join(resource_paths)
launch.write_text(json.dumps(spec, indent=2))
supervisor = ROOT/'target/debug/rosm-supervisor'
with (a.output/'physics.stderr').open('w') as stderr, (a.output/'physics.events.jsonl').open('w') as events:
    process = subprocess.Popen([str(supervisor), 'run', str(launch), str(a.output/'physics-supervision')],
                               stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr, text=True)
    try:
        for line in process.stdout:
            events.write(line); events.flush()
            if json.loads(line)['event']['type'] == 'ready':
                break
        process.stdin.write(json.dumps({'type':'request','identity':spec['identity'], 'request_id':'1',
                                       'operation':'observe','arguments':{},'timeout_ms':30000})+'\n')
        process.stdin.flush()
        for line in process.stdout:
            events.write(line); events.flush()
            event = json.loads(line)['event']
            if event['type'] == 'completed':
                if event['outcome'] != 'success':
                    raise RuntimeError(event)
                break
        config = {'supervisor':str(supervisor), 'harmonic_prefix':str(a.prefix.resolve()),
                  'native':str(a.scene_native.resolve()), 'repository':str(ROOT),
                  'evidence':str(a.output/'scene'), 'identity':spec['identity'],
                  'partition':spec['environment']['GZ_PARTITION'], 'world':world_name,
                  'width':640,'height':400,'resource_paths':resource_paths}
        config_file = a.output/'scene.json'
        config_file.write_text(json.dumps(config, indent=2))
        with (a.output/'scene-cli.stdout').open('w') as out, (a.output/'scene-cli.stderr').open('w') as err:
            command = ['python3',str(ROOT/'workers/scene/check_leases.py'),str(config_file)] if a.case=='leases' else [str(ROOT/'target/debug/rosm-scene'), a.case, str(config_file)]
            result = subprocess.run(command, stdout=out, stderr=err, timeout=40)
        if result.returncode:
            raise RuntimeError((a.output/'scene-cli.stderr').read_text())
        print(json.dumps({'case':a.case,'status':'passed','evidence':str(a.output/'scene/result.json')}))
    finally:
        process.stdin.write('{"type":"stop"}\n');process.stdin.flush();process.stdin.close()
        for line in process.stdout:
            events.write(line)
        code = process.wait(timeout=12)
        if code:
            print(f'physics supervisor exited {code}', file=__import__('sys').stderr)
