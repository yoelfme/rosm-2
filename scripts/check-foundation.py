#!/usr/bin/env python3
"""Black-box checks at the supervisor process boundary; retain every attempt."""
import argparse, copy, hashlib, json, os, platform, queue, signal, subprocess, sys, threading, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--binary', type=Path, default=ROOT/'target/debug/rosm-supervisor')
parser.add_argument('--output', type=Path, required=True)
parser.add_argument('--worker-python', default=sys.executable)
args = parser.parse_args()
args.binary = args.binary.resolve()
args.output.mkdir(parents=True, exist_ok=False)
results=[]

def wait_until(callback, timeout=10):
    deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        value=callback()
        if value: return value
        time.sleep(.02)
    raise AssertionError('deadline exceeded')

def inventory():
    rows=[]
    for line in subprocess.check_output(['/bin/ps','-axo','pid=,ppid=,pgid=,stat='],text=True).splitlines():
        pid,ppid,group,state=line.split()
        rows.append({'pid':int(pid),'ppid':int(ppid),'group':int(group),'state':state})
    return rows

def living(pids):
    return [p for p in inventory() if p['pid'] in pids and not p['state'].startswith('Z')]

class Run:
    def __init__(self,name,mode='normal',owner=False,owned_run=True):
        self.process=None;self.guardian=None;self.stderr=None
        active.append(self)
        self.directory=args.output/name
        self.directory.mkdir()
        self.identity={'context_id':'fixture-context','context_generation':1,'run': {'id':name,'generation':1} if owned_run else None}
        self.spec={'identity':self.identity,'role':'infrastructure_fixture','required_operations':['echo','hold','reset_probe','stale_then_echo'],
                   'executable':str(Path(args.worker_python).absolute()),'args':[str(ROOT/'scripts/fixtures/worker.py'),str(self.directory/'launch.json')],
                   'cwd':str(ROOT),'environment':{'FIXTURE_MODE':mode,'FIXTURE_PIDS':str(self.directory/'pids.json'),'PYTHONUNBUFFERED':'1'},
                   'runtime_lock_sha256':hashlib.sha256((ROOT/'Cargo.lock').read_bytes()).hexdigest(),'closure':'infrastructure'}
        (self.directory/'launch.json').write_text(json.dumps(self.spec,indent=2))
        self.stderr=(self.directory/'driver.stderr').open('wb')
        command=[str(args.binary),'run',str(self.directory/'launch.json'),str(self.directory/'evidence')]
        if owner: command=[sys.executable,str(ROOT/'scripts/fixtures/owner.py')]+command
        self.process=subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=self.stderr)
        self.events=[];self.queue=queue.Queue();self.request_id=0;self.guardian=None
        self.supervisor=self.process.pid
        def consume():
            with (self.directory/'events.jsonl').open('wb') as log:
                for line in self.process.stdout:
                    log.write(line);log.flush()
                    envelope=json.loads(line)
                    value=envelope.get('event',envelope)
                    self.events.append(value);self.queue.put(value)
        threading.Thread(target=consume,daemon=True).start()
        if owner: self.supervisor=self.event('owner_started')['supervisor_pid']
        self.started=self.event('started')
        self.guardian=self.started['guardian_pid']
        self.pids=wait_until(lambda: json.loads((self.directory/'pids.json').read_text()) if (self.directory/'pids.json').exists() else None)
    def event(self,kind,predicate=lambda e:True,timeout=5):
        end=time.monotonic()+timeout
        while time.monotonic()<end:
            try: event=self.queue.get(timeout=max(.001,end-time.monotonic()))
            except queue.Empty: break
            if event['type']==kind and predicate(event): return event
        raise AssertionError(f'missing {kind}: {self.events}')
    def send(self,value):
        self.process.stdin.write((json.dumps(value)+'\n').encode());self.process.stdin.flush()
    def request(self,operation='echo',timeout=2000,identity=None,request_id=None):
        self.request_id+=1
        rid=request_id or str(self.request_id)
        self.send({'type':'request','request_id':rid,'identity':identity or self.identity,'operation':operation,'arguments':{'value':17},'timeout_ms':timeout})
        return rid
    def absent(self,timeout=14):
        pids={self.supervisor,self.guardian,self.pids['worker'],self.pids['helper']}
        wait_until(lambda: not [p for p in inventory() if (p['pid'] in pids or p['group']==self.guardian) and not p['state'].startswith('Z')],timeout)
        final=inventory()
        (self.directory/'final-inventory.json').write_text(json.dumps(final,indent=2))
        self.process.wait(timeout=2)
        return pids
    def stop(self):
        if self.process.poll() is None:
            self.send({'type':'stop'})
        self.absent()
    def cleanup(self):
        # Test cleanup is only a fallback after recording a failure, never pass evidence.
        if self.guardian is None:
            path=self.directory/'evidence/supervisor.jsonl'
            if path.exists():
                for line in path.read_text().splitlines():
                    try:
                        record=json.loads(line)
                        if record['kind']=='guardian_spawned':self.guardian=record['value']['pid']
                    except json.JSONDecodeError:pass
        if self.guardian and any(p['group']==self.guardian and not p['state'].startswith('Z') for p in inventory()):
            try: os.killpg(self.guardian,signal.SIGKILL)
            except ProcessLookupError: pass
        if self.process is not None:
            if self.process.poll() is None: self.process.kill()
            self.process.wait(timeout=3)
        if self.stderr is not None:self.stderr.close()

active=[]
def run(name,fn):
    started=time.monotonic()
    record={'case':name,'started_at':time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime())}
    try:
        fn()
        record['result']='pass'
    except Exception as error:
        record.update(result='fail',reason=repr(error))
    finally:
        record['duration_s']=time.monotonic()-started
        results.append(record)
        for item in active: item.cleanup()
        active.clear()
        (args.output/'results.json').write_text(json.dumps(results,indent=2))
        print(json.dumps(record),flush=True)

def launch(name,**kwargs):
    return Run(name,**kwargs)

def normal():
    r=launch('normal',owned_run=False);r.event('ready')
    r.request('stale_then_echo');r.event('acknowledged');r.event('stale')
    result=r.event('completed');assert result['outcome']=='success' and result['detail']=={'value':17}
    r.request(request_id='1');r.event('rejected')
    r.request(identity={**r.identity,'context_generation':0});r.event('rejected')
    r.request('unknown_operation');r.event('rejected')
    r.stop();assert r.process.returncode==0
    assert 'fixture original stderr: started' in (r.directory/'evidence/worker.stderr').read_text()

def timeout():
    r=launch('timeout');r.event('ready');r.request('hold',timeout=150);r.event('acknowledged')
    assert r.event('completed')['outcome']=='timed_out'
    r.event('invalidated');r.absent()

def rejected(mode):
    r=launch(mode,mode=mode);r.event('invalidated');r.absent()
    assert not any(e['type']=='ready' for e in r.events)
    assert r.process.returncode!=0,'failed handshake/input reported success'

def heartbeat():
    r=launch('heartbeat',mode='no_heartbeat');r.event('ready');r.event('invalidated',timeout=5);r.absent()

def generation():
    r=launch('generation');r.event('ready');r.request('hold',timeout=10000);r.event('acknowledged')
    r.send({'type':'advance_generation'});r.event('invalidated')
    assert r.event('completed')['outcome']=='failure';r.absent()

def death(target,phase,stubborn=False):
    name=f'{target}-{phase}'+('-stubborn' if stubborn else '')
    r=launch(name,owner=target=='ui',mode='startup' if phase=='startup' else 'stubborn' if stubborn else 'normal')
    external=subprocess.Popen([sys.executable,'-c','import time;time.sleep(30)'],start_new_session=True)
    try:
        if phase!='startup': r.event('ready')
        if phase=='reset':
            r.request('reset_probe',timeout=30000);r.event('acknowledged')
            assert not any(e['type']=='completed' for e in r.events)
        before=inventory();(r.directory/'before-injection.json').write_text(json.dumps(before,indent=2))
        pid={'ui':r.process.pid,'supervisor':r.supervisor,'guardian':r.guardian,'worker':r.pids['worker']}[target]
        start=time.monotonic();os.kill(pid,signal.SIGKILL)
        r.absent();elapsed=time.monotonic()-start
        assert elapsed<14,elapsed
        assert external.poll() is None,'external peer terminated'
        journal=(r.directory/'evidence/guardian.jsonl').read_text()
        if target!='guardian': assert 'invalidated' in journal
        if phase=='reset' and target!='guardian': assert '"outcome":"failure"' in journal
        if phase=='reset' and target=='guardian':
            supervisor_journal=(r.directory/'evidence/supervisor.jsonl').read_text()
            assert '"outcome":"failure"' in supervisor_journal and '"request_id":"1"' in supervisor_journal
        if stubborn: assert 'term_escalation' in journal and 'kill_escalation' in journal
        (r.directory/'injection.json').write_text(json.dumps({'target':target,'phase':phase,'cleanup_s':elapsed,'external_pid':external.pid,'external_survived':True},indent=2))
    finally:
        external.terminate();external.wait()

run('correlation, stale generations, rejection, observer-only context, normal stop',normal)
run('acknowledgement is not completion; timeout invalidates',timeout)
for mode in ['bad_major','bad_lock','missing_capability','malformed','oversize']:run(mode,lambda mode=mode:rejected(mode))
run('missing heartbeat invalidates',heartbeat)
run('advance generation fails pending and requires explicit replacement',generation)
for target in ['ui','supervisor']:
    for phase in ['startup','running','reset']: run(f'{target} killed during {phase}',lambda target=target,phase=phase:death(target,phase))
run('guardian killed; supervisor fallback',lambda:death('guardian','running'))
run('guardian killed with pending command; supervisor fails request',lambda:death('guardian','reset'))
run('worker killed; helpers cleaned',lambda:death('worker','running'))
run('worker killed with pending command; guardian fails request',lambda:death('worker','reset'))
run('supervisor killed; stubborn descendants escalated',lambda:death('supervisor','running',stubborn=True))
(args.output/'host.json').write_text(json.dumps({'platform':platform.platform(),'machine':platform.machine(),'driver_python':sys.version,'worker_python':args.worker_python,'command':sys.argv},indent=2))
sys.exit(any(r['result']!='pass' for r in results))
