#!/usr/bin/env python3
"""Build a fresh custom interface with the relocated unsigned payload, then load it there (#292)."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
HOST = HERE / 'custom-interface-host.py'
PACKAGE = 'rosm_relocated_interfaces'
MSG = 'string text\nint32 sequence\nfloat64[] values\n'
p = argparse.ArgumentParser()
p.add_argument('--assembly', required=True, type=Path)
p.add_argument('--output', required=True, type=Path)
p.add_argument('--deny-prefix', action='append', default=[])
p.add_argument('--denied-probe', type=Path)
a = p.parse_args()
a.assembly = a.assembly.resolve()
a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=False)
app = a.assembly / 'ROSM.app'
payloads = a.assembly / 'payloads'
manifest = json.loads((app / 'Contents/Resources/release.json').read_text())
def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()
def dump(path, value): path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + '\n')
def tree(root):
    return {p.relative_to(root).as_posix(): ({'symlink': str(p.readlink())} if p.is_symlink() else {'sha256': sha(p)}) for p in sorted(root.rglob('*')) if p.is_symlink() or p.is_file()}
def run(argv, out, timeout=120):
    started = time.monotonic()
    result = subprocess.run(argv, capture_output=True, text=True, timeout=timeout, env=POISON)
    dump(out.with_suffix('.json'), {'argv': argv, 'returncode': result.returncode, 'seconds': round(time.monotonic() - started, 2)})
    out.with_suffix('.stdout').write_text(result.stdout)
    out.with_suffix('.stderr').write_text(result.stderr)
    return result
# The same poisoned ambient environment as check-ros-matrix.py; rosm exec clears it.
POISON = {'PATH': '/unselected/bin', 'PYTHONHOME': '/unselected/python', 'PYTHONPATH': '/unselected/python', 'DYLD_LIBRARY_PATH': '/unselected/lib', 'AMENT_PREFIX_PATH': '/unselected/ros', 'CMAKE_PREFIX_PATH': '/unselected/cmake'}
launcher = []
if a.deny_prefix:
    if not a.denied_probe or not a.denied_probe.is_file():
        raise RuntimeError('Provide an existing --denied-probe file to prove the sandbox restriction')
    profile = a.output / 'deny-development-prefixes.sb'
    profile.write_text('(version 1)\n(allow default)\n(deny file-read* ' + ' '.join('(subpath ' + json.dumps(str(Path(d).resolve())) + ')' for d in a.deny_prefix) + ')\n')
    launcher = ['/usr/bin/sandbox-exec', '-f', str(profile)]
    denial = run(launcher + ['/bin/cat', str(a.denied_probe.resolve())], a.output / 'denial-control')
    assert denial.returncode != 0 and 'Operation not permitted' in denial.stderr, denial.stderr
def host(state, *args):
    return launcher + [str(app / 'Contents/MacOS/rosm'), '--manifest', str(app / 'Contents/Resources/release.json'), '--payload-root', str(payloads), '--state-dir', str(state), 'exec', 'python', '-I', '-B', str(HOST), *map(str, args)]
def write_package(src, msg):
    package = src / PACKAGE
    (package / 'msg').mkdir(parents=True)
    (package / 'msg/Probe.msg').write_text(msg)
    (package / 'package.xml').write_text(f'<?xml version="1.0"?>\n<package format="3"><name>{PACKAGE}</name><version>0.1.0</version><description>Fresh relocation probe interface (#292)</description><maintainer email="dev@example.invalid">Developer</maintainer><license>Apache-2.0</license><buildtool_depend>ament_cmake</buildtool_depend><build_depend>rosidl_default_generators</build_depend><exec_depend>rosidl_default_runtime</exec_depend><member_of_group>rosidl_interface_packages</member_of_group><export><build_type>ament_cmake</build_type></export></package>\n')
    (package / 'CMakeLists.txt').write_text(f'cmake_minimum_required(VERSION 3.16)\nproject({PACKAGE})\nfind_package(ament_cmake REQUIRED)\nfind_package(rosidl_default_generators REQUIRED)\nrosidl_generate_interfaces(${{PROJECT_NAME}} "msg/Probe.msg")\nament_export_dependencies(rosidl_default_runtime)\nament_package()\n')
    return tree(src)
def macho(install, allowed):
    audit = []
    for path in sorted(install.rglob('*')):
        if path.is_symlink() or not path.is_file() or path.read_bytes()[:4] not in (bytes.fromhex('cffaedfe'), bytes.fromhex('cafebabe')): continue
        text = subprocess.run(['/usr/bin/otool', '-l', str(path)], capture_output=True, text=True, check=True).stdout
        paths = [line.split()[1] for line in text.splitlines() if line.strip().startswith(('name /', 'path /'))]
        audit.append({'path': path.relative_to(install).as_posix(), 'absolute_load_paths': paths, 'outside_selection': [x for x in paths if not x.startswith(allowed)]})
    return audit

records = []
try:
    # Three path properties, each in its own case: another user's home, spaces, non-ASCII text.
    cases = [('different-user-path', 'Users/rosm-other', 'Applications/ROSM.app', 'Library/ApplicationSupport/ROSM/payloads', 'ros-work/custom-ws'),
             ('path-with-spaces', 'Users/rosm other', 'Applications/ROSM 2.app', 'Library/Application Support/ROSM 2/payloads', 'ROS work/custom ws'),
             ('non-ascii-path', 'Users/usuario-josé', 'Applications/ROSM-aplicación.app', 'Library/Soporte-de-aplicaciones/ROSM-ñandú/payloads', '../../ascii-workspace/custom-ws')]
    observations = []
    for name, home, app_rel, payload_rel, ws_rel in cases:
        case = a.output / name
        case.mkdir()
        next_app, next_payloads, ws = a.output / home / app_rel, a.output / home / payload_rel, (a.output / home / ws_rel).resolve()
        if next_app.exists() or next_payloads.exists() or ws.exists(): raise RuntimeError('Refusing to replace an existing installation')
        next_app.parent.mkdir(parents=True)
        next_payloads.parent.mkdir(parents=True)
        shutil.move(app, next_app)
        shutil.move(payloads, next_payloads)
        app, payloads = next_app, next_payloads
        root = payloads / manifest['ros_version']
        # Not bundled: the payload holds no package or ament index entry of this name.
        assert not (root / 'share' / PACKAGE).exists() and not (root / 'share/ament_index/resource_index/packages' / PACKAGE).exists()
        if name == 'non-ascii-path':
            # Known upstream limit, recorded and not asserted: rosidl_adapt_interfaces.cmake
            # reads its .idls list with file(STRINGS) and no ENCODING UTF-8, so a non-ASCII
            # build directory is cut at the first non-ASCII byte. The workspace above is ASCII.
            nonascii_ws = a.output / home / 'trabajo-ROS/espacio-ñ'
            write_package(nonascii_ws / 'src', MSG)
            result = run(host(case / 'nonascii-workspace-build-state', 'build', nonascii_ws / 'src', nonascii_ws / 'evidence'), case / 'nonascii-workspace-build', timeout=900)
            observations.append({'case': 'non-ascii-workspace-build', 'host_case': name, 'workspace': str(nonascii_ws), 'returncode': result.returncode,
                                 'result': 'pass' if result.returncode == 0 else 'fail', 'cmake_errors': sorted({l.strip() for l in result.stderr.splitlines() if l.startswith('CMake Error') or 'does not exist' in l or 'out of range' in l})})
        inputs = write_package(ws / 'src', MSG)
        build = ws / 'evidence'
        result = run(host(case / 'build-state', 'build', ws / 'src', build), case / 'build', timeout=900)
        assert result.returncode == 0, f'{name}: custom interface build failed; see {case}/build.stderr'
        install = build / 'install'
        outputs = tree(install)
        audit = macho(install, (str(root) + '/', str(install) + '/', '/usr/lib/', '/System/Library/', '@'))
        dump(case / 'hashes.json', {'inputs': inputs, 'outputs': outputs, 'install': str(install)})
        dump(case / 'macho-audit.json', audit)
        assert not any(i['outside_selection'] for i in audit), audit
        cache = (build / 'build' / PACKAGE / 'CMakeCache.txt').read_text()
        toolchain = {line.split('=', 1)[0]: line.split('=', 1)[1] for line in cache.splitlines() if line.startswith(('CMAKE_C_COMPILER:', 'CMAKE_CXX_COMPILER:', 'CMAKE_OSX_SYSROOT:', 'CMAKE_COMMAND:', 'Python3_EXECUTABLE:', 'ament_cmake_DIR:', 'rosidl_default_generators_DIR:'))}
        dump(case / 'toolchain.json', toolchain)
        assert all(str(Path(v).resolve()).startswith(str(root.resolve()) + '/') for k, v in toolchain.items() if k.endswith(('_DIR:PATH', 'Python3_EXECUTABLE:FILEPATH', 'CMAKE_COMMAND:INTERNAL'))), toolchain
        # Exchange between two separate relocated host processes.
        listener = subprocess.Popen(host(case / 'listen-state', 'listen', install), stdout=(case / 'listen.stdout').open('w'), stderr=(case / 'listen.stderr').open('w'), env=POISON)
        try:
            talker = run(host(case / 'talk-state', 'talk', install), case / 'talk')
            status = listener.wait(timeout=60)
        finally:
            if listener.poll() is None: listener.kill(); listener.wait()
        dump(case / 'listen.json', {'argv': listener.args, 'returncode': status})
        assert talker.returncode == 0, f'{name}: talker failed; see {case}/talk.stderr'
        assert status == 0, f'{name}: listener failed; see {case}/listen.stderr'
        reports = [json.loads((case / f'{role}.stdout').read_text()) for role in ('talk', 'listen')]
        for report in reports:
            assert report['outside_selection'] == [], report['outside_selection']
            assert report['module'].startswith(str(install) + '/'), report['module']
            assert any('rosidl_typesupport_fastrtps_c' in i and i.startswith(str(install) + '/') for i in report['interface_images']), report['interface_images']
        records.append({'case': name, 'result': 'pass', 'real_other_os_user': False, 'app': str(app), 'payloads': str(payloads), 'workspace': str(ws),
                        'input_tree_sha256': hashlib.sha256(json.dumps(inputs, sort_keys=True).encode()).hexdigest(),
                        'output_tree_sha256': hashlib.sha256(json.dumps(outputs, sort_keys=True).encode()).hexdigest(),
                        'received': reports[1]['received'], 'interface_images': reports[1]['interface_images']})
    # Negative controls in the last relocated location; each must fail with its output kept.
    case = a.output / 'negative-controls'
    case.mkdir()
    broken = case / 'broken ws'
    write_package(broken / 'src', 'strng text\n')
    result = run(host(case / 'broken-build-state', 'build', broken / 'src', broken / 'evidence'), case / 'broken-build', timeout=900)
    assert result.returncode != 0, 'a broken .msg must fail the build'
    assert not list((broken / 'evidence/install').rglob('*rosidl_typesupport_fastrtps_c*')), 'failed build left generated type support'
    result = run(host(case / 'unselected-state', 'listen-unselected', install), case / 'unselected-load')
    assert result.returncode != 0, 'a load without the overlay selection must fail'
    assert 'no Probe message received' not in result.stderr, 'unselected load reached the exchange; the control does not test loading'
    records += observations
    records.append({'case': 'negative-controls', 'result': 'pass', 'controls': ['broken-msg-build-fails', 'load-without-overlay-selection-fails']})
except Exception as error:
    (a.output / 'failure.txt').write_text(repr(error) + '\n')
    raise
finally:
    if app.exists() and app != a.assembly / 'ROSM.app': shutil.move(app, a.assembly / 'ROSM.app')
    if payloads.exists() and payloads != a.assembly / 'payloads': shutil.move(payloads, a.assembly / 'payloads')
    dump(a.output / 'results.json', {'manifest': manifest, 'host_script_sha256': sha(HOST), 'check_script_sha256': sha(Path(__file__)), 'msg': MSG, 'cases': records})
print(a.output)
