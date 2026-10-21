#!/usr/bin/env python3
"""Independent OS inventory and fault injection at the public supervisor boundary."""
import argparse, hashlib, json, os, platform, queue, signal, subprocess, sys, threading, time
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser()
p.add_argument('--binary', type=Path, default=ROOT/'target/debug/rosm-supervisor')
p.add_argument('--output', type=Path, required=True)
p.add_argument('--case', default='all')
a = p.parse_args(); a.binary = a.binary.resolve(); a.output.mkdir(parents=True, exist_ok=False)
if a.case == 'all':
    cases=[f'{target}-{phase}' for target in ['owner','supervisor','guardian','reaper','supervisor+guardian','guardian+reaper','supervisor+reaper','owner+supervisor+guardian'] for phase in ['startup','running','reset']]
    cases += ['takeover-reset','takeover-term-reset','stop-running','all-authorities-reset']
    outcomes=[]
    for name in cases:
        status=subprocess.run([sys.executable,__file__,'--binary',str(a.binary),'--output',str(a.output/name),'--case',name])
        outcomes.extend(json.loads((a.output/name/'results.json').read_text()))
        (a.output/'results.json').write_text(json.dumps(outcomes,indent=2))
        if status.returncode: sys.exit(status.returncode)
    sys.exit(0)


def save(path, value): path.write_text(json.dumps(value, indent=2))
def wait(fn, seconds=10):
    end = time.monotonic()+seconds
    while time.monotonic()<end:
        result = fn()
        if result: return result
        time.sleep(.02)
    raise AssertionError('deadline exceeded')
def inventory():
    rows=[]
    for line in subprocess.check_output(['/bin/ps','-axo','pid=,ppid=,pgid=,stat=,comm='],text=True).splitlines():
        pid,ppid,group,state,name=line.split(maxsplit=4)
        rows.append({'pid':int(pid),'ppid':int(ppid),'group':int(group),'state':state,'name':name})
    return rows
def living(pids): return [r for r in inventory() if r['pid'] in pids and not r['state'].startswith('Z')]
def read_json(path):
    try: return json.loads(path.read_text())
    except (FileNotFoundError,json.JSONDecodeError): return None

def read_records(path):
    rows=[]
    for number,line in enumerate(path.read_bytes().splitlines(keepends=True)):
        try:
            if not line.endswith(b'\n'):raise ValueError('incomplete final record')
            rows.append(json.loads(line))
        except (ValueError,UnicodeDecodeError) as error:
            # A killed writer or live peer may leave a partial final observation.
            # Keep its original bytes and audit the observed tail; never erase it.
            with (a.output/'journal-read-incomplete.jsonl').open('a') as audit:
                audit.write(json.dumps({'path':str(path),'record':number,'reason':str(error),'raw_hex':line.hex()})+'\n')
    return rows

class Run:
    def __init__(self, name, phase='running', owner=False):
        self.directory=a.output/name; self.directory.mkdir(); self.events=[]; self.ids=set(); self.proc=None
        active.append(self)
        self.identity={'context_id':'cleanup-probe','context_generation':1,'run':{'id':name,'generation':1}}
        self.spec={'identity':self.identity,'role':'cleanup_probe','required_operations':['reset_probe','echo'],
                   'executable':sys.executable,'args':[str(ROOT/'scripts/fixtures/escaped-worker.py'),str(self.directory/'launch.json')],
                   'cwd':str(ROOT),'environment':{'FIXTURE_DIRECTORY':str(self.directory),'FIXTURE_PHASE':phase,'PYTHONUNBUFFERED':'1'},
                   'runtime_lock_sha256':hashlib.sha256((ROOT/'Cargo.lock').read_bytes()).hexdigest(),'closure':'infrastructure'}
        save(self.directory/'launch.json',self.spec)
        command=[str(a.binary),'run',str(self.directory/'launch.json'),str(self.directory/'evidence')]
        if owner: command=[sys.executable,str(ROOT/'scripts/fixtures/owner.py'),*command]
        self.stderr=(self.directory/'driver.stderr').open('wb')
        self.proc=subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=self.stderr)
        self.ids.add(self.proc.pid)
        def consume():
            with (self.directory/'events.jsonl').open('wb') as stream:
                for line in self.proc.stdout:
                    stream.write(line);stream.flush()
                    envelope=json.loads(line);self.events.append(envelope.get('event',envelope))
        threading.Thread(target=consume,daemon=True).start()
        self.supervisor=self.event('owner_started')['supervisor_pid'] if owner else self.proc.pid
        self.started=self.event('started');self.guardian=self.started['guardian_pid']
        self.ids.update([self.supervisor,self.guardian,self.started['worker_pid']])
        records=read_records(self.directory/'evidence/guardian.jsonl')
        self.reaper=next(record['value']['pid'] for record in records if record['kind']=='reaper_ready')
        self.ids.add(self.reaper)
        self.helper=wait(lambda:read_json(self.directory/'helper.json'))['pid'];self.ids.add(self.helper)
        self.worker=wait(lambda:read_json(self.directory/'worker.json'))['pid']
        if phase!='startup': self.event('ready')
    def event(self,kind): return wait(lambda:next((e for e in self.events if e['type']==kind),None),5)
    def request(self,op='reset_probe'):
        self.proc.stdin.write((json.dumps({'type':'request','request_id':'1','identity':self.identity,'operation':op,'arguments':{},'timeout_ms':30000})+'\n').encode());self.proc.stdin.flush()
        self.event('acknowledged')
    def cleanup(self):
        # Fallback cleanup is after failure evidence, never counted as runtime success.
        for name in ('helper.json','worker.json'):
            record=read_json(self.directory/name)
            if record:self.ids.add(record['pid'])
        if (self.directory/'evidence/guardian.jsonl').exists():
            for record in read_records(self.directory/'evidence/guardian.jsonl'):
                if record['kind']=='reaper_ready':self.ids.add(record['value']['pid'])
        ownership=read_json(self.directory/'evidence/ownership.json') or {}
        marker=ownership.get('marker')
        for pid in self.ids:
            current=subprocess.run(['/bin/ps','eww','-p',str(pid),'-o','command='],capture_output=True,text=True).stdout
            marker_match=marker and f'ROSM_OWNERSHIP_TOKEN={marker}' in current
            authority_match=str(a.binary) in current and str(self.directory) in current
            own_child=self.proc is not None and pid==self.proc.pid and self.proc.poll() is None
            if not (marker_match or authority_match or own_child):continue
            try: os.kill(pid,signal.SIGKILL)
            except ProcessLookupError: pass
        if self.proc is not None:
            self.proc.wait(timeout=3);self.stderr.close()

active=[];results=[]
def case(target,phase):
    r=Run('subject',phase,owner=target in ('owner','owner+supervisor+guardian','all-authorities'))
    peer=Run('other-run')
    external_path=a.output/'external.json'
    external=subprocess.Popen([sys.executable,str(ROOT/'scripts/fixtures/escaped-worker.py'),'--helper',str(external_path)],start_new_session=True)
    try:
        wait(lambda:read_json(external_path))
        if phase=='reset': r.request()
        before=inventory();save(a.output/'before-injection.json',before)
        helper=next(row for row in before if row['pid']==r.helper)
        assert helper['ppid']==1 and helper['group']!=r.guardian,helper
        assert next(row['name'] for row in before if row['pid']==external.pid)==helper['name']==next(row['name'] for row in before if row['pid']==peer.helper),'negative-control process names differ'
        victims={'owner':[r.proc.pid],'supervisor':[r.supervisor],'guardian':[r.guardian],
                 'reaper':[r.reaper], 'supervisor+guardian':[r.supervisor,r.guardian],
                 'guardian+reaper':[r.guardian,r.reaper], 'supervisor+reaper':[r.supervisor,r.reaper],
                 'owner+supervisor+guardian':[r.proc.pid,r.supervisor,r.guardian],
                 'takeover':[r.supervisor], 'takeover-term':[r.supervisor], 'stop':[], 'all-authorities':[r.proc.pid,r.supervisor,r.guardian,r.reaper]}[target]
        start=time.monotonic();save(a.output/'injection.json',{'target':target,'phase':phase,'pids':victims,'monotonic_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC),'clock':'CLOCK_MONOTONIC'})
        if target=='stop':
            r.proc.stdin.write(b'{"type":"stop"}\n');r.proc.stdin.flush()
        # Freeze every victim first so combined loss cannot accidentally pass via
        # the first victim's still-running neighbour during sequential kill calls.
        with (a.output/'injection-signals.jsonl').open('w') as signals:
            for operation in (signal.SIGSTOP,signal.SIGKILL):
                for pid in victims:
                    requested_ns=time.clock_gettime_ns(time.CLOCK_MONOTONIC)
                    os.kill(pid,operation)
                    signals.write(json.dumps({'pid':pid,'signal':operation,'requested_ns':requested_ns,'returned_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC),'clock':'CLOCK_MONOTONIC'})+'\n');signals.flush()
        if target in ('takeover','takeover-term'):
            wait(lambda:(r.directory/'evidence/cleanup.json').exists())
            if target=='takeover-term':wait(lambda:read_json(r.directory/'evidence/cleanup.json').get('term_dispatched_ns'))
            else:time.sleep(1)
            os.kill(r.guardian,signal.SIGKILL)
            save(a.output/'takeover.json',{'pid':r.guardian,'monotonic_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC),'clock':'CLOCK_MONOTONIC'})
        if target=='all-authorities':
            time.sleep(12.5)
            unresolved=living({r.worker,r.helper})
            assert len(unresolved)==2,'unsupported combination unexpectedly hid the residual processes'
            assert external.poll() is None and len(living(peer.ids))==len(peer.ids)
            save(a.output/'unsupported.json',{'reason':'No cleanup authority remains alive; requires an OS service outside this failure set.', 'unresolved_owned':unresolved,'external_survived':True,'other_run_survived':True})
            return {'supported':False,'unresolved_owned':unresolved,'external_survived':True,'other_run_survived':True}
        wait(lambda:not living(r.ids),14)
        elapsed=time.monotonic()-start
        if target=='stop': assert r.event('stopped')['successful'] is False,'escalated stop incorrectly reported success'
        assert external.poll() is None,'same-named external helper killed'
        assert len(living(peer.ids))==len(peer.ids),'other run affected'
        peer.request('echo');assert peer.event('completed')['outcome']=='success'
        journals='\n'.join(path.read_text() for path in (r.directory/'evidence').glob('*.jsonl'))
        assert 'invalidated' in journals,'live epoch not invalidated'
        if phase=='reset':
            assert '"outcome":"failure"' in journals,'pending request did not fail'
            assert not any(e['type']=='completed' and e['outcome']=='success' for e in r.events),'late completion became current'
            assert (r.directory/'late-observation.json').exists(),'late observation was not attempted'
        worker_signals=[json.loads(x) for x in (r.directory/'worker.signals').read_text().splitlines()]
        assert [x['signal'] for x in worker_signals]==[signal.SIGINT,signal.SIGTERM],worker_signals
        assert 4.9 <= (worker_signals[1]['monotonic_ns']-worker_signals[0]['monotonic_ns'])/1e9 <= 5.6,worker_signals
        assert 9.9 <= elapsed < 14,elapsed
        state=read_json(r.directory/'evidence/cleanup.json')
        assert state['term_at_ns']-state['start_ns']==5_000_000_000
        assert state['nominal_kill_at_ns']-state['term_at_ns']==5_000_000_000
        assert state['kill_at_ns']-state['term_dispatched_ns']==5_000_000_000
        records=[record for path in (r.directory/'evidence').glob('*.jsonl') for record in read_records(path)]
        stages=[record for record in records if record.get('kind') in ['graceful_signal_intent','graceful_signal_returned','shutdown_schedule','term_interval_started','signal_result','term_escalation','kill_escalation','cleanup_complete']]
        save(a.output/'observed-timing.json',{'injection_to_absence_s':elapsed,'shutdown_schedule':state,'stages':sorted(stages,key=lambda row:row['monotonic_ns']), 'watchdog_s':14,'watchdog_is_release_tolerance':False})
        term_returns=[record['monotonic_ns'] for record in stages if record['kind']=='signal_result' and record['value']['signal']==signal.SIGTERM]
        kill_returns=[record['monotonic_ns'] for record in stages if record['kind']=='signal_result' and record['value']['signal']==signal.SIGKILL]
        assert min(kill_returns)-max(term_returns) >= 5_000_000_000,'KILL shortened the interval after actual TERM'
        assert sum(record['kind']=='graceful_signal_intent' for record in stages)==1,stages
        first_signal=next(record for record in stages if record['kind']=='graceful_signal_intent')
        injection=read_json(a.output/'injection.json')
        assert 0 <= first_signal['monotonic_ns']-injection['monotonic_ns'] < 1_000_000_000,'injection and runtime clock domains disagree'
        save(a.output/'negative-controls.json',{'external':external.pid,'other_run':sorted(peer.ids),'surviving':living(peer.ids|{external.pid})})
        return {'cleanup_s':elapsed,'escaped_helper':helper,'external_survived':True,'other_run_survived':True}
    finally:
        save(a.output/'after-injection.json',inventory())
        external.kill();external.wait()

try:
    target,phase=a.case.rsplit('-',1)
    details=case(target,phase);results.append({'case':a.case,'result':'unsupported' if details.get('supported') is False else 'pass',**details})
except Exception as error:
    results.append({'case':a.case,'result':'fail','reason':repr(error)})
finally:
    save(a.output/'results.json',results)
    save(a.output/'host.json',{'platform':platform.platform(),'timestamp_clock':'CLOCK_MONOTONIC','elapsed_clock':time.get_clock_info('monotonic').implementation,'python':sys.version,'command':sys.argv,'binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest(),'source_revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()})
    for r in active:r.cleanup()
print(json.dumps(results),flush=True)
sys.exit(any(r['result']=='fail' for r in results))
