#!/usr/bin/env python3
"""Real native reset checks at the public CLI; preserve every attempt and native trace."""
import argparse
import ctypes
import hashlib
import platform
import json
import os
from pathlib import Path
import queue
import signal
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
# The owned program left the configuration (#189); the cases program_stop and credential return with the program beside the simulation (#192).
CASES = ['custom_world','empty','reset','reset_at_start','deadline','recorder_stop','rejection','transport_timeout','world_failure','owner_kill','supervisor_kill']
p = argparse.ArgumentParser()
p.add_argument('--binary', type=Path, default=ROOT/'target/debug/rosm-supervisor')
p.add_argument('--ros-prefix', type=Path, required=True)
p.add_argument('--harmonic-prefix', type=Path, required=True)
p.add_argument('--native', type=Path, required=True)
p.add_argument('--output', type=Path, required=True)
p.add_argument('--case', choices=CASES, default='reset')
a = p.parse_args()
for name in ['binary','ros_prefix','harmonic_prefix','native','output']:
    setattr(a,name,getattr(a,name).resolve())
a.output.mkdir(parents=True, exist_ok=False)
result = {'case':a.case,'result':'fail','command':sys.argv,
          'revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),
          'working_tree':subprocess.check_output(['git','status','--short'],cwd=ROOT,text=True),
          'host':platform.platform(),'binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest()}
clients = []
peers = []
logs = []

def save(name,value):
    (a.output/name).write_text(json.dumps(value,indent=2)+'\n')

def wait(fn, timeout=15):
    end = time.monotonic()+timeout
    while time.monotonic()<end:
        value=fn()
        if value: return value
        time.sleep(.02)
    raise AssertionError('bounded wait expired')

def inventory():
    rows=[]
    for line in subprocess.check_output(['/bin/ps','-axo','pid=,ppid=,pgid=,stat='],text=True).splitlines():
        pid,ppid,group,state=line.split()
        rows.append({'pid':int(pid),'ppid':int(ppid),'group':int(group),'state':state})
    return rows

class Unique(ctypes.Structure):
    # Same kernel birth identity used by the native ownership registry.
    _fields_=[('uuid',ctypes.c_ubyte*16),('unique',ctypes.c_uint64),('parent',ctypes.c_uint64),('version',ctypes.c_int32),('original_parent_version',ctypes.c_int32),('reserved',ctypes.c_uint64*2)]

def identify(pid):
    info=Unique();lib=ctypes.CDLL('/usr/lib/libproc.dylib',use_errno=True)
    if lib.proc_pidinfo(pid,17,0,ctypes.byref(info),ctypes.sizeof(info))!=ctypes.sizeof(info): return None
    return {'pid':pid,'birth':info.unique,'version':info.version}

def native_env(domain):
    return {'PATH':str(a.ros_prefix/'bin')+':/usr/bin:/bin','AMENT_PREFIX_PATH':str(a.ros_prefix),
        'DYLD_LIBRARY_PATH':str(a.ros_prefix/'lib'),'ROS_DOMAIN_ID':str(domain),'ROS_DISTRO':'jazzy',
        'ROS_AUTOMATIC_DISCOVERY_RANGE':'LOCALHOST','RMW_IMPLEMENTATION':'rmw_fastrtps_cpp',
        'SKIP_DEFAULT_XML':'1','PYTHONUNBUFFERED':'1','ROS_LOG_DIR':str(a.output/'external-ros-logs')}

def spawn_peer(name, command, env):
    log=(a.output/(name+'.stderr')).open('w');logs.append(log)
    out=(a.output/(name+'.stdout')).open('w');logs.append(out)
    peer=subprocess.Popen(command,env=env,stdout=out,stderr=log,start_new_session=True,text=True)
    peers.append(peer)
    save(name+'.command.json',{'pid':peer.pid,'argv':command,'environment':env})
    return peer

class Client:
    def __init__(self,name,command,owner=False):
        self.name=name;self.events=[];self.queue=queue.Queue();self.sequence=0;self.identity=None
        if owner: command=[sys.executable,str(ROOT/'scripts/fixtures/owner.py')]+command
        save(name+'.command.json',command)
        err=(a.output/(name+'.stderr')).open('w');logs.append(err)
        self.process=subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=err,text=True)
        clients.append(self)
        def consume():
            with (a.output/(name+'.events.jsonl')).open('w') as log:
                for line in self.process.stdout:
                    log.write(line);log.flush()
                    item=json.loads(line);self.events.append(item);self.queue.put(item)
        threading.Thread(target=consume,daemon=True).start()
        self.coordinator=self.event('owner_started')['supervisor_pid'] if owner else self.process.pid
        self.identity=self.event('ready',timeout=50)['stamp']['identity']
    def event(self,kind,timeout=35,predicate=lambda e:True):
        end=time.monotonic()+timeout
        while time.monotonic()<end:
            try: item=self.queue.get(timeout=.1)
            except queue.Empty:
                if self.process.poll() is not None: break
                continue
            body=item.get('event',item)
            if body['type']==kind and predicate(body): return item
        raise AssertionError('missing '+kind+': '+repr(self.events[-5:]))
    def send(self,value):
        self.process.stdin.write(json.dumps(value)+'\n');self.process.stdin.flush()
    def request(self,operation,args=None,timeout=25000,identity=None):
        self.sequence+=1
        self.send({'type':'request','identity':identity or self.identity,'request_id':str(self.sequence),
            'operation':operation,'arguments':args or {},'timeout_ms':timeout})
        return str(self.sequence)
    def completed(self,request_id):
        return self.event('completed',predicate=lambda e:e['request_id']==request_id)['event']
    def call(self,operation,args=None):
        done=self.completed(self.request(operation,args))
        assert done['outcome']=='success',done
        return done['detail']
    def stop(self):
        self.send({'type':'stop'});self.process.wait(timeout=18)
        assert self.process.returncode==0,self.events[-5:]

def native_child(role):
    for line in (a.output/'run'/role/'worker.stderr').read_text().splitlines():
        try: value=json.loads(line)
        except ValueError: continue
        if 'child_pid' in value: return value['child_pid']
    raise AssertionError('missing native child identity')

def recording_ready(generation):
    # Nonauthoritative readiness hint only: a live byte copy can race writes
    # and is not a consistent SQLite snapshot. Never open the recorder's live
    # database with SQLite: even a read-only connection can block its writer.
    # Clean-stop upstream metadata, record readback and hashes remain mandatory.
    def stored():
        paths=list((a.output/'run'/f'bag-g{generation}').glob('*.db3'))
        counts={}
        error=None
        if paths:
            try:
                with tempfile.TemporaryDirectory(prefix='rosm-recording-readiness-') as tmp:
                    copied=Path(tmp)/'live-copy.db3'
                    copied.write_bytes(paths[0].read_bytes())
                    database=sqlite3.connect(copied.as_uri()+'?mode=ro',uri=True,timeout=.1)
                    try:
                        counts=dict(database.execute('SELECT topics.name, COUNT(*) FROM messages JOIN topics ON topics.id=messages.topic_id GROUP BY topics.name'))
                    finally:
                        database.close()
            except (OSError,sqlite3.DatabaseError) as failure:
                error=repr(failure)
        with (a.output/'recording-readiness.jsonl').open('a') as log:
            log.write(json.dumps({'generation':generation,'observed_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC),
                'observation_method':'nonauthoritative_unlocked_live_byte_copy_not_consistent_snapshot',
                'authoritative':False,'copied_counts_hint':counts,'copy_read_error':error})+'\n')
        program_log=a.output/'lab-program.stdout'
        received='native external command received ' in program_log.read_text()
        return received and counts.get('/reset_probe/data',0)>=3 and counts.get('/reset_probe/command',0)>=3
    wait(stored,timeout=30)

def cleanup_proof():
    ownership=[]
    for path in sorted((a.output/'run').rglob('ownership.json')):
        item=json.loads(path.read_text());item['role']=str(path.parent.relative_to(a.output/'run'));ownership.append(item)
    expected={int(pid) for record in ownership for pid in record['known']}
    expected_identities=[identity for record in ownership for identity in record['known'].values()]
    end=time.monotonic()+12
    while True:
        rows=inventory();live={r['pid'] for r in rows if not r['state'].startswith('Z')}
        remaining=sorted(expected&live)
        if not remaining or time.monotonic()>end: break
        time.sleep(.1)
    save('ownership-inventory.json',ownership)
    save('inventory-after.json',{'observed_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC),'processes':rows,'remaining_owned':remaining})
    assert not remaining,remaining
    save('stable-identities-after.json',{'owned':[{'expected':identity,'actual':identify(identity['pid'])} for identity in expected_identities],
        'external':[{'expected':identity,'actual':identify(identity['pid'])} for identity in external_identities]})
    assert all(identify(identity['pid']) and identify(identity['pid'])['birth']==identity['birth'] for identity in external_identities)
    # Process disappearance precedes the authority's durable cleanup-complete
    # record by a few polling intervals; await that actual record, not a sleep.
    def journals_complete():
        for path in (a.output/'run').rglob('ownership.json'):
            rows=[]
            for journal in [path.parent/'guardian.jsonl',path.parent/'reaper.jsonl']:
                for line in journal.read_text().splitlines():
                    try: rows.append(json.loads(line))
                    except ValueError: pass
            if not any(r['kind']=='cleanup_complete' for r in rows): return False
        return True
    wait(journals_complete,timeout=max(.1,end-time.monotonic()))
    summaries=[]
    for path in sorted((a.output/'run').rglob('ownership.json')):
        rows=[]
        for journal in [path.parent/'guardian.jsonl',path.parent/'reaper.jsonl']:
            rows += [json.loads(line) for line in journal.read_text().splitlines()]
        attempts=[r for r in rows if r['kind']=='graceful_signal_intent']
        assert len(attempts)==1,(path,len(attempts))
        completed=[r for r in rows if r['kind']=='cleanup_complete']
        assert completed,(path,'no cleanup completion')
        signals=[r for r in rows if r['kind']=='signal_result' and r['value']['dispatched']]
        start=attempts[0]['monotonic_ns']
        for row in signals:
            delta=(row['monotonic_ns']-start)/1e9
            if row['value']['signal']==signal.SIGTERM: assert delta>=5,(path,delta)
            if row['value']['signal']==signal.SIGKILL: assert delta>=7,(path,delta)
        summaries.append({'role':str(path.parent.relative_to(a.output/'run')),'graceful_attempts':len(attempts),'signals':signals,'cleanup_complete':completed})
    save('cleanup-verification.json',summaries)

try:
    peer=spawn_peer('external-peer',[str(a.ros_prefix/'bin/python'),'-I','-B',str(ROOT/'scripts/reset/external.py'),'/reset_probe/command'],native_env(84))
    unrelated=spawn_peer('unrelated-peer',[str(a.ros_prefix/'bin/python'),'-I','-B',str(ROOT/'scripts/reset/external.py'),'/unrelated/data'],native_env(85))
    wait(lambda:(a.output/'external-peer.stdout').stat().st_size and (a.output/'unrelated-peer.stdout').stat().st_size)
    bag=a.output/'unrelated-bag'
    independent_recorder=spawn_peer('unrelated-recorder',[str(a.ros_prefix/'bin/python'),'-I','-B','-c','from ros2cli.cli import main; main()',
        'bag','record','--storage','sqlite3','--disable-keyboard-controls','--output',str(bag),'--topics','/unrelated/data'],native_env(85))
    context={'runtime_prefix':str(a.ros_prefix),'runtime_lock':str(ROOT/'runtime-inputs/ros-recorder/pixi.lock'),
        'overlays':[],'domain':85,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':str(ROOT),'context_generation':11,'run':None}
    save('unrelated-context-selection.json',context)
    observer=Client('unrelated-context',[str(a.binary),'ros-context',str(a.output/'unrelated-context-selection.json'),str(a.output/'unrelated-context')])
    sample_before=observer.call('sample',{'topic':'/unrelated/data','type':'std_msgs/msg/String'})
    save('unrelated-sample-before.json',sample_before)
    native=a.native
    if a.case in ('rejection','transport_timeout'):
        endpoint='/rosm_test/reject' if a.case=='rejection' else '/rosm_test/unavailable'
        native=a.output/'native-wrapper.py'
        native.write_text('#!'+str(a.harmonic_prefix/'bin/python3.12')+'\nimport os, sys\nos.execv('+repr(str(a.native))+', ['+repr(str(a.native))+', sys.argv[1], "/world/rosm_control/control", '+repr(endpoint)+'])\n')
        native.chmod(0o700)
    # The lab program is an ordinary external node since #189 (the configuration has no program; #192 starts one from Packages).
    program=spawn_peer('lab-program',[str(a.ros_prefix/'bin/python'),'-I','-B',str(ROOT/'scripts/reset/program.py')],native_env(84))
    runtime={'runtime_prefix':str(a.ros_prefix),'runtime_lock':str(ROOT/'runtime-inputs/ros-recorder/pixi.lock'),
        'overlays':[],'domain':84,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':str(ROOT),'context_generation':3,'run':None}
    save('runtime.json',runtime)
    # Simulation configuration v2 (#189): a relative world resolves against this file's folder.
    selection={'version':2,'world':str(ROOT/'workers/reset/world.sdf'),'harmonic_prefix':str(a.harmonic_prefix),
        'scope_topics':['/reset_probe/command','/clock'],'record_topics':['/reset_probe/data','/reset_probe/command']}
    if a.case=='empty': selection['record_topics']=['/intentionally_absent']
    if a.case == 'custom_world':
        world=a.output/'custom-world.sdf'
        text=(ROOT/'workers/reset/world.sdf').read_text().replace('rosm_control','independent_workshop').replace('reset_body','custom_crate').replace('0 0 2 0 0 0','1 2 4 0 0 0.4')
        world.write_text(text)
        selection['world']=world.name
        selection['world_name']='independent_workshop'
    save('reset-proof.json',selection)
    run=Client('driver',[str(a.binary),'reset-run',str(a.output/'reset-proof.json'),str(a.output/'runtime.json'),str(native),str(a.output/'run')],owner=a.case=='owner_kill')
    if a.case=='rejection':
        spec=json.loads((a.output/'run/harmonic.launch.json').read_text())
        fault=spawn_peer('fault-peer',[str(a.native.parent/'harmonic-fault-peer')],spec['environment'])
        wait(lambda:(a.output/'fault-peer.stdout').read_text().strip()=='READY')
    # Open leaves the world paused with nothing started (#193); start begins the recording and resumes.
    opened=run.call('observe');save('opened.json',opened)
    assert opened['world']['state']=='paused' and opened['programs_stopped'] and opened['recorder_stopped'],opened
    run.call('start')
    # reset_at_start sends reset with no wait for the recorder (#301).
    if a.case not in ('empty','reset_at_start'): recording_ready(1)
    elif a.case=='empty': wait(lambda: 'native ROS user program ready' in (a.output/'lab-program.stdout').read_text() and 'Recording...' in (a.output/'run/recorder-g1/worker.stderr').read_text())
    before=run.call('observe');save('before.json',before)
    assert before['world']['simulation_ns']>0,before
    if a.case=='reset':
        # Stop owned run then Start program again, no reset between (spec #181 story 21):
        # the notice marks programs stopped, the second start keeps the generation's recorder.
        run.send({'type':'program_stopped'})
        assert run.call('observe')['programs_stopped']
        again=run.call('start');save('start-again.json',again)
        assert again['bag']==before['bag'] and again['recording']['active'] and not again['programs_stopped'],again
    assert before['scope']['publishers'],before
    if a.case == 'custom_world':
        connection=before['scene_connection']
        assert connection['world']=='independent_workshop' and connection['identity']==before['identity'],connection
        assert connection['partition'] and connection['world_path']==str(world)
        paused=run.call('pause'); save('pause.json',paused)
        assert paused['world']['state']=='paused' and not paused['recorder_stopped'],paused
        stable=run.call('observe')
        assert stable['world']['simulation_ns']==paused['world']['simulation_ns'],stable
        bad=run.request('pause',{'unexpected':True})
        assert run.event('rejected')['event']['request_id']==bad
        resumed=run.call('resume');save('resume.json',resumed)
        assert resumed['world']['state']=='running' and resumed['world']['simulation_ns']>paused['world']['simulation_ns'],resumed
    # With shared command traffic, explicit confirmation is required before mutation.
    denied=run.completed(run.request('reset'))
    assert denied['outcome']=='failure' and denied['detail']['confirmation_required'],denied
    assert run.call('observe')['identity']['run']['generation']==1
    save('inventory-before.json',{'observed_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC),'processes':inventory()})
    external_identities=[identify(child.pid) for child in [peer,unrelated,independent_recorder,program]]
    assert all(external_identities)
    owned_before=[]
    for path in (a.output/'run').rglob('ownership.json'):
        owned_before += list(json.loads(path.read_text())['known'].values())
    save('stable-identities-before.json',{'owned':owned_before,'external':external_identities,
        'host_boot_session':subprocess.check_output(['/usr/sbin/sysctl','-n','kern.bootsessionuuid'],text=True).strip()})
    if a.case in ('owner_kill','supervisor_kill','recorder_stop'):
        stopped=native_child('recorder-g1')
        os.kill(stopped,signal.SIGSTOP)
        save('injection.json',{'pid':stopped,'signal':'SIGSTOP','observed_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC)})
    reset_id=run.request('reset',{'confirm_external':True},timeout=150 if a.case=='deadline' else 25000)
    if a.case in ('reset','empty','custom_world','reset_at_start'):
        # A request accepted by the owner while reset is in progress becomes historical.
        deferred=run.request('observe')
    if a.case in ('owner_kill','supervisor_kill','world_failure'):
        stage='resetting_world' if a.case=='world_failure' else 'stopping_programs'
        run.event('diagnostic',predicate=lambda e:e['reason']==stage)
        target=run.process.pid if a.case=='owner_kill' else run.coordinator
        if a.case=='world_failure':
            records=[]
            for line in (a.output/'run/harmonic/worker.stderr').read_text().splitlines():
                try: records.append(json.loads(line))
                except ValueError: pass
            target=next(r['processes']['server'] for r in records if 'processes' in r)
        os.kill(target,signal.SIGKILL)
        save('kill.json',{'pid':target,'signal':'SIGKILL','stage':stage,'observed_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC)})
    if a.case in ('owner_kill','supervisor_kill'):
        run.process.wait(timeout=18)
        assert run.process.returncode!=0
    else:
        done=run.completed(reset_id);save('reset-completed.json',done)
        if a.case in ('reset','empty','custom_world','reset_at_start'):
            assert done['outcome']=='success',done
            after=done['detail'];old=run.identity
            assert after['identity']['context_id']==old['context_id']
            assert after['identity']['context_generation']==old['context_generation']==3
            assert after['identity']['run']['generation']==old['run']['generation']+1
            assert after['world']['state']=='paused' and after['world']['simulation_ns']==0,after
            # A reset before the first stored record finalizes a valid empty bag (reset.md).
            expected={'empty':lambda n:n==0,'reset_at_start':lambda n:n>=0}.get(a.case,lambda n:n>0)
            assert after['programs_stopped'] and expected(after['recorder']['messages']),after
            assert after['scope']['publishers'] and after['external_confirmation'],after
            if a.case == 'custom_world':
                checks=after['world']['initial_state_checks']
                assert len(checks)==1 and checks[0]['name']=='custom_crate' and checks[0]['confirmed'],checks
                assert checks[0]['expected']['position']==[1,2,4],checks
                assert after['scene_connection']['identity']==after['identity']
                assert after['scene_connection']['partition']==before['scene_connection']['partition']
                assert after['history'][0]['identity']==old and after['history'][0]['historical']
                assert not after['recording']['active'] and after['recording']['generation']==2
            assert any(e.get('event',{}).get('request_id')==deferred and e['event'].get('outcome')=='cancelled' for e in run.events)
            run.identity=after['identity']
            stale=run.request('observe',identity=old)
            assert run.event('rejected')['event']['request_id']==stale
            paused=run.call('observe')
            assert paused['programs_stopped'] and paused['world']['simulation_ns']==0
            if a.case in ('empty','reset_at_start'):
                run.stop()
            else:
                started=run.call('start')
                assert started['bag']!=after['recorder']['path'],started
                recording_ready(2)
                run.stop()
                second=json.loads((a.output/'run/history-g2.json').read_text())['recording']
                assert second['inspection_exit_code']==0 and second['bag']['messages']>0,second
                # A live external command is received by the new native program after reset.
                payload=json.loads(second['bag']['last']['/reset_probe/data']['data'])
                assert json.loads(payload['command'])['pid']==peer.pid,payload
                save('continuing-external-influence.json',payload)
        else:
            assert done['outcome'] in ('failure','timed_out'),done
            run.process.wait(timeout=18)
            assert run.process.returncode!=0
            if a.case in ('deadline','recorder_stop'):
                assert not any(e['event']['type']=='diagnostic' and e['event']['reason']=='resetting_world' for e in run.events if 'event' in e)
                assert all(e['stamp']['identity']['run']['generation']==1 for e in run.events if 'stamp' in e)
    cleanup_proof()
    # Neither reset nor any failure claims ownership through ROS discovery.
    survived_at=time.time_ns()
    assert peer.poll() is None and unrelated.poll() is None and independent_recorder.poll() is None and program.poll() is None
    sample_after=observer.call('sample',{'topic':'/unrelated/data','type':'std_msgs/msg/String'})
    save('unrelated-sample-after.json',sample_after)
    assert observer.identity['context_generation']==11 and observer.identity['run'] is None
    time.sleep(.2)
    independent_recorder.send_signal(signal.SIGINT);independent_recorder.wait(timeout=8)
    assert independent_recorder.returncode==0
    inspection=subprocess.run([str(a.ros_prefix/'bin/python'),'-I','-B',str(ROOT/'workers/reset/inspect_bag.py'),str(bag)],env=native_env(85),capture_output=True,text=True)
    (a.output/'unrelated-bag-inspection.stderr').write_text(inspection.stderr)
    assert inspection.returncode==0,inspection.stderr
    unrelated_bag=json.loads(inspection.stdout);save('unrelated-bag-inspection.json',unrelated_bag)
    assert json.loads(unrelated_bag['last']['/unrelated/data']['data'])['wall_ns']>survived_at
    save('external-survival.json',{'external_publisher_pid':peer.pid,'unrelated_publisher_pid':unrelated.pid,
        'unrelated_recorder_pid':independent_recorder.pid,'observed_wall_ns':survived_at,'all_alive_after_owned_cleanup':True})
    observer.stop()
    result['result']='pass'
except Exception as error:
    result['reason']=repr(error)
finally:
    for client in reversed(clients):
        if client.process.poll() is None:
            client.process.stdin.close()
            try: client.process.wait(timeout=18)
            except subprocess.TimeoutExpired: client.process.kill();client.process.wait()
    for peer in reversed(peers):
        if peer.poll() is None:
            peer.send_signal(signal.SIGINT)
            try: peer.wait(timeout=8)
            except subprocess.TimeoutExpired: peer.kill();peer.wait()
    save('result.json',result)
    for log in logs: log.close()
    print(json.dumps(result),flush=True)
sys.exit(result['result']!='pass')
