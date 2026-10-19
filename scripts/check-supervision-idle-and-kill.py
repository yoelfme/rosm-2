#!/usr/bin/env python3
"""Real supervisor regressions: unchanged idle persistence and post-KILL discovery."""
import argparse, hashlib, json, queue, subprocess, sys, threading, time, os, signal
from pathlib import Path
p = argparse.ArgumentParser()
p.add_argument('--root', type=Path, default=Path(__file__).resolve().parents[1])
p.add_argument('--binary', type=Path)
p.add_argument('--output', type=Path, required=True)
p.add_argument('--idle-seconds', type=float, default=2)
p.add_argument('--case', choices=['idle', 'kill', 'exec', 'all'], default='all')
a = p.parse_args()
a.output.mkdir(parents=True, exist_ok=False)
binary = (a.binary or a.root / 'target/debug/rosm-supervisor').resolve()
results = []
for case in ['idle', 'kill', 'exec'] if a.case == 'all' and sys.platform == 'darwin' else ['idle', 'kill'] if a.case == 'all' else [a.case]:
    d = a.output / case
    d.mkdir()
    identity = {'context_id': 'review-supervision', 'context_generation': 1, 'run': {'id': case, 'generation': 1}}
    spec = dict(identity=identity, role='infrastructure_fixture', required_operations=['echo'], executable=sys.executable, args=[str(a.root / ('scripts/fixtures/worker.py' if case != 'kill' else 'scripts/fixtures/kill-boundary-worker.py')), str(d / 'launch.json')], cwd=str(a.root), environment={'FIXTURE_PIDS': str(d / 'pids.json'), 'PYTHONUNBUFFERED': '1'}, runtime_lock_sha256=hashlib.sha256((a.root / 'Cargo.lock').read_bytes()).hexdigest(), closure='infrastructure')
    (d / 'launch.json').write_text(json.dumps(spec))
    stderr = (d / 'stderr').open('wb')
    proc = subprocess.Popen([str(binary), 'run', str(d / 'launch.json'), str(d / 'run')], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr)
    events = []
    q = queue.Queue()

    def consume():
        with (d / 'events.jsonl').open('wb') as log:
            for line in proc.stdout:
                log.write(line)
                log.flush()
                e = json.loads(line).get('event', {})
                events.append(e)
                q.put(e)
    reader = threading.Thread(target=consume, daemon=True)
    reader.start()

    def event(kind, timeout=10):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            try:
                e = q.get(timeout=max(0.001, end - time.monotonic()))
            except queue.Empty:
                break
            if e.get('type') == kind:
                return e
        raise AssertionError(f'missing {kind}: {events}')
    def wait_json(path, timeout=2):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            try:
                return json.loads(path.read_text())
            except (FileNotFoundError, json.JSONDecodeError):
                time.sleep(.01)
        raise AssertionError(f'missing complete fixture observation: {path}')

    follower = None
    result = {'case': case, 'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(), 'revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=a.root, text=True).strip()}
    try:
        if case == 'exec':
            control = d / 'marker-control'
            follower = subprocess.Popen([sys.executable, str(a.root / 'scripts/fixtures/marker-exec-worker.py'), str(control)], env={k: v for k, v in os.environ.items() if k != 'ROSM_OWNERSHIP_TOKEN'})
        event('ready')
        time.sleep(0.5)
        if case == 'exec':
            before = wait_json(control.with_suffix('.before.json'))
            assert str(follower.pid) not in json.loads((d / 'run/ownership.json').read_text())['known'], 'unmarked control was already attributed'
            control.write_text(json.loads((d / 'run/ownership.json').read_text())['marker'])
            deadline = time.monotonic() + 2
            while time.monotonic() < deadline:
                registry = json.loads((d / 'run/ownership.json').read_text())
                if str(follower.pid) in registry['known']:
                    break
                time.sleep(0.02)
            after = wait_json(control.with_suffix('.after.json'))
            result.update(exec_before=before, exec_after=after, exec_discovered=str(follower.pid) in registry['known'])
            assert before['pid'] == after['pid'] and before['birth'] == after['birth'] and (before['version'] != after['version']), result
            assert result['exec_discovered'], 'exec changed token visibility but cache hid ownership'
            control.unlink()
            follower.wait(timeout=2)
        if case == 'idle':
            journal = d / 'run/reaper.jsonl'
            registry = d / 'run/ownership.json'
            records = [json.loads(line) for line in (d / 'run/guardian.jsonl').read_text().splitlines()]
            reaper = next((row['value']['pid'] for row in records if row['kind'] == 'reaper_ready'))

            def cpu_seconds():
                parts = subprocess.check_output(['/bin/ps', '-p', str(reaper), '-o', 'time='], text=True).strip().split(':')
                return sum((float(value) * 60 ** index for index, value in enumerate(reversed(parts))))
            cpu_before = cpu_seconds()
            start = (len(journal.read_text().splitlines()), journal.stat().st_size, registry.stat().st_mtime_ns)
            beg = time.monotonic()
            time.sleep(a.idle_seconds)
            end = (len(journal.read_text().splitlines()), journal.stat().st_size, registry.stat().st_mtime_ns)
            result.update(reaper_cpu_seconds=cpu_seconds() - cpu_before, idle_seconds=time.monotonic() - beg, idle_journal_rows=end[0] - start[0], idle_journal_bytes=end[1] - start[1], ownership_rewritten=end[2] != start[2])
        proc.stdin.write(b'{"type":"stop"}\n')
        proc.stdin.flush()
        started = time.monotonic()
        stopped = event('stopped', 12)
        proc.wait(timeout=2)
        result.update(stop_seconds=time.monotonic() - started, stopped=stopped, cleanup=json.loads((d / 'run/cleanup.json').read_text()))
        assert result['cleanup']['complete'], 'owned cleanup did not complete'
        if case == 'idle':
            assert result['idle_journal_rows'] == 0 and (not result['ownership_rewritten']), result
        elif case == 'kill':
            assert not stopped['successful'] and result['cleanup']['kill_claimed'], result
            rows = [json.loads(x) for x in (d / 'run/guardian.jsonl').read_text().splitlines()]
            kills = [r['monotonic_ns'] for r in rows if r['kind'] == 'signal_result' and r['value']['signal'] == signal.SIGKILL]
            complete = next((r['monotonic_ns'] for r in rows if r['kind'] == 'cleanup_complete'))
            result['kill_to_complete_ns'] = complete - max(kills)
        result['result'] = 'pass'
    except Exception as e:
        result.update(result='fail', error=repr(e))
    finally:
        # Fallback cleanup follows failed assertions and never counts as runtime success.
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        if follower is not None and follower.poll() is None:
            follower.kill()
            follower.wait()
        stderr.close()
        reader.join(timeout=2)
        # Historical PIDs alone never authorize a signal, even in failed-test cleanup.
        # Check this run's exact private marker in the current process environment.
        registry = d / 'run/ownership.json'
        if result.get('result') != 'pass' and registry.exists():
            token = json.loads(registry.read_text())['marker']
            for line in subprocess.check_output(['/bin/ps', '-axo', 'pid='], text=True).splitlines():
                pid = int(line)
                command = subprocess.run(['/bin/ps', 'eww', '-p', str(pid), '-o', 'command='], capture_output=True, text=True).stdout
                if f'ROSM_OWNERSHIP_TOKEN={token}' in command:
                    try:
                        os.kill(pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
        results.append(result)
        (a.output / 'results.json').write_text(json.dumps(results, indent=2))
        print(json.dumps(result), flush=True)
sys.exit(any((r['result'] == 'fail' for r in results)))
