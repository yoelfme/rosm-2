#!/usr/bin/env python3
"""Assemble an unsigned development app and ROS payload, never alter source prefix."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess

REPO = Path(__file__).resolve().parents[2]
VERSION = 'ros-jazzy-py312-dev1'
def sha(data): return hashlib.sha256(data).hexdigest()
def write(path, data): path.write_text(json.dumps(data, indent=2, sort_keys=True) + '\n')
def index(root, exclusions=()):
    result = {}
    for path in sorted(root.rglob('*')):
        rel = path.relative_to(root).as_posix()
        if rel in exclusions or (path.is_dir() and not path.is_symlink()): continue
        if path.is_symlink():
            if not path.resolve().is_relative_to(root.resolve()): raise RuntimeError(f'External symlink: {path}')
            result[rel] = {'symlink': os.readlink(path), 'sha256': None, 'mode': stat.S_IMODE(path.lstat().st_mode)}
        elif path.is_file(): result[rel] = {'symlink': None, 'sha256': sha(path.read_bytes()), 'mode': stat.S_IMODE(path.stat().st_mode)}
        else: raise RuntimeError(f'Unsupported file: {path}')
    return result

def main():
    p = argparse.ArgumentParser()
    p.add_argument('--prefix', required=True, type=Path)
    p.add_argument('--binary-dir', required=True, type=Path)
    p.add_argument('--output', required=True, type=Path)
    a = p.parse_args()
    a.prefix = a.prefix.resolve()
    a.output.mkdir(parents=True, exist_ok=False)
    root = a.output / 'payloads' / VERSION
    root.parent.mkdir()
    # No cache resolution or package installation: reuse exactly the audited lock.
    lock = (REPO / 'runtime-inputs/ros/pixi.lock').read_text()
    packages = []
    for path in sorted(a.prefix.glob('conda-meta/*.json')):
        item = json.loads(path.read_text())
        if item['url'] not in lock or item['sha256'] not in lock:
            raise RuntimeError(f'Installed package not in selected lock: {path.name}')
        packages.append({k: item.get(k) for k in ['name', 'version', 'build', 'url', 'sha256', 'license']})
    shutil.copytree(a.prefix, root, symlinks=True, ignore=shutil.ignore_patterns('__pycache__', '*.pyc', 'CACHEDIR.TAG'))
    provenance = root / 'rosm-provenance'
    provenance.mkdir()
    shutil.copyfile(REPO / 'runtime-inputs/ros/pixi.lock', provenance / 'pixi.lock')
    shutil.copyfile(REPO / 'runtime-inputs/ros/pixi.toml', provenance / 'pixi.toml')
    write(provenance / 'packages.json', packages)
    source_index = index(root)
    # Source identities retained before any assembly changes; caches omitted.
    write(a.output / 'source-index.json', source_index)
    repairs = []
    # Assembly-only trampoline; the original Python body remains byte-identical.
    # A relative interpreter survives a subsequent move, including spaces.
    prefix_bytes = str(a.prefix).encode()
    for path in sorted(root.rglob('*')):
        if not path.is_file() or path.is_symlink(): continue
        data = path.read_bytes()
        first, _, body = data.partition(b'\n')
        direct = first.startswith(b'#!' + prefix_bytes + b'/bin/python')
        trampoline = first == b'#!/bin/sh' and body.startswith(b"'''exec' \"" + prefix_bytes + b'/bin/python')
        if direct or trampoline:
            if trampoline: _, _, body = body.partition(b'\n')
            relative_python = os.path.relpath(root / 'bin/python', path.parent)
            header = ("#!/bin/sh\n'''exec' \"$(/usr/bin/dirname \"$0\")/" + relative_python + "\" -I -B \"$0\" \"$@\"\n' '''\n").encode()
            path.write_bytes(header + body)
            repairs.append({'path': path.relative_to(root).as_posix(), 'kind': 'relative-python-entrypoint', 'before_sha256': sha(data), 'after_sha256': sha(path.read_bytes()), 'upstream_body_sha256': sha(body), 'original_shebang': first.decode()})
    # Bounded repairs found by the complete Mach-O load-command audit. These
    # re-export shims were not loaded by the first ROS smoke, so audit all images.
    for library, dependency in [('libncurses.6.dylib', 'libtinfo.6.dylib'), ('libncursesw.6.dylib', 'libtinfow.6.dylib'), ('libpython3.dylib', 'libpython3.12.dylib')]:
        path = root / 'lib' / library
        before = sha(path.read_bytes())
        commands = []
        for command in [['/usr/bin/install_name_tool', '-change', str(a.prefix / 'lib' / dependency), '@loader_path/' + dependency, str(path)], ['/usr/bin/codesign', '--force', '--sign', '-', str(path)]]:
            result = subprocess.run(command, capture_output=True, text=True)
            commands.append({'argv': command, 'returncode': result.returncode, 'stdout': result.stdout, 'stderr': result.stderr})
            if result.returncode != 0: raise RuntimeError(commands)
        repairs.append({'path': path.relative_to(root).as_posix(), 'kind': 'relative-mach-o-dependency-and-development-adhoc-signature', 'before_sha256': before, 'after_sha256': sha(path.read_bytes()), 'commands': commands})
    # Upstream rosidl_adapter reads its .idls list with file(STRINGS) and no ENCODING.
    # CMake then keeps only ASCII runs, so a non-ASCII build directory splits each
    # absolute-path tuple and the interface build fails (#295). The .idls file is UTF-8.
    path = root / 'share/rosidl_adapter/cmake/rosidl_adapt_interfaces.cmake'
    data = path.read_bytes()
    old = b'file(STRINGS "${idl_output}" idl_tuples)'
    if data.count(old) != 1: raise RuntimeError('Unexpected rosidl_adapt_interfaces.cmake; review the pinned file before repair')
    path.write_bytes(data.replace(old, b'file(STRINGS "${idl_output}" idl_tuples ENCODING UTF-8)'))
    repairs.append({'path': path.relative_to(root).as_posix(), 'kind': 'utf8-rosidl-adapter-idl-list', 'reason': 'file(STRINGS) without ENCODING cuts non-ASCII build paths (#295)', 'before_sha256': sha(data), 'after_sha256': sha(path.read_bytes())})
    write(provenance / 'repairs.json', repairs)
    write(root / 'rosm-artifact-index.json', index(root))
    app = a.output / 'ROSM.app/Contents'
    (app / 'MacOS').mkdir(parents=True)
    (app / 'Resources').mkdir()
    for name in ['rosm', 'rosm-supervisor']:
        shutil.copy2(a.binary_dir / name, app / 'MacOS' / name)
    shutil.copy2(REPO / 'scripts/packaging/diagnose-ros.py', app / 'Resources/diagnose-ros.py')
    (app / 'Info.plist').write_text('<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>dev.rosm.relocation</string><key>CFBundleExecutable</key><string>rosm</string><key>CFBundleVersion</key><string>0.1.0-dev</string></dict></plist>\n')
    write(app / 'Resources/app-index.json', index(app))
    manifest = {'schema_version': 1, 'qualification': 'unsigned-development-only', 'app_version': '0.1.0-relocation-dev1', 'app_index_sha256': sha((app / 'Resources/app-index.json').read_bytes()), 'ros_version': VERSION, 'ros_index_sha256': sha((root / 'rosm-artifact-index.json').read_bytes()), 'runtime_lock_sha256': sha(lock.encode()), 'architecture': 'aarch64', 'python_abi': '3.12'}
    write(app / 'Resources/release.json', manifest)
    commands = [['sw_vers'], ['uname', '-a'], ['xcode-select', '-p'], ['xcrun', '--show-sdk-version'], ['xcrun', '--show-sdk-path'], ['xcrun', 'clang', '--version'], ['rustc', '-Vv'], ['git', 'rev-parse', 'HEAD']]
    host = { ' '.join(cmd): subprocess.run(cmd, cwd=REPO, capture_output=True, text=True).__dict__ for cmd in commands }
    write(a.output / 'assembly.json', {'command': __import__('sys').argv, 'source_prefix': str(a.prefix), 'source_index_sha256': sha((a.output / 'source-index.json').read_bytes()), 'manifest': manifest, 'host': host, 'repair_count': len(repairs)})
    print(a.output)

if __name__ == '__main__': main()
