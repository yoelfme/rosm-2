#!/usr/bin/env python3
"""Run once after the declared native environment and built overlay are sourced."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import time


def events(path):
    result = []
    for line in path.read_text(errors='replace').splitlines():
        opening = line.find('{')
        if opening < 0:
            continue
        try:
            item = json.loads(line[opening:])
        except json.JSONDecodeError:
            continue
        if isinstance(item, dict) and 'event' in item:
            result.append(item)
    return result


def stop(process):
    if process is None:
        return None
    # ros2 launch forwards SIGINT to children. Signal the live launcher once;
    # signaling its group as well can interrupt a child's destruction twice.
    # An already-exited launcher may have orphaned descendants in our session.
    try:
        if process.poll() is None:
            process.send_signal(signal.SIGINT)
        else:
            os.killpg(process.pid, signal.SIGINT)
    except ProcessLookupError:
        pass
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        process.poll()
        try:
            os.killpg(process.pid, 0)
        except ProcessLookupError:
            break
        time.sleep(0.05)
    else:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    process.wait(timeout=3)
    return process.returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--namespace', required=True)
    args = parser.parse_args()
    for key in ('ROS_DOMAIN_ID', 'RMW_IMPLEMENTATION'):
        if not os.environ.get(key):
            parser.error(f'{key} must be explicitly declared by the caller')
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    env = dict(os.environ, PYTHONUNBUFFERED='1', ROS_LOG_DIR=str(output / 'ros-logs'))
    source = Path(__file__).resolve().parents[1] / 'fixtures' / 'src'
    hashes = {str(path.relative_to(source)): hashlib.sha256(path.read_bytes()).hexdigest()
              for path in sorted(source.rglob('*'))
              if path.is_file() and '__pycache__' not in path.parts}
    summary = {
        'schema': 1, 'status': 'failed', 'cwd': os.getcwd(),
        'namespace': args.namespace, 'ROS_DOMAIN_ID': env['ROS_DOMAIN_ID'],
        'RMW_IMPLEMENTATION': env['RMW_IMPLEMENTATION'],
        'source_sha256': hashes,
        'runner_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        'commands': [], 'runtime_watchdog_seconds': 30,
    }
    launch = None
    client = None
    runtime_started = None
    launch_log = output / 'launch.log'
    client_log = output / 'client.log'
    try:
        # Verify the installed interface CLI separately, before the 30-second runtime window.
        for name in ('msg/Packet', 'srv/Correlate', 'action/Accumulate'):
            command = ['ros2', 'interface', 'show', f'rosm_probe_interfaces/{name}']
            entry = {'argv': command, 'watchdog_seconds': 10}
            summary['commands'].append(entry)
            path = output / (name.replace('/', '_') + '.log')
            with path.open('w') as stream:
                result = subprocess.run(command, env=env, stdout=stream,
                                        stderr=subprocess.STDOUT, timeout=10)
            entry['exit_code'] = result.returncode
            if result.returncode:
                raise RuntimeError(f'Interface discovery failed: {name}')

        launch_command = ['ros2', 'launch', 'rosm_probe_py', 'probe.launch.py',
                          f'namespace:={args.namespace}']
        client_command = ['ros2', 'run', 'rosm_probe_py', 'client', '--ros-args',
                          '-r', f'__ns:=/{args.namespace.strip("/")}']
        summary['commands'].extend([{'argv': launch_command}, {'argv': client_command}])
        with launch_log.open('w') as server_stream, client_log.open('w') as client_stream:
            runtime_started = time.monotonic()
            launch = subprocess.Popen(launch_command, env=env, stdout=server_stream,
                                      stderr=subprocess.STDOUT, start_new_session=True)
            client = subprocess.Popen(client_command, env=env, stdout=client_stream,
                                      stderr=subprocess.STDOUT, start_new_session=True)
            summary['launch_pid'] = launch.pid
            summary['client_pid'] = client.pid
            while client.poll() is None:
                if launch.poll() is not None:
                    raise RuntimeError(f'Launch exited early: {launch.returncode}')
                if time.monotonic() - runtime_started >= 30:
                    raise TimeoutError('30-second custom runtime observation window expired')
                time.sleep(0.05)
            summary['client_exit_code'] = client.returncode
            summary['launch_exit_before_cleanup'] = launch.poll()
            if time.monotonic() - runtime_started > 30:
                raise TimeoutError('Client finished outside the 30-second observation window')
            if client.returncode:
                raise RuntimeError(f'Client exited with status {client.returncode}')
            if launch.poll() is not None:
                raise RuntimeError('Launch did not remain running through the observation')
            client_events = events(client_log)
            server_events = events(launch_log)
            summary['client_events'] = client_events
            summary['server_events'] = server_events
            required = ('messages_pass', 'services_pass', 'action_pass', 'custom_probe_pass')
            for name in required:
                if sum(item['event'] == name for item in client_events) != 1:
                    raise RuntimeError(f'Missing or duplicate success observation: {name}')
            counts = {name: sum(item['event'] == name for item in server_events)
                      for name in ('server_ready', 'server_packet', 'server_service', 'server_action')}
            if counts != {'server_ready': 1, 'server_packet': 20,
                          'server_service': 5, 'server_action': 1}:
                raise RuntimeError(f'Server observations incomplete: {counts}')
            summary['status'] = 'passed'
    except Exception as error:
        summary['error'] = repr(error)
    finally:
        if runtime_started is not None:
            summary['runtime_seconds_before_cleanup'] = time.monotonic() - runtime_started
        summary['client_cleanup_exit_code'] = stop(client)
        summary['launch_cleanup_exit_code'] = stop(launch)
        for label, path in [('client', client_log), ('server', launch_log)]:
            if path.exists():
                summary[f'{label}_events'] = events(path)
        (output / 'summary.json').write_text(json.dumps(summary, indent=2, sort_keys=True) + '\n')
    print(json.dumps({'status': summary['status'], 'summary': str(output / 'summary.json'),
                      'error': summary.get('error')}, sort_keys=True))
    return 0 if summary['status'] == 'passed' else 1


if __name__ == '__main__':
    sys.exit(main())
