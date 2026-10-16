"""Create a local unsigned app wrapper so native UI tools can address the probe."""
from pathlib import Path
import argparse
import plistlib

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('kind', choices=['prerequisite', 'viewport'])
args = parser.parse_args()
viewport = args.kind == 'viewport'
name = 'ROSM Owned 3D Probe' if viewport else 'ROSM Native Probe'
binary = 'viewport' if viewport else 'rosm-native-graphics-probe'
app = root / '.local' / f'{name}.app'
(app / 'Contents/MacOS').mkdir(parents=True, exist_ok=True)
with (app / 'Contents/Info.plist').open('wb') as output:
    plistlib.dump({'CFBundleExecutable': binary, 'CFBundleIdentifier': f'dev.rosm.{args.kind}-probe',
                  'CFBundleName': name, 'CFBundlePackageType': 'APPL', 'CFBundleVersion': '1',
                  'NSHighResolutionCapable': True}, output)
executable = app / 'Contents/MacOS' / binary
if not executable.exists():
    executable.symlink_to(root / '.local/target/aarch64-apple-darwin/debug' / binary)
print(executable)
