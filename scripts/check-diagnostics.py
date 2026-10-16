#!/usr/bin/env python3
"""Recovery acceptance at real process and fresh CLI boundaries; retain every attempt."""
import argparse, hashlib, json, os, platform, queue, shutil, signal, subprocess, sys, threading, time
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser()
p.add_argument('--binary', type=Path, required=True)
p.add_argument('--output', type=Path, required=True)
p.add_argument('--case', default='all', help='optional case-name substring')
a = p.parse_args()
a.output.mkdir(parents=True, exist_ok=False)
a.binary = a.binary.resolve()
results = []
active = []
def save(path, value):
    path.write_text(json.dumps(value, indent=2)+'\n')
class Run:
    def __init__(self, name, generation=1, secrets=False, owner=False, wait=True, mode="normal"):
        self.path = a.output/name
        self.path.mkdir()
        self.identity = {'context_id':'diagnostics-context','context_generation':3,'run':{'id':'diagnostic-run','generation':generation}}
        self.spec = {'identity':self.identity,'role':'diagnostic_fixture','required_operations':['hold'],
                     'executable':sys.executable,'args':[str(ROOT/'scripts/fixtures/diagnostic-worker.py'),str(self.path/'source.json')],
                     'cwd':str(ROOT),'environment':{'PYTHONUNBUFFERED':'1','DIAGNOSTIC_MODE':mode},
                     'runtime_lock_sha256':hashlib.sha256((ROOT/'Cargo.lock').read_bytes()).hexdigest(),'closure':'infrastructure'}
        if secrets:
            self.spec['environment'].update({'DIAGNOSTIC_SECRET':'SYNTHETIC_ENV_CANARY',
                'SERVICE_URL':'https://user:SYNTHETIC_URL_CANARY@invalid.test/?api_key=SYNTHETIC_QUERY_CANARY',
                'AMENT_PREFIX_PATH':'/selected/overlay-a:/selected/overlay-b:/selected/base'})
            self.spec['args'] += ['--password','SYNTHETIC_ARG_CANARY','--api-key=SYNTHETIC_KEY_CANARY',
                self.spec['environment']['SERVICE_URL'],'SYNTHETIC_ENV_CANARY',
                'https://invalid.test/path?access_token=SYNTHETIC_URL_QUERY_CANARY','SYNTHETIC_OPAQUE_CANARY']
            self.spec['secret_argument_indices']=[len(self.spec['args'])-1]
        save(self.path/'source.json', self.spec)
        self.err = (self.path/'driver.stderr').open('wb')
        command=[str(a.binary),'run',str(self.path/'source.json'),str(self.path/'evidence')]
        if owner:command=[sys.executable,str(ROOT/'scripts/fixtures/owner.py')]+command
        self.process = subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=self.err)
        self.supervisor=self.process.pid
        self.events = []
        self.queue = queue.Queue()
        active.append(self)
        def consume():
            with (self.path/'events.jsonl').open('wb') as file:
                for line in self.process.stdout:
                    file.write(line);file.flush()
                    envelope=json.loads(line)
                    value=envelope.get('event',envelope)
                    self.events.append(value);self.queue.put(value)
        threading.Thread(target=consume,daemon=True).start()
        if owner:self.supervisor=self.event('owner_started')['supervisor_pid']
        if wait:
            self.started=self.event('started')
            self.event('ready')
    def event(self, kind, timeout=6):
        end=time.monotonic()+timeout
        while time.monotonic()<end:
            try: value=self.queue.get(timeout=max(.001,end-time.monotonic()))
            except queue.Empty:break
            if value['type']==kind:return value
        raise AssertionError(f'missing {kind}: {self.events}')
    def send(self, value):
        self.process.stdin.write((json.dumps(value)+'\n').encode());self.process.stdin.flush()
    def stop(self):
        self.send({'type':'stop'})
        assert self.process.wait(timeout=10)==0
    def reopen(self):
        result=subprocess.run([str(a.binary),'recover',str(self.path/'evidence')],capture_output=True)
        (self.path/'recovered.json').write_bytes(result.stdout)
        (self.path/'recovered.stderr').write_bytes(result.stderr)
        assert result.returncode==0, result.stderr.decode()
        return json.loads(result.stdout)
    def settled(self):
        end=time.monotonic()+10
        while time.monotonic()<end:
            path=self.path/'evidence/cleanup.json'
            try:
                if json.loads(path.read_text())['complete']:
                    # Wait until the recovery journal has recorded its terminal state.
                    time.sleep(.25)
                    return
            except (OSError,ValueError,KeyError):pass
            time.sleep(.025)
        raise AssertionError('cleanup was not durably completed')
    def cleanup(self):
        if self.process.poll() is None:
            self.process.kill();self.process.wait(timeout=10)
        self.err.close()
def case(name, fn):
    if a.case != 'all' and a.case not in name:return
    start=time.monotonic()
    try:fn();result={'case':name,'result':'pass'}
    except Exception as exc:result={'case':name,'result':'fail','reason':repr(exc)}
    finally:
        for run in active:run.cleanup()
        active.clear()
    result['duration_s']=time.monotonic()-start
    results.append(result);save(a.output/'results.json',results);print(json.dumps(result),flush=True)
def normal():
    r=Run('normal');r.stop();report=r.reopen()
    assert report['historical'] is True and report['live'] is False and report['commands_replayed']==0
    assert report['state']=='completed' and report['incomplete']==[]
    assert report['metadata']['launch']['identity']==r.identity
    streams={s['stream']:s for s in report['streams']}
    stderr=streams['stderr']
    assert bytes.fromhex(stderr['raw_hex'])==b'original stderr first\r\nsecond\x00\xff\noriginal final stderr without newline\xff'
    assert b'"type": "hello"' in bytes.fromhex(streams['stdout']['raw_hex'])
    for stream in streams.values():
        assert stream['source']['launcher']['pid']==r.started['worker_pid']
        assert stream['clock']['name']=='CLOCK_MONOTONIC'
        assert stream['clock']['meaning']=='collector read completion; not writer emission time'
        assert [x['sequence'] for x in stream['records']]==list(range(len(stream['records'])))
        assert sum(x['length'] for x in stream['records'])==len(bytes.fromhex(stream['raw_hex']))
def secrets():
    r=Run('secret-metadata', secrets=True);r.stop();report=r.reopen()
    launch=report['metadata']['launch']
    assert launch['environment']['AMENT_PREFIX_PATH']=='/selected/overlay-a:/selected/overlay-b:/selected/base'
    for path in (r.path/'evidence').rglob('*'):
        if path.is_file():
            content=path.read_bytes()
            for word in ['SYNTHETIC_ENV_CANARY','SYNTHETIC_URL_CANARY','SYNTHETIC_QUERY_CANARY','SYNTHETIC_ARG_CANARY','SYNTHETIC_KEY_CANARY','SYNTHETIC_URL_QUERY_CANARY','SYNTHETIC_OPAQUE_CANARY']:
                assert word.encode() not in content, (path, word)
    assert report['metadata']['implementation']['source_revision']
    assert len(report['metadata']['implementation']['binary_sha256'])==64
    assert launch['runtime_lock_sha256']==r.spec['runtime_lock_sha256']
    assert launch['cwd']==str(ROOT) and launch['args'][0].endswith('diagnostic-worker.py')
def interrupted(target):
    r=Run('loss-'+target, owner=target=='owner')
    r.send({'type':'request','request_id':'1','identity':r.identity,'operation':'hold','arguments':{},'timeout_ms':30000})
    r.event('acknowledged')
    pid={'worker':r.started['worker_pid'],'supervisor':r.supervisor,'owner':r.process.pid}[target]
    os.kill(pid,signal.SIGKILL)
    r.process.wait(timeout=10)
    r.settled()
    before={str(p.relative_to(r.path/'evidence')):hashlib.sha256(p.read_bytes()).hexdigest() for p in (r.path/'evidence').rglob('*') if p.is_file()}
    report=r.reopen()
    after={str(p.relative_to(r.path/'evidence')):hashlib.sha256(p.read_bytes()).hexdigest() for p in (r.path/'evidence').rglob('*') if p.is_file()}
    assert before==after,'recovery mutated original history'
    assert report['state'] in ('failed','interrupted') and not report['live'] and report['commands_replayed']==0
    assert bytes.fromhex(report['streams'][1]['raw_hex']).startswith(b'original stderr first\r\nsecond\x00\xff\n')
    events=[row['value']['event'] for rows in report['journals'].values() for row in rows if row['kind']=='event']
    assert any(e['type']=='completed' and e['request_id']=='1' and e['outcome']=='failure' for e in events)
    assert report['cleanup']['complete']
    if target=='worker':assert report['termination']['signal']==signal.SIGKILL and report['termination']['code'] is None
def startup():
    r=Run('startup-owner-loss', secrets=True, owner=True, wait=False)
    os.kill(r.process.pid,signal.SIGKILL);r.process.wait(timeout=10)
    # Bootstrap may finish before injection; neither outcome can revive a run.
    end=time.monotonic()+10
    while time.monotonic()<end:
        try:os.kill(r.supervisor,0)
        except ProcessLookupError:break
        time.sleep(.025)
    else:raise AssertionError('startup supervisor survived its owner')
    report=r.reopen()
    assert report['historical'] and not report['live'] and report['state'] in ('failed','interrupted')
    for path in (r.path/'evidence').rglob('*'):
        if path.is_file():assert b'SYNTHETIC_' not in path.read_bytes(),path
def incomplete():
    r=Run('incomplete-original');r.stop();original=r.reopen()
    durable=bytes.fromhex(original['streams'][0]['raw_hex'])
    copied=r.path/'damaged-evidence';shutil.copytree(r.path/'evidence',copied)
    with (copied/'guardian.jsonl').open('ab') as file:file.write(b'{"kind":"event","value":')
    with (copied/'worker.stdout.index.jsonl').open('ab') as file:file.write(b'{"sequence":')
    (copied/'worker.stderr').unlink()
    result=subprocess.run([str(a.binary),'recover',str(copied)],capture_output=True)
    (r.path/'damaged-recovery.json').write_bytes(result.stdout)
    assert result.returncode==0,result.stderr
    report=json.loads(result.stdout)
    assert bytes.fromhex(report['streams'][0]['raw_hex'])==durable
    assert any('guardian.jsonl: incomplete final record' in error for error in report['incomplete'])
    assert any('worker.stdout.index.jsonl: incomplete final record' in error for error in report['incomplete'])
    assert any('worker.stderr:' in error for error in report['incomplete'])
    assert report['journals']['guardian'], 'earlier durable observations disappeared'
    before={str(p):p.read_bytes() for p in (r.path/'evidence').rglob('*') if p.is_file()}
    collision=subprocess.run([str(a.binary),'run',str(r.path/'source.json'),str(r.path/'evidence')],input=b'',capture_output=True)
    assert collision.returncode!=0
    assert before=={str(p):p.read_bytes() for p in (r.path/'evidence').rglob('*') if p.is_file()}
def overflow_and_generations():
    first=Run('generation-one',generation=1,mode='overflow')
    second=Run('generation-two',generation=2)
    first.send({'type':'request','request_id':'1','identity':first.identity,'operation':'hold','arguments':{},'timeout_ms':30000})
    first.event('acknowledged',timeout=20)
    first.stop();before=first.reopen();second.stop();after=first.reopen();other=second.reopen()
    assert before==after,'another generation changed historical records'
    stream=before['streams'][1]
    assert len(bytes.fromhex(stream['raw_hex']))==1024*1024
    assert stream['bytes_seen']>3_000_000 and stream['bytes_dropped']==stream['bytes_seen']-1024*1024
    assert stream['records_dropped']>0 and stream['records_retained']<=4096 and stream['eof']
    assert any('bounded capture dropped bytes' in error for error in before['incomplete'])
    assert before['metadata']['launch']['identity']['run']['generation']==1
    assert other['metadata']['launch']['identity']['run']['generation']==2
    assert other['incomplete']==[]
    for report, generation in [(before,1),(other,2)]:
        for stream in report['streams']:
            assert stream['source']['identity']['run']['generation']==generation
case('partial final records and missing artifact preserve earlier history and refuse overwrite',incomplete)
case('concurrent generations remain isolated with bounded counted diagnostic overflow',overflow_and_generations)
for target in ['worker','supervisor','owner']:
    case(f'{target} death retains interrupted historical diagnostics without replay',lambda target=target:interrupted(target))
case('startup owner death does not persist private bootstrap or revive execution',startup)
case('selected launch metadata excludes environment, argument and URL secret canaries',secrets)
case('fresh process reopens byte-exact source-stamped historical output',normal)
save(a.output/'host.json',{'platform':platform.platform(),'python':sys.version,'argv':sys.argv})
sys.exit(not results or any(r['result']!='pass' for r in results))
