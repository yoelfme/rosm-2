#!/usr/bin/env python3
"""Runs only inside the pinned, network-isolated reference container."""
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time

ROOT = Path('/evidence')
def save(name, data):
    (ROOT / name).write_text(json.dumps(data, indent=2) + '\n')
def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()

commands = []
exits = []
processes = []
def run(argv, log, timeout=90):
    commands.append({'argv': argv, 'cwd': '/evidence', 'wall_start_monotonic_ns': time.monotonic_ns()})
    save('container-commands.json', commands)
    with (ROOT / log).open('wb') as stream:
        process = subprocess.Popen(argv, cwd=ROOT, stdout=stream, stderr=subprocess.STDOUT)
        processes.append({'pid': process.pid, 'ppid': os.getpid(), 'argv': argv, 'pid_namespace': 'reference-container'})
        save('processes.json', processes)
        try:
            status = process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            process.terminate()
            try: status = process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill(); status = process.wait()
        exits.append({'argv': argv, 'pid': process.pid, 'status': status, 'wall_finish_monotonic_ns': time.monotonic_ns()})
        save('container-exits.json', exits)
    if status: raise RuntimeError(f'command exited {status}: {argv}')

try:
    os.chdir(ROOT)
    save('container-host.json', {'os': platform.platform(), 'arch': platform.machine(),
         'cpu': Path('/proc/cpuinfo').read_text(), 'memory': Path('/proc/meminfo').read_text(),
         'os_release': Path('/etc/os-release').read_text(), 'hostname': platform.node(),
         'clock': time.get_clock_info('monotonic').__dict__,
         'environment': {k:v for k,v in os.environ.items() if k.startswith(('GZ_', 'ROS_', 'AMENT_', 'CMAKE_', 'LD_LIBRARY_PATH', 'PATH'))}})
    run(['dpkg-query','-W','-f=${Package}\t${Version}\t${Architecture}\n'], 'packages.lock.tsv')
    run(['cmake','-S','/evidence/source','-B','/tmp/reference-build','-DCMAKE_BUILD_TYPE=Release'], 'configure.log')
    run(['cmake','--build','/tmp/reference-build','--parallel','2'], 'build.log')
    import shutil
    shutil.copyfile('/tmp/reference-build/libreference-observer.so', ROOT / 'observer.so')
    run(['gz','sim','--version'], 'gz-version.txt')
    config=json.loads((ROOT/'capture-request.json').read_text())
    iterations=config['abort_after_steps'] or 1200
    run(['gz','sim','-s','-r','-v','4','--seed',str(config['seed']), '--iterations',str(iterations),
         '--physics-engine','gz-physics-dartsim-plugin','/evidence/world.sdf'], 'engine.log', 20)
    libraries={}
    if (ROOT/'loaded-maps.txt').exists():
        for line in (ROOT/'loaded-maps.txt').read_text().splitlines():
            path=line.split()[-1]
            if path.startswith('/') and Path(path).is_file(): libraries[path]=digest(path)
    save('loaded-libraries.json',libraries)
    save('container-result.json',{'status':'aborted' if config['abort_after_steps'] else 'completed',
         'reason':'deliberate bounded early-stop injection; incomplete planned sample window' if config['abort_after_steps'] else 'engine exited normally after planned iterations'})
except Exception as error:
    save('container-result.json',{'status':'failed','reason':str(error)})
    sys.exit(1)
