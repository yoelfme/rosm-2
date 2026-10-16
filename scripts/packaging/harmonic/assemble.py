#!/usr/bin/env python3
"""Assemble a separate development Harmonic payload from one pinned input closure."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess

REPO = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location('ros_assembly_index', REPO/'scripts/packaging/assemble-ros.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)
VERSION = 'harmonic-8.10-dev1'

def disable_original_ogre_default(root, prefix):
    # Harmonic appends OGRE2_RESOURCE_PATH to its compiled default; it does not
    # override that default. A denied original directory throws before the
    # selected path is tried. Remove this one pinned C-string during assembly.
    # The launcher supplies the selected payload's plugin directory explicitly.
    path=root/'lib/gz-rendering-8/engine-plugins/libgz-rendering8-ogre2.8.2.2.dylib'
    before=path.read_bytes();old=str(prefix/'lib/OGRE-Next').encode()+b'\0'
    if before.count(old)!=1:raise RuntimeError('Unexpected Ogre plugin default; review the pinned binary before repair')
    path.write_bytes(before.replace(old,b'\0'*len(old)))
    command=['/usr/bin/codesign','--force','--sign','-',str(path)]
    result=subprocess.run(command,capture_output=True,text=True)
    if result.returncode:raise RuntimeError(result.stderr)
    return {'path':str(path.relative_to(root)),'kind':'disable-original-compiled-ogre-plugin-default','original_default':str(prefix/'lib/OGRE-Next'),'selected_path_variable':'OGRE2_RESOURCE_PATH','before_sha256':common.sha(before),'after_sha256':common.sha(path.read_bytes()),'commands':[{'argv':command,'returncode':result.returncode,'stdout':result.stdout,'stderr':result.stderr}]}

def main():
    p=argparse.ArgumentParser();p.add_argument('--prefix',required=True,type=Path);p.add_argument('--observer',required=True,type=Path);p.add_argument('--output',required=True,type=Path);a=p.parse_args()
    a.prefix=a.prefix.resolve();a.output=a.output.resolve();a.output.mkdir(parents=True,exist_ok=False);root=a.output/VERSION
    lock=(REPO/'runtime-inputs/harmonic/pixi.lock').read_text();packages=[]
    for f in sorted(a.prefix.glob('conda-meta/*.json')):
        item=json.loads(f.read_text())
        if item['url'] not in lock or item['sha256'] not in lock:raise RuntimeError(f'Package not in Harmonic lock: {f.name}')
        if item['name'].startswith('ros-'):raise RuntimeError('ROS dependency in separate Harmonic closure')
        packages.append({k:item.get(k) for k in ['name','version','build','url','sha256','license']})
    subprocess.run(['/bin/cp','-cR',str(a.prefix),str(root)],check=True)
    # Clone source bytes without duplicating dependency caches. Never follow
    # symlinks during deletion/repair of this task-owned copy.
    for directory,dirs,files in os.walk(root,topdown=False,followlinks=False):
        for name in files:
            if name.endswith('.pyc') or name=='CACHEDIR.TAG':(Path(directory)/name).unlink()
        for name in dirs:
            if name=='__pycache__':shutil.rmtree(Path(directory)/name)
    common.write(a.output/'source-index.json',common.index(root))
    repairs=[]
    package_tests=root/'etc/conda/test-files'
    if package_tests.exists():
        removed=common.index(package_tests)
        shutil.rmtree(package_tests)
        repairs.append({'path':'etc/conda/test-files','kind':'exclude-package-build-tests-from-runtime','removed_files':removed})
    def repair(path,data,kind):
        before=path.read_bytes();path.write_bytes(data);repairs.append({'path':str(path.relative_to(root)),'kind':kind,'before_sha256':common.sha(before),'after_sha256':common.sha(data)})
    gz=root/'bin/gz';data=gz.read_text();data=data.replace("'"+str(a.prefix/'share/gz')+"/'", "File.expand_path('../share/gz/', __dir__)")
    data=data.replace("'"+str(a.prefix/'lib/libgz-tools2-backward.2.0.3.dylib')+"'", "File.expand_path('../lib/libgz-tools2-backward.2.0.3.dylib', __dir__)")
    repair(gz,data.encode(),'relative-gz-discovery')
    for path in sorted((root/'share/gz').glob('*.yaml')):
        data=path.read_text();new=data.replace(str(a.prefix/'lib/ruby/gz')+'/', '')
        if new!=data:repair(path,new.encode(),'selected-RUBYLIB-command-discovery')
    # Same bounded Conda re-export repairs exposed by the ROS closure audit.
    for library,dependency in [('libncurses.6.dylib','libtinfo.6.dylib'),('libncursesw.6.dylib','libtinfow.6.dylib'),('libpython3.dylib','libpython3.12.dylib')]:
        path=root/'lib'/library;before=common.sha(path.read_bytes());commands=[]
        for command in [['/usr/bin/install_name_tool','-change',str(a.prefix/'lib'/dependency),'@loader_path/'+dependency,str(path)],['/usr/bin/codesign','--force','--sign','-',str(path)]]:
            r=subprocess.run(command,capture_output=True,text=True);commands.append({'argv':command,'returncode':r.returncode,'stdout':r.stdout,'stderr':r.stderr});assert r.returncode==0,commands
        repairs.append({'path':str(path.relative_to(root)),'kind':'relative-mach-o-reexport-and-development-adhoc-signature','before_sha256':before,'after_sha256':common.sha(path.read_bytes()),'commands':commands})
    # Whole-closure audit exposed these outside the Ogre2 sensor workload.
    for relative,arguments in [
        ('lib/OGRE/Plugin_OctreeZone.1.10.12.dylib',['-rpath',str(a.prefix/'lib/OGRE'),'@loader_path']),
        ('lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader_svg.dylib',['-id','@loader_path/libpixbufloader_svg.dylib']),
    ]:
        path=root/relative;before=common.sha(path.read_bytes());commands=[]
        for command in [['/usr/bin/install_name_tool',*arguments,str(path)],['/usr/bin/codesign','--force','--sign','-',str(path)]]:
            result=subprocess.run(command,capture_output=True,text=True)
            commands.append({'argv':command,'returncode':result.returncode,'stdout':result.stdout,'stderr':result.stderr})
            if result.returncode:raise RuntimeError(commands)
        repairs.append({'path':relative,'kind':'relative-mach-o-search-or-identity-and-development-adhoc-signature','before_sha256':before,'after_sha256':common.sha(path.read_bytes()),'commands':commands})
    repairs.append(disable_original_ogre_default(root,a.prefix))
    shutil.copy2(a.observer,root/'bin/relocation-observer')
    helpers=root/'libexec/rosm-harmonic';helpers.mkdir(parents=True)
    shutil.copy2(REPO/'scripts/packaging/harmonic/launch.py',helpers/'launch.py')
    launcher=root/'bin/rosm-harmonic'
    launcher.write_text('#!/bin/sh\nexec "$(/usr/bin/dirname "$0")/python3.12" -I -B "$(/usr/bin/dirname "$0")/../libexec/rosm-harmonic/launch.py" "$@"\n');launcher.chmod(0o755)
    shutil.copytree(REPO/'fixtures/packaging/harmonic',root/'share/rosm-harmonic/fixture')
    provenance=root/'rosm-provenance';provenance.mkdir();shutil.copyfile(REPO/'runtime-inputs/harmonic/pixi.lock',provenance/'pixi.lock');common.write(provenance/'packages.json',packages);common.write(provenance/'repairs.json',repairs)
    common.write(root/'rosm-artifact-index.json',common.index(root))
    manifest={'schema_version':1,'qualification':'unsigned-development-only','payload_kind':'harmonic','payload_version':VERSION,'artifact_index_sha256':common.sha((root/'rosm-artifact-index.json').read_bytes()),'runtime_lock_sha256':common.sha(lock.encode()),'architecture':'arm64','gz_sim_version':'8.10.0'}
    common.write(a.output/'release.json',manifest)
    commands=[['sw_vers'],['uname','-a'],['xcode-select','-p'],['xcrun','--show-sdk-version'],['xcrun','--show-sdk-path'],['xcrun','clang','--version'],['git','rev-parse','HEAD'],['git','status','--porcelain']]
    common.write(a.output/'assembly.json',{'source_prefix':str(a.prefix),'command':__import__('sys').argv,'manifest':manifest,'packages':len(packages),'repairs':len(repairs),'source_index_sha256':common.sha((a.output/'source-index.json').read_bytes()),'observer_sha256':common.sha(a.observer.read_bytes()),'host':{' '.join(c):subprocess.run(c,cwd=REPO,capture_output=True,text=True).__dict__ for c in commands}})
    print(a.output)
if __name__=='__main__':main()
