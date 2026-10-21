"""Bounded development payload entry point; uses original Harmonic implementations."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import signal
import stat
import subprocess
import sys
import time

ROOT=Path(__file__).resolve().parents[2]
def sha(data):return hashlib.sha256(data).hexdigest()
def write(path,value):path.write_text(json.dumps(value,indent=2)+'\n')
def verify(manifest):
    if manifest.get('schema_version')!=1 or manifest.get('qualification')!='unsigned-development-only' or manifest.get('payload_kind')!='harmonic' or manifest.get('payload_version')!=ROOT.name:raise RuntimeError('Unsupported or incompatible development Harmonic manifest')
    data=(ROOT/'rosm-artifact-index.json').read_bytes()
    if sha(data)!=manifest['artifact_index_sha256']:raise RuntimeError('Harmonic artifact index mismatch; restore the exact selected payload')
    expected=json.loads(data);actual={str(p.relative_to(ROOT)) for p in ROOT.rglob('*') if not p.is_dir() or p.is_symlink()}-{'rosm-artifact-index.json'}
    if actual!=set(expected):raise RuntimeError('Harmonic artifact file set changed; restore the exact selected payload')
    for name,item in expected.items():
        path=ROOT/name
        if Path(name).is_absolute() or '..' in Path(name).parts:raise RuntimeError('Invalid artifact path')
        if stat.S_IMODE(path.lstat().st_mode)!=item['mode']:raise RuntimeError('Artifact mode mismatch: '+name)
        if item['symlink'] is not None:
            if not path.is_symlink() or os.readlink(path)!=item['symlink'] or not path.resolve().is_relative_to(ROOT):raise RuntimeError('Invalid artifact symlink: '+name)
        elif path.is_symlink() or sha(path.read_bytes())!=item['sha256']:raise RuntimeError('Artifact digest mismatch: '+name+'; restore the exact selected payload')
    if sha((ROOT/'rosm-provenance/pixi.lock').read_bytes())!=manifest['runtime_lock_sha256']:raise RuntimeError('Harmonic runtime lock mismatch')

def stop(process,events):
    if process and process.poll() is None:
        for sig,timeout in [(signal.SIGINT,5),(signal.SIGTERM,2),(signal.SIGKILL,5)]:
            events.append({'pid':process.pid,'signal':sig.name,'clock_monotonic_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC)})
            try:os.killpg(process.pid,sig)
            except ProcessLookupError:break
            try:process.wait(timeout=timeout);break
            except subprocess.TimeoutExpired:continue

def main():
    def interrupted(signum,frame):
        raise InterruptedError('Development launcher interrupted by '+signal.Signals(signum).name)
    signal.signal(signal.SIGTERM,interrupted)
    signal.signal(signal.SIGINT,interrupted)
    p=argparse.ArgumentParser();p.add_argument('--manifest',required=True,type=Path);p.add_argument('--state-dir',required=True,type=Path);p.add_argument('--mode',choices=['versions','probe'],default='probe');a=p.parse_args()
    manifest=json.loads(a.manifest.read_text());verify(manifest)
    a.state_dir.mkdir(parents=False,exist_ok=False);state=a.state_dir.resolve()
    for name in ['home','cache','tmp','samples']:(state/name).mkdir()
    env={'HOME':str(state/'home'),'XDG_CACHE_HOME':str(state/'cache'),'TMPDIR':str(state/'tmp'),'PATH':str(ROOT/'bin')+':/usr/bin:/bin','RUBYLIB':str(ROOT/'lib/ruby/gz'),'GZ_CONFIG_PATH':str(ROOT/'share/gz'),'GZ_SIM_RESOURCE_PATH':str(ROOT/'share/rosm-harmonic/fixture/models'),'GZ_SIM_SYSTEM_PLUGIN_PATH':str(ROOT/'lib/gz-sim-8/plugins'),'GZ_SIM_PHYSICS_ENGINE_PATH':str(ROOT/'lib/gz-physics-7/engine-plugins'),'GZ_RENDERING_PLUGIN_PATH':str(ROOT/'lib/gz-rendering-8/engine-plugins'),'GZ_RENDERING_RESOURCE_PATH':str(ROOT/'share/gz/gz-rendering8'),'OGRE2_RESOURCE_PATH':str(ROOT/'lib/OGRE-Next'),'GZ_PARTITION':'rosm-relocation-'+str(os.getpid())+'-'+str(time.time_ns()),'GZ_IP':'127.0.0.1','DYLD_PRINT_LIBRARIES':'1','PYTHONDONTWRITEBYTECODE':'1','LC_ALL':'C.UTF-8'}
    server=[str(ROOT/'bin/ruby'),str(ROOT/'bin/gz'),'sim']+(['--versions'] if a.mode=='versions' else ['-s','-r','-v','4','--iterations','3500',str(ROOT/'share/rosm-harmonic/fixture/world.sdf')])
    observer=[str(ROOT/'bin/relocation-observer'),str(state/'samples')]
    record={'manifest_sha256':sha(a.manifest.read_bytes()),'payload':str(ROOT),'environment':env,'cwd':str(state),'server_command':server,'observer_command':observer,'scope':'bounded unsigned relocation, no product ownership/fidelity qualification','events':[]}
    write(state/'launch.json',record);proc=obs=None
    try:
        with (state/'server.stdout').open('w') as sout,(state/'server.stderr').open('w') as serr,(state/'observer.stdout').open('w') as oout,(state/'observer.stderr').open('w') as oerr:
            if a.mode=='probe':
                obs=subprocess.Popen(observer,env=env,cwd=state,stdout=oout,stderr=oerr,start_new_session=True);record['observer_pid']=obs.pid
                write(state/'launch.json',record)
                deadline=time.monotonic()+15
                while 'READY' not in (state/'observer.stdout').read_text():
                    if obs.poll() is not None or time.monotonic()>deadline:raise RuntimeError('Native observer did not become ready')
                    time.sleep(.05)
            proc=subprocess.Popen(server,env=env,cwd=state,stdout=sout,stderr=serr,start_new_session=True);record['server_pid']=proc.pid
            write(state/'launch.json',record)
            record['server_exit']=proc.wait(timeout=90)
            if obs:time.sleep(.3);stop(obs,record['events']);record['observer_exit']=obs.returncode
            if record['server_exit']!=0 or (obs and record['observer_exit']!=0):raise RuntimeError('Native process failure; inspect original server/observer diagnostics')
    except Exception as error:record['failure']=str(error);raise
    finally:
        signal.signal(signal.SIGTERM,signal.SIG_IGN)
        signal.signal(signal.SIGINT,signal.SIG_IGN)
        stop(proc,record['events']);stop(obs,record['events']);write(state/'launch.json',record)
    verify(manifest)
    print(json.dumps({'result':'native-processes-exited-cleanly','state_dir':str(state),'manifest_sha256':record['manifest_sha256']}))
if __name__=='__main__':
    try:main()
    except Exception as error:print(str(error),file=sys.stderr);raise SystemExit(1)
