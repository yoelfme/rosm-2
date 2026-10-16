"""One bounded native server run; stop only processes created by this harness."""
from pathlib import Path
from datetime import datetime, timezone
import argparse
import hashlib
import json
import os
import signal
import shutil
import subprocess
import time

from analyze import analyze

HERE = Path(__file__).resolve().parent

def stop(process):
    if process.poll() is None:
        os.killpg(process.pid, signal.SIGINT)
        try: process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait(timeout=5)

def run(args):
    expected = json.loads((HERE/'expectations.json').read_text())
    output = Path(args.output).resolve()
    output.mkdir(parents=True, exist_ok=False)
    fixture = HERE/'fixtures'/f'{args.configuration}.sdf'
    env = dict(os.environ, GZ_PARTITION=f'rosm-native-probe-{os.getpid()}-{time.time_ns()}')
    env['GZ_SIM_RESOURCE_PATH'] = str(HERE/'fixtures')
    # gz-rendering8 hardcodes HOME/.gz/rendering/ogre2.log; preserve a copy,
    # without changing HOME or deleting the user's log.
    ogre_log = Path.home()/'.gz/rendering/ogre2.log'
    manifest = {
        'started_utc': datetime.now(timezone.utc).isoformat(), 'configuration': args.configuration,
        'fixture_sha256': hashlib.sha256(fixture.read_bytes()).hexdigest(),
        'expectations_sha256': hashlib.sha256((HERE/'expectations.json').read_bytes()).hexdigest(),
        'partition': env['GZ_PARTITION'],
        'resource_path': env['GZ_SIM_RESOURCE_PATH'],
        'legacy_ogre_log_path': str(ogre_log),
        'server_command': ['gz','sim','-s','-r','-v','4','--iterations',str(expected['server_iterations']),str(fixture)],
        'observer_command': [str(Path(args.observer).resolve()),str(output)],
    }
    (output/'run.json').write_text(json.dumps(manifest, indent=2)+'\n')
    observer = server = None
    started = time.monotonic()
    started_epoch = time.time()
    try:
        with (output/'observer.log').open('w') as observer_log, (output/'server.log').open('w') as server_log:
            observer = subprocess.Popen(manifest['observer_command'], env=env, stdout=observer_log,
                                        stderr=subprocess.STDOUT, start_new_session=True)
            readiness_deadline = time.monotonic()+10
            while 'READY' not in (output/'observer.log').read_text():
                if observer.poll() is not None or time.monotonic() >= readiness_deadline:
                    raise RuntimeError('Observer failed to become ready within 10 seconds')
                time.sleep(0.05)
            server = subprocess.Popen(manifest['server_command'], env=env, stdout=server_log,
                                      stderr=subprocess.STDOUT, start_new_session=True)
            try: manifest['server_exit'] = server.wait(timeout=expected['server_wall_watchdog_s'])
            except subprocess.TimeoutExpired:
                manifest['server_timed_out'] = True
                stop(server)
                manifest['server_exit'] = server.returncode
            time.sleep(0.25)
            stop(observer)
            manifest['observer_exit'] = observer.returncode
    finally:
        if server: stop(server)
        if observer: stop(observer)
        if args.configuration != 'physics-only' and ogre_log.exists() and ogre_log.stat().st_mtime >= started_epoch:
            shutil.copyfile(ogre_log, output/'ogre2.log')
            manifest['ogre_log_copied'] = True
        manifest['elapsed_seconds'] = time.monotonic()-started
        (output/'run.json').write_text(json.dumps(manifest, indent=2)+'\n')
    result = analyze(output, args.configuration)
    result['processes_passed'] = manifest.get('server_exit') == 0 and manifest.get('observer_exit') == 0 and not manifest.get('server_timed_out', False)
    result['passed'] = result['passed'] and result['processes_passed']
    (output/'analysis.json').write_text(json.dumps(result, indent=2, allow_nan=False)+'\n')
    print(json.dumps(result, indent=2, allow_nan=False))
    return 0 if result['passed'] else 1

if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('configuration', choices=['physics-only','near-red','far-blue'])
    parser.add_argument('--observer', required=True)
    parser.add_argument('--output', required=True)
    raise SystemExit(run(parser.parse_args()))
