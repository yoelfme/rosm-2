"""Immutable reference attempt lifecycle, shared without sharing scientific oracles."""
import json
from pathlib import Path
import platform
import shutil
import subprocess
import time

from .integrity import file_digest

IMAGE = 'sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3'


def save(path, value):
    path.write_text(json.dumps(value, indent=2)+'\n')


def run_attempt(*, family_dir, output, assets, request, task, kind, timeout_s=600):
    """Snapshot sources/inputs, run one isolated container, retain failure and index.

    Family callers supply their accepted input selection and workload unchanged.
    The exact common source directory accompanies every new source snapshot so
    these captures never borrow mutable helper bytes from a later checkout.
    """
    out = output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    source = out/'source'
    name = 'rosm-'+task+'-'+str(time.time_ns())
    status = 1
    try:
        shutil.copytree(family_dir, source, ignore=shutil.ignore_patterns('__pycache__'))
        shutil.copytree(Path(__file__).resolve().parent, source/'reference_common',
                        ignore=shutil.ignore_patterns('__pycache__'))
        for destination, original in assets.items():
            if original.is_dir():
                shutil.copytree(original, out/destination)
            else:
                shutil.copyfile(original, out/destination)
        repo = family_dir.parents[1]
        frozen = repo/'construction-source.json'
        if frozen.exists():
            manifest = json.loads(frozen.read_text())
            actual = {p.relative_to(repo).as_posix() for p in repo.rglob('*') if p.is_file()} - {'construction-source.json'}
            if actual != set(manifest['files']):
                raise ValueError('frozen reconstruction source inventory differs')
            for relative, expected in manifest['files'].items():
                path = repo/relative
                if path.is_symlink() or not path.resolve().is_relative_to(repo.resolve()) or file_digest(path) != expected:
                    raise ValueError('frozen reconstruction source differs: '+relative)
            revision, dirty = manifest['revision'], ''
            shutil.copyfile(frozen, out/'construction-source.json')
        else:
            revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=repo, text=True).strip()
            dirty = subprocess.check_output(['git', 'status', '--short'], cwd=repo, text=True)
        save(out/'source-state.json', {
            'revision': revision,
            'dirty_status': dirty,
            'source_snapshot': 'exact source directory hashed in index, revision may precede ongoing work',
            'shared_source_snapshot': 'source/reference_common'})
        save(out/'request.json', request)
        command = ['docker', 'run', '--rm', '--name', name, '--label', 'rosm.task='+task,
                   '--network', 'none', '--env', 'GZ_PARTITION='+name, '--env', 'HOME=/evidence/home',
                   '--mount', f'type=bind,src={out},dst=/evidence',
                   '--mount', f'type=bind,src={source},dst=/source,readonly', IMAGE, 'bash', '-lc',
                   'source /opt/ros/jazzy/setup.bash && python3 /source/container.py']
        save(out/'launcher.json', {'image': IMAGE, 'host_os': platform.platform(),
            'host_arch': platform.machine(),
            'role': 'independent upstream reference construction, not native performance, candidate fidelity, or LAN peer',
            'clock_domains': {'host': 'Python monotonic duration only',
                'container': 'Linux CLOCK_MONOTONIC receipt/truth wall stamps',
                'simulation': 'Gazebo header/UpdateInfo simTime; no host epoch alignment'}, 'command': command})
        with (out/'container.log').open('wb') as log:
            status = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, timeout=timeout_s).returncode
    except Exception as error:
        save(out/'launcher-error.json', {'reason': str(error)})
        try:
            stopped = subprocess.run(['docker', 'stop', '--time', '5', name], capture_output=True,
                                     text=True, timeout=15)
            save(out/'launcher-cleanup.json', {'command': stopped.args, 'status': stopped.returncode,
                'stdout': stopped.stdout, 'stderr': stopped.stderr})
        except Exception as cleanup_error:
            save(out/'launcher-cleanup-error.json', {'reason': str(cleanup_error)})
    finally:
        save(out/'attempt.json', {'status': 'aborted' if request.get('aborted', False) else 'completed' if status == 0 else 'failed',
            'launcher_exit': status, 'construction_acceptance': 'pending checker',
            'release_gate': 'blocked; no calibrated margins or candidate comparison'})
        artifacts = [{'path': path.relative_to(out).as_posix(), 'bytes': path.stat().st_size,
                      'sha256': file_digest(path)} for path in sorted(out.rglob('*')) if path.is_file()]
        save(out/'index.json', {'schema_version': 1, 'kind': kind, 'artifacts': artifacts})
    print(out)
    return status
