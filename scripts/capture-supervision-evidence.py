#!/usr/bin/env python3
"""Retain a real normal Stop as immutable evaluator input, before any verdict."""
import argparse, ctypes, hashlib, importlib.util, json, os, platform, queue, signal, subprocess, sys, threading, time
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('contract',ROOT/'scripts/check-supervision-evidence.py');contract=importlib.util.module_from_spec(spec);spec.loader.exec_module(contract)
save=contract.save
clock=lambda:time.clock_gettime_ns(time.CLOCK_MONOTONIC)

class Unique(ctypes.Structure):
    _fields_=[('uuid',ctypes.c_ubyte*16),('unique',ctypes.c_uint64),('parent',ctypes.c_uint64),('version',ctypes.c_int32),('original_parent_version',ctypes.c_int32),('reserved',ctypes.c_uint64*2)]
def identify(pid):
    if sys.platform=='darwin':
        info=Unique();lib=ctypes.CDLL('/usr/lib/libproc.dylib',use_errno=True)
        if lib.proc_pidinfo(pid,17,0,ctypes.byref(info),ctypes.sizeof(info))!=ctypes.sizeof(info):return None
        return dict(pid=pid,birth=info.unique,version=info.version)
    try:
        fields=Path(f'/proc/{pid}/stat').read_text().rsplit(')',1)[1].split()
        return dict(pid=pid,birth=int(fields[19]),version=0)
    except FileNotFoundError:return None

def observe(identity):
    current=identify(identity['pid'])
    if current is None or current['birth']!=identity['birth']:return dict(identity=identity,state='absent')
    process=subprocess.run(['/bin/ps','-p',str(identity['pid']),'-o','stat='],capture_output=True,text=True)
    state=process.stdout.strip()
    if not state:return dict(identity=identity,state='absent')
    return dict(identity=current,state='Z' if state.startswith('Z') else 'live')

def main():
    p=argparse.ArgumentParser();p.add_argument('--binary',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();a.binary=a.binary.resolve();a.output.mkdir(parents=True,exist_ok=False);root=a.output.resolve()
    identity=dict(context_id='supervision-evaluator-capture',context_generation=1,run=dict(id='normal-stop',generation=1))
    launch=dict(identity=identity,role='infrastructure_fixture',required_operations=['hold','stale_then_echo'],executable=sys.executable,args=[str(ROOT/'scripts/fixtures/worker.py'),str(root/'launch.json')],cwd=str(ROOT),environment=dict(FIXTURE_MODE='normal',FIXTURE_PIDS=str(root/'pids.json'),PYTHONUNBUFFERED='1'),runtime_lock_sha256=hashlib.sha256((ROOT/'Cargo.lock').read_bytes()).hexdigest(),closure='infrastructure')
    save(root,'launch.json',launch)
    started=clock();external=subprocess.Popen([sys.executable,'-c','import time; time.sleep(60)'],start_new_session=True)
    external_id=identify(external.pid);assert external_id
    proc=None
    try:
        with (root/'driver.stderr').open('wb') as err:
            proc=subprocess.Popen([str(a.binary),'run',str(root/'launch.json'),str(root/'runtime')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=err)
            events=queue.Queue()
            def consume():
                with (root/'events.jsonl').open('wb') as out:
                    for line in proc.stdout:out.write(line);out.flush();events.put(json.loads(line)['event'])
            reader=threading.Thread(target=consume);reader.start()
            def event(kind,rid=None):
                end=time.monotonic()+5
                while time.monotonic()<end:
                    e=events.get(timeout=max(.001,end-time.monotonic()))
                    if e['type']==kind and (rid is None or e.get('request_id')==rid):return e
                raise RuntimeError('missing event '+kind)
            def send(value):proc.stdin.write((json.dumps(value)+'\n').encode());proc.stdin.flush()
            event('ready')
            for rid,op in [('1','stale_then_echo'),('2','hold')]:
                send(dict(type='request',request_id=rid,identity=identity,operation=op,arguments={},timeout_ms=30000));event('acknowledged',rid)
                if rid=='1':event('stale',rid);event('completed',rid)
            ownership=json.loads((root/'runtime/ownership.json').read_text())
            # The launcher registers helpers during cleanup; capture both original PIDs now.
            pids=json.loads((root/'pids.json').read_text());owned=[identify(pid) for pid in pids.values() if pid!=pids['group']]
            assert len(owned)==2 and all(owned)
            before=[observe(id) for id in [*owned,external_id]]
            trigger=clock();send(dict(type='stop'))
            proc.wait(timeout=8);reader.join(timeout=2);assert not reader.is_alive()
            after=[observe(id) for id in [*owned,external_id]];finished=clock()
        for source,dest in [('guardian.jsonl','guardian.jsonl'),('worker.stdout.jsonl','worker.stdout.jsonl'),('ownership.json','ownership.json')]:
            (root/dest).write_bytes((root/'runtime'/source).read_bytes())
        status=root/'runtime/worker.stdout.capture.json'
        if status.exists():
            (root/'worker.stdout.capture.json').write_bytes(status.read_bytes())
            capture=dict(applicability='required',value='worker.stdout.capture.json')
        else:
            capture=dict(applicability='not_applicable',reason='Baseline before bounded diagnostics capture: original uncapped protocol transcript; final worker exit and guardian termination bound the interval.')
        # These are observations, not a copied harness success flag.
        save(root,'observations.json',dict(schema_version=1,clock='CLOCK_MONOTONIC',host_session=subprocess.check_output(['sysctl','-n','kern.bootsessionuuid'],text=True).strip() if sys.platform=='darwin' else Path('/proc/sys/kernel/random/boot_id').read_text().strip(),started_ns=started,trigger_ns=trigger,finished_ns=finished,trigger='normal_stop',before=before,after=after))
        save(root,'case.json',dict(schema_version=1,ruleset='supervision-v1',journal_artifact='guardian.jsonl',worker_artifact='worker.stdout.jsonl',worker_capture=capture,ownership_artifact='ownership.json',observations_artifact='observations.json',identity=identity,pending_requests=dict(applicability='required',value=['2']),external_processes=dict(applicability='required',value=[external_id]),stale_results=dict(applicability='required',value=['1'])))
        save(root,'host.json',dict(platform=platform.platform(),python=sys.version,command=sys.argv,source_revision=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),source_status=subprocess.check_output(['git','status','--porcelain'],cwd=ROOT,text=True),binary_sha256=hashlib.sha256(a.binary.read_bytes()).hexdigest(),supervisor_exit_status=proc.returncode,observation_clock='CLOCK_MONOTONIC'))
        contract.write_index(root,result='blocked')
        manifest=json.loads((root/'manifest.json').read_text());manifest['claim_scope']='normal Stop of registered owned launcher/helper; supervisor exit observed separately; full cleanup-authority matrix and kernel reaping unqualified';manifest['candidate'].update(revision=json.loads((root/'host.json').read_text())['source_revision'],artifact_sha256=hashlib.sha256(a.binary.read_bytes()).hexdigest(),lock_sha256=launch['runtime_lock_sha256']);manifest['host'].update(os=platform.platform(),arch=platform.machine(),cpu=platform.processor() or platform.machine(),memory_bytes=int(subprocess.check_output(['sysctl','-n','hw.memsize'],text=True)) if sys.platform=='darwin' else os.sysconf('SC_PAGE_SIZE')*os.sysconf('SC_PHYS_PAGES'));manifest['execution'].update(planned_duration_s=8,observed_duration_s=(finished-started)/1e9,commands_artifact='host.json',environment_artifact='launch.json');save(root,'manifest.json',manifest)
        index=json.loads((root/'index.json').read_text());index['manifests']=[contract.artifact(root,'manifest.json')];save(root,'index.json',index)
        report=contract.run(a.binary,root,'pass');print(json.dumps(dict(case=report['cases'][0]['outcome'],aggregate=report['gate_result'],output=str(root))))
    finally:
        # Cleanup occurs after original observations and is never evidence of success.
        external.kill();external.wait()
        if proc and proc.poll() is None:proc.kill();proc.wait()
if __name__=='__main__':main()
