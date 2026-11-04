#!/usr/bin/env python3
"""Bounded simultaneous-startup campaign for #60.

Each attempt starts one or two `check-simulation` sessions at the same time,
each on its own project copy (own runtime.json, so its own ROS domain). The
sessions are the full native Controller path: workspace, simulation, scene,
Harmonic, typed bridge, observer, graph, IMU sample, pause/resume, reset,
explicit restart, Stop. The world is the repository's bridge proof world, as in the #59 campaigns.
Every attempt is kept. A failed attempt stays a failure.

The script records, per attempt: exact source and binary hashes, 1 s host-load
samples, the milestone times of each session (the mtimes of the snapshots that
check-simulation writes), each worker's started/Hello/Ready/first-request times
from its supervisor journal, the cleanup receipts and processes left behind, and
an unrelated ROS publisher on the first session's domain that must survive.

    scripts/qualify-simultaneous-startup.py --target <dir with debug/> \
        --copy /abs/copy-a [--copy /abs/copy-b] --attempts N --out /abs/new-dir \
        [--fresh /abs/example]   # a new pixi copy per attempt: first load of every file
"""
import argparse, hashlib, json, os, shutil, subprocess, sys, threading, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SNAPSHOTS = ['opened', 'live-frame', 'opened-paused', 'started', 'bridge-connected',
             'native-observer-ready', 'imu-graph', 'native-imu-sample', 'paused', 'resized',
             'resumed', 'reset', 'bridge-explicit-restart', 'stopped', 'history-stopped']


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def mono():
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC)


def journal(path):
    data = subprocess.run(['zstd', '-dc', str(path)], capture_output=True, check=True).stdout \
        if path.suffix == '.zst' else path.read_bytes()
    return [json.loads(line) for line in data.decode().splitlines() if line.strip()]


def stages(runs, t0):
    """Per supervised worker: seconds after the attempt start of each lifecycle event."""
    found = []
    for path in sorted(list(runs.rglob('supervisor.jsonl')) + list(runs.rglob('supervisor.jsonl.zst'))):
        directory = path.parent
        launch = json.loads((directory / 'launch.json').read_text()) if (directory / 'launch.json').exists() else {}
        row = {'worker': str(directory.relative_to(runs)), 'role': launch.get('role')}
        for entry in journal(path):
            at = round((entry['monotonic_ns'] - t0) / 1e9, 3)
            if entry['kind'] != 'event':
                continue
            event = entry['value']['event']
            kind = event.get('type')
            if kind in ('started', 'hello', 'ready') and kind not in row:
                row[kind] = at
            elif kind == 'acknowledged' and 'first_acknowledged' not in row:
                row['first_acknowledged'] = at
            elif kind == 'completed' and 'first_completed' not in row:
                row['first_completed'] = at
                row['first_outcome'] = event.get('outcome')
            elif kind in ('invalidated', 'stopped') and kind not in row:
                row[kind] = at
                row[kind + '_reason'] = event.get('reason')
        receipt = directory / 'cleanup.json'
        row['cleanup_complete'] = receipt.exists() and json.loads(receipt.read_text()).get('complete') is True
        found.append(row)
    return found


def native_step(runs, t0):
    """The coordinator's native library step (#60): start, end, each load and the summary."""
    found = {}
    for path in runs.glob('*/coordinator/reset.jsonl*'):
        for entry in journal(path):
            reason = entry.get('event', {}).get('reason', '')
            at = round((entry['stamp']['observed_ns'] - t0) / 1e9, 3)
            if reason == 'loading_native_libraries':
                found['started'] = at
            elif reason == 'native_libraries_loaded':
                found['ended'] = at
            elif reason.startswith('loading_native_libraries: '):
                found.setdefault('loads', []).append([reason.split(': ', 1)[1], at])
            elif reason.startswith('Native libraries loaded') or reason.startswith('Loading native libraries failed'):
                found['summary'] = reason
        for entry in journal(path):
            reason = entry.get('event', {}).get('reason', '')
            if entry.get('event', {}).get('type') == 'stopped' and 'Loading native libraries' in reason:
                found['failure'] = reason
    return found


class Load(threading.Thread):
    """1 s host samples: load averages, swap, free/compressed pages; top processes every 5 s."""

    def __init__(self, path):
        super().__init__(daemon=True)
        self.path, self.stop = path, threading.Event()

    def run(self):
        with open(self.path, 'w') as out:
            n = 0
            while not self.stop.is_set():
                sample = {'monotonic_ns': mono(), 'loadavg': os.getloadavg()}
                vm = subprocess.run(['vm_stat'], capture_output=True, text=True).stdout
                for line in vm.splitlines()[1:]:
                    key, _, value = line.partition(':')
                    if key in ('Pages free', 'Pages occupied by compressor', 'Swapouts'):
                        sample[key] = int(value.strip().rstrip('.'))
                if n % 5 == 0:
                    ps = subprocess.run(['ps', '-Ao', 'pid,pcpu,rss,comm', '-r'], capture_output=True, text=True).stdout
                    sample['top'] = [line.split(None, 3) for line in ps.splitlines()[1:8]]
                out.write(json.dumps(sample) + '\n')
                out.flush()
                n += 1
                self.stop.wait(1)


def unrelated(copy, domain, out):
    """An external rclpy publisher no session owns; it must outlive both sessions."""
    prefix = copy / '.pixi/envs/default'
    script = out / 'unrelated.py'
    script.write_text(
        'import rclpy,sys,time\nfrom std_msgs.msg import String\nrclpy.init()\n'
        'n=rclpy.create_node("rosm_unrelated_60");p=n.create_publisher(String,"/unrelated_60",1);i=0\n'
        'while True:\n m=String();m.data=str(i);p.publish(m);i+=1\n'
        ' open(sys.argv[1],"w").write(str(i));time.sleep(.2)\n')
    env = {'PATH': f'{prefix}/bin:/usr/bin:/bin', 'HOME': os.environ['HOME'], 'AMENT_PREFIX_PATH': str(prefix),
           'ROS_DOMAIN_ID': str(domain), 'RMW_IMPLEMENTATION': 'rmw_fastrtps_cpp',
           'ROS_AUTOMATIC_DISCOVERY_RANGE': 'LOCALHOST', 'PYTHONDONTWRITEBYTECODE': '1'}
    return subprocess.Popen([str(prefix / 'bin/python3'), '-I', str(script), str(out / 'unrelated.count')],
                            env=env, stdout=open(out / 'unrelated.stdout', 'w'), stderr=open(out / 'unrelated.stderr', 'w'))


def fresh_copy(example, destination):
    shutil.copytree(example, destination, ignore=shutil.ignore_patterns('.pixi'))
    started = time.monotonic()
    subprocess.run(['pixi', 'install', '--locked'], cwd=destination, check=True, capture_output=True)
    return round(time.monotonic() - started, 3)


def main():
    a = argparse.ArgumentParser()
    a.add_argument('--target', type=Path, required=True)
    a.add_argument('--copy', type=Path, action='append', required=True)
    a.add_argument('--attempts', type=int, required=True)
    a.add_argument('--out', type=Path, required=True)
    a.add_argument('--fresh', type=Path, help='example folder; a new installed copy per session and attempt')
    a.add_argument('--domains', default='92,93')
    a.add_argument('--timeout', type=int, default=420)
    args = a.parse_args()
    assert 1 <= len(args.copy) <= 2 and 1 <= args.attempts <= 20
    args.out.mkdir(parents=True)
    bin = args.target / 'debug'
    binaries = {name: bin / name for name in ('examples/check-simulation', 'rosm-supervisor', 'scene-native', 'harmonic-native', 'bridge-native')}
    head = subprocess.run(['git', 'rev-parse', 'HEAD'], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    dirty = subprocess.run(['git', 'status', '--porcelain'], cwd=ROOT, capture_output=True, text=True).stdout
    provenance = {
        'source_head': head, 'dirty_status': dirty,
        'binaries': {k: sha(v) for k, v in binaries.items()},
        'workers': {str(p.relative_to(ROOT)): sha(p) for p in sorted((ROOT / 'workers').rglob('*')) if p.is_file() and p.suffix in ('.py', '.json', '.sdf')},
        'script': sha(__file__),
        'host': {'uname': os.uname()._asdict() if hasattr(os.uname(), '_asdict') else list(os.uname()),
                 'cpus': os.cpu_count(), 'sw_vers': subprocess.run(['sw_vers'], capture_output=True, text=True).stdout},
        'arguments': {k: str(v) for k, v in vars(args).items()},
    }
    (args.out / 'provenance.json').write_text(json.dumps(provenance, indent=2) + '\n')
    domains = [int(d) for d in args.domains.split(',')]
    results = []
    for attempt in range(1, args.attempts + 1):
        d = args.out / f'attempt-{attempt:02}'
        d.mkdir()
        copies, install_seconds = [], []
        for i, copy in enumerate(args.copy):
            if args.fresh:
                copy = d / f'copy-{"ab"[i]}'
                install_seconds.append(fresh_copy(args.fresh, copy))
            copies.append(copy)
        sessions = []
        for i, copy in enumerate(copies):
            name = 'ab'[i]
            runtime = json.loads((copy / 'runtime.json').read_text())
            runtime['domain'] = domains[i]
            # Relative prefix and lock resolve against the selection file; keep them in the copy.
            runtime['runtime_prefix'] = str(copy / runtime['runtime_prefix'])
            runtime['runtime_lock'] = str(copy / runtime['runtime_lock'])
            runtime['cwd'] = str(copy / runtime['cwd'])
            (d / f'runtime-{name}.json').write_text(json.dumps(runtime, indent=2) + '\n')
            startup = {'workspace': str(copy / 'ws'), 'selection': str(d / f'runtime-{name}.json'),
                       'supervisor': str(binaries['rosm-supervisor']), 'repository': str(ROOT),
                       'scene_native': str(binaries['scene-native']), 'harmonic_native': str(binaries['harmonic-native']),
                       'bridge_native': str(binaries['bridge-native'])}
            (d / f'startup-{name}.json').write_text(json.dumps(startup, indent=2) + '\n')
            # The repository's bridge proof world (#59 evidence): IMU, lidar and camera publish.
            simulation = {'version': 2, 'world': str(ROOT / 'workers/bridge/world.sdf'),
                          'scope_topics': ['/clock', '/bridge/imu'], 'record_topics': ['/clock'],
                          'bridge': json.loads((ROOT / 'workers/bridge/mappings.json').read_text())}
            (d / f'simulation-{name}.json').write_text(json.dumps(simulation, indent=2) + '\n')
            sessions.append((name, copy))
        configuration_hashes = {p.name: sha(p) for p in sorted(d.glob('*.json'))}
        configuration_hashes['world.sdf'] = sha(ROOT / 'workers/bridge/world.sdf')
        for name, copy in sessions:
            for rel in ('pixi.lock',):
                configuration_hashes[f'{name}:{rel}'] = sha(copy / rel)
        talker = unrelated(copies[0], domains[0], d)
        time.sleep(3)
        load = Load(d / 'load.jsonl')
        load.start()
        t0, t0_wall = mono(), time.time_ns()
        procs = []
        for name, copy in sessions:
            procs.append((name, subprocess.Popen(
                [str(binaries['examples/check-simulation']), str(d / f'startup-{name}.json'), str(d / f'simulation-{name}.json'), str(d / name)],
                stdout=open(d / f'{name}.stdout', 'w'), stderr=open(d / f'{name}.stderr', 'w'))))
        print(f'attempt {attempt}: started {[p.pid for _, p in procs]}', flush=True)
        outcome = {}
        for name, proc in procs:
            try:
                code = proc.wait(timeout=args.timeout)
            except subprocess.TimeoutExpired:
                proc.kill()  # exact PID this script started; owned workers take the owner-loss path
                code = 'killed_after_timeout'
            outcome[name] = code
        time.sleep(5)  # the guardians' owner-loss path finishes after a panic
        load.stop.set()
        load.join()
        survived = talker.poll() is None
        count_before = (d / 'unrelated.count').read_text() if (d / 'unrelated.count').exists() else None
        time.sleep(1)
        count_after = (d / 'unrelated.count').read_text() if (d / 'unrelated.count').exists() else None
        talker.terminate()  # exact PID this script started
        talker.wait(timeout=10)
        attempt_result = {'attempt': attempt, 'domains': domains[:len(sessions)], 'install_seconds': install_seconds,
                          'configuration_sha256': configuration_hashes,
                          'unrelated_publisher': {'alive_after_sessions': survived, 'count': [count_before, count_after],
                                                  'advancing': survived and count_before != count_after}}
        identities = {}
        for name, _ in sessions:
            out = d / name
            r = {'exit': outcome[name], 'passed': (out / 'result.json').exists()}
            r['milestones_s'] = {s: round((os.stat(out / f'{s}.json').st_mtime_ns - t0_wall) / 1e9, 3)
                                 for s in SNAPSHOTS if (out / f'{s}.json').exists()}
            failures = sorted(out.glob('*-failure.json'))
            if failures:
                snapshot = json.loads(failures[0].read_text())
                r['failed_at'] = failures[0].stem.removesuffix('-failure')
                r['diagnostic'] = snapshot.get('diagnostic')
                r['bridge'] = snapshot.get('bridge') and {k: snapshot['bridge'].get(k) for k in ('state', 'error')}
                r['world'] = snapshot.get('world')
            r['panic'] = [l for l in (d / f'{name}.stderr').read_text().splitlines() if 'panicked' in l or l.startswith(tuple(SNAPSHOTS))][-3:]
            r['workers'] = stages(out / 'runs', t0) if (out / 'runs').exists() else []
            r['native_step'] = native_step(out / 'runs', t0) if (out / 'runs').exists() else {}
            r['cleanup_receipts'] = len(r['workers'])
            r['cleanup_complete'] = bool(r['workers']) and all(w['cleanup_complete'] for w in r['workers'])
            left = subprocess.run(['pgrep', '-f', str(out)], capture_output=True, text=True).stdout.split()
            r['processes_left'] = left  # listed only; never killed by pattern
            bridge = next(out.glob('runs/*/coordinator/bridge-g1/bridge.json'), None) or next(out.rglob('bridge.json'), None)
            if bridge:
                cfg = json.loads(bridge.read_text())['config']
                identities[name] = {'domain': cfg['ros_selection']['domain'], 'partition': cfg.get('partition'),
                                    'run': cfg['ros_selection'].get('run'), 'context_id': cfg['identity']['context_id'] if 'identity' in cfg else None}
            attempt_result[name] = r
        attempt_result['identities'] = identities
        if len(identities) == 2:
            x, y = identities['a'], identities['b']
            attempt_result['identities_independent'] = all(x[k] != y[k] for k in ('domain', 'partition', 'context_id') if x.get(k) is not None)
        attempt_result['passed'] = all(attempt_result[n]['passed'] and attempt_result[n]['cleanup_complete'] and not attempt_result[n]['processes_left']
                                       for n, _ in sessions) and attempt_result['unrelated_publisher']['advancing']
        (d / 'result.json').write_text(json.dumps(attempt_result, indent=2) + '\n')
        results.append(attempt_result)
        (args.out / 'results.json').write_text(json.dumps(results, indent=2) + '\n')
        print(json.dumps({k: attempt_result[k] for k in ('attempt', 'passed')} | {n: {k: attempt_result[n].get(k) for k in ('passed', 'failed_at', 'diagnostic', 'cleanup_complete')} for n, _ in sessions}), flush=True)
    print(f'{sum(r["passed"] for r in results)}/{len(results)} attempts passed')


if __name__ == '__main__':
    sys.exit(main())
