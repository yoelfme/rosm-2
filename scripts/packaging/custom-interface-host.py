"""Run inside the relocated host (`rosm exec python -I -B`): build, listen or talk.

build <src> <evidence>: colcon build with the selected payload, as rosm-workspace build_preview does.
listen|talk <overlay>: select the overlay as context::resolve does, then exchange one Probe.
listen-unselected <overlay>: import path only, no overlay environment; must fail.
"""
import ctypes
import json
import os
from pathlib import Path
import subprocess
import sys
import time

prefix = Path(os.environ['ROSM_SELECTED_PREFIX']).resolve()
mode, target = sys.argv[1], Path(sys.argv[2]).resolve()

if mode == 'build':
    evidence = Path(sys.argv[3]).resolve()
    sdk = subprocess.run(['/usr/bin/xcrun', '--sdk', 'macosx', '--show-sdk-path'], capture_output=True, text=True, check=True).stdout.strip()
    env = dict(os.environ, CMAKE_PREFIX_PATH=str(prefix), CONDA_PREFIX=str(prefix), DYLD_LIBRARY_PATH=str(prefix / 'lib'), PYTHONNOUSERSITE='1', SDKROOT=sdk)
    python = str(prefix / 'bin/python')
    argv = [python, '-I', '-B', str(prefix / 'bin/colcon'), '--log-base', str(evidence / 'colcon-log'), 'build', '--merge-install',
            '--build-base', str(evidence / 'build'), '--install-base', str(evidence / 'install'), '--base-paths', str(target),
            '--event-handlers', 'console_direct+', '--cmake-args', '-DPython_EXECUTABLE=' + python, '-DPython3_EXECUTABLE=' + python,
            '-DPython_FIND_VIRTUALENV=ONLY', '-DPython3_FIND_VIRTUALENV=ONLY']
    print(json.dumps({'argv': argv, 'environment': env}), file=sys.stderr, flush=True)
    sys.exit(subprocess.run(argv, env=env, cwd=target).returncode)

overlay = {'AMENT_PREFIX_PATH': f'{target}:{prefix}', 'DYLD_LIBRARY_PATH': f'{target / "lib"}:{prefix / "lib"}'}
if mode in ('listen', 'talk') and any(os.environ.get(k) != v for k, v in overlay.items()):
    # rosm exec clears the environment and selects no overlay. dyld reads
    # DYLD_LIBRARY_PATH only at process start, so restart the same payload
    # Python with the overlay variables that context::resolve sets (#292).
    os.execve(sys.executable, [sys.executable, '-I', '-B', __file__, *sys.argv[1:]], dict(os.environ, **overlay))
sys.path.insert(0, str(target / 'lib/python3.12/site-packages'))
import rclpy  # noqa: E402
from rosm_relocated_interfaces.msg import Probe  # noqa: E402

rclpy.init()
node = rclpy.create_node('rosm_relocated_' + mode.replace('-', '_'))
sent = Probe(text='relocated custom interface', sequence=292, values=[1.5, -2.25])
received = []
deadline = time.monotonic() + 30
if mode == 'talk':
    publisher = node.create_publisher(Probe, '/rosm_relocated_probe', 10)
    while publisher.get_subscription_count() == 0 and time.monotonic() < deadline:
        rclpy.spin_once(node, timeout_sec=0.1)
    if publisher.get_subscription_count() == 0:
        raise SystemExit('no subscriber matched /rosm_relocated_probe within 30 s')
    for _ in range(20):
        publisher.publish(sent)
        rclpy.spin_once(node, timeout_sec=0.1)
else:
    node.create_subscription(Probe, '/rosm_relocated_probe', received.append, 10)
    while not received and time.monotonic() < deadline:
        rclpy.spin_once(node, timeout_sec=0.1)
    if not received:
        raise SystemExit('no Probe message received within 30 s')
    message = received[0]
    if (message.text, message.sequence, list(message.values)) != (sent.text, sent.sequence, list(sent.values)):
        raise SystemExit(f'received fields differ from sent fields: {message}')
lib = ctypes.CDLL(None)
lib._dyld_image_count.restype = ctypes.c_uint32
lib._dyld_get_image_name.argtypes = [ctypes.c_uint32]
lib._dyld_get_image_name.restype = ctypes.c_char_p
images = [lib._dyld_get_image_name(i).decode() for i in range(lib._dyld_image_count())]
selected = (str(prefix) + '/', str(target) + '/', '/usr/lib/', '/System/Library/')
print(json.dumps({
    'mode': mode, 'type': f'{Probe.__module__}.{Probe.__name__}', 'module': sys.modules['rosm_relocated_interfaces.msg'].__file__,
    'received': [{'text': m.text, 'sequence': m.sequence, 'values': list(m.values)} for m in received[:1]],
    'interface_images': [i for i in images if 'rosm_relocated_interfaces' in i],
    'outside_selection': [i for i in images if not str(Path(i).resolve()).startswith(selected) and not i.startswith(selected)],
    'image_count': len(images)}, indent=2))
node.destroy_node()
rclpy.shutdown()
