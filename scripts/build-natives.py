#!/usr/bin/env python3
"""Build the three native workers beside the window binary (#236).

scene-native, harmonic-native and bridge-native are built against the
repository's Harmonic prefix (runtime-inputs/harmonic, installed with pixi when
absent, or ROSM_HARMONIC_PREFIX) and copied to <target>/debug beside rosm2-app,
where `rosm2 open` finds them (rosm2::open::NATIVES). Each binary keeps one
LC_RPATH to that prefix; a configuration's harmonic_prefix with the same gz
versions (the payload identity rule, harmonic.md) runs against it unchanged.
Idempotent: cmake rebuilds what changed and the copy overwrites."""
import os,shutil,subprocess,sys
from pathlib import Path
root=Path(__file__).resolve().parents[1]
NATIVES=('scene-native','harmonic-native','bridge-native')
manifest=root/'runtime-inputs/harmonic/pixi.toml'
prefix=Path(os.environ.get('ROSM_HARMONIC_PREFIX') or root/'runtime-inputs/harmonic/.pixi/envs/default')
if not (prefix/'bin/cmake').is_file():
    if 'ROSM_HARMONIC_PREFIX' in os.environ:
        sys.exit(f'{prefix} has no bin/cmake; it is not an installed Harmonic prefix')
    subprocess.run(['pixi','install','--locked','--manifest-path',str(manifest)],check=True)
# shortcut: debug profile only, add --profile when rosm2 open serves a release rosm2-app
bin=Path(os.environ.get('CARGO_TARGET_DIR') or root/'target')/'debug'
bin.mkdir(parents=True,exist_ok=True)
for name in NATIVES:
    worker=name.removesuffix('-native')
    build=bin.parent/name
    flags=['-DROSM_NATIVE_TESTS=ON'] if worker=='harmonic' else []
    source=root/'workers'/worker
    cache=build/'CMakeCache.txt'
    cached=[l.split('=',1)[1] for l in cache.read_text().splitlines() if l.startswith('CMAKE_HOME_DIRECTORY:')] if cache.is_file() else []
    # Another checkout sharing this target configured the folder, and cmake refuses a second source (#309).
    if cached and Path(cached[0]).resolve()!=source.resolve():
        print(f'{build} was configured for {cached[0]}; configuring it again for {source}')
        shutil.rmtree(build)
    subprocess.run([str(prefix/'bin/cmake'),'-S',str(source),'-B',str(build),'-G','Ninja',
        f'-DCMAKE_MAKE_PROGRAM={prefix/"bin/ninja"}',f'-DCMAKE_PREFIX_PATH={prefix}',*flags],check=True)
    subprocess.run([str(prefix/'bin/cmake'),'--build',str(build)],check=True)
    shutil.copy2(build/name,bin/name)
    print(bin/name)
