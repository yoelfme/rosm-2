#!/usr/bin/env python3
"""Native Harmonic generation handoff, invalid transitions and delayed wire frames."""
import argparse
import copy
import json
from pathlib import Path
import queue
import os
import signal
import subprocess
import sys
import threading
import time

ROOT=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser()
p.add_argument('--prefix',type=Path,required=True)
p.add_argument('--native',type=Path,required=True)
p.add_argument('--binary',type=Path,default=ROOT/'target/debug/rosm-supervisor')
p.add_argument('--output',type=Path,required=True)
p.add_argument('--kill-guardian',action='store_true')
a=p.parse_args();a.output=a.output.resolve();a.output.mkdir(parents=True,exist_ok=False)
result={'result':'fail','command':sys.argv};child=None;events=[];messages=queue.Queue()
def send(frame): child.stdin.write(json.dumps(frame)+'\n');child.stdin.flush()
def event(kind,request_id=None):
    end=time.monotonic()+35
    while time.monotonic()<end:
        try: value=messages.get(timeout=.1)
        except queue.Empty:
            if child.poll() is not None: break
            continue
        body=value['event']
        if body['type']==kind and (request_id is None or body.get('request_id')==request_id): return body
    raise AssertionError('missing '+kind+': '+repr(events[-5:]))
try:
    subprocess.run([sys.executable,str(ROOT/'scripts/harmonic-launch.py'),'--prefix',str(a.prefix.resolve()),'--native',str(a.native.resolve()),'--output',str(a.output/'launch.json'),'--run-id','stale-reset'],check=True)
    spec=json.loads((a.output/'launch.json').read_text());spec['required_operations'].append('reset_world')
    spec['args'][-1]=str(ROOT/'workers/reset/world.sdf')
    spec['args']=[str(ROOT/'scripts/reset/stale-worker.py'),str(a.output/'original-worker.jsonl'),spec['executable']]+spec['args']
    (a.output/'launch.json').write_text(json.dumps(spec,indent=2)+'\n')
    command=[str(a.binary.resolve()),'run',str(a.output/'launch.json'),str(a.output/'run')]
    (a.output/'command.json').write_text(json.dumps(command))
    stderr=(a.output/'driver.stderr').open('w')
    child=subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=stderr,text=True)
    def consume():
        with (a.output/'events.jsonl').open('w') as log:
            for line in child.stdout:
                log.write(line);log.flush();value=json.loads(line);events.append(value);messages.put(value)
    threading.Thread(target=consume,daemon=True).start()
    event('ready')
    def request(id,identity,operation,kind='request'):
        send({'type':kind,'request_id':str(id),'identity':identity,'operation':operation,'arguments':{},'timeout_ms':30000})
    old=spec['identity']
    request(1,old,'observe')
    assert event('completed','1')['outcome']=='success'
    wrong=copy.deepcopy(old);wrong['run']['generation']+=2
    request(2,wrong,'reset_world','reset_generation');event('rejected','2')
    wrong=copy.deepcopy(old);wrong['context_generation']+=1;wrong['run']['generation']+=1
    request(3,wrong,'reset_world','reset_generation');event('rejected','3')
    next_identity=copy.deepcopy(old);next_identity['run']['generation']+=1
    request(4,next_identity,'reset_world','reset_generation')
    if a.kill_guardian:
        event('acknowledged','4')
        guardian=next(e['event']['guardian_pid'] for e in events if e['event']['type']=='started')
        os.kill(guardian,signal.SIGKILL)
        (a.output/'injection.json').write_text(json.dumps({'pid':guardian,'signal':'SIGKILL','observed_ns':time.clock_gettime_ns(time.CLOCK_MONOTONIC)}))
        failed=event('completed','4')
        assert failed['outcome']=='failure',failed
        child.wait(timeout=12)
        assert child.returncode!=0
        invalidated=[e['event']['identity'] for e in events if e['event']['type']=='invalidated' and 'guardian' in e['event']['reason']]
        assert invalidated and all(identity==next_identity for identity in invalidated),invalidated
        deadline=time.monotonic()+3
        recovered=[]
        while time.monotonic()<deadline:
            recovered=[json.loads(line) for line in (a.output/'run/reaper.jsonl').read_text().splitlines()]
            failures=[row for row in recovered if row['kind']=='event' and row['value']['event']['type']=='completed' and row['value']['event'].get('request_id')=='4']
            if failures: break
            time.sleep(.02)
        assert failures and failures[-1]['value']['stamp']['identity']==next_identity, recovered[-5:]
        assert failures[-1]['value']['event']['outcome']=='failure'
        result['result']='pass'
        raise SystemExit(0)
    done=event('completed','4')
    assert done['outcome']=='success' and done['detail']['simulation_ns']==0 and done['detail']['state']=='paused',done
    original=[json.loads(line) for line in (a.output/'original-worker.jsonl').read_text().splitlines()]
    assert any(m['type']=='heartbeat' and m['stamp']['identity']==old and (m['stamp']['simulation_ns'] or 0)>0 for m in original), 'missing original positive old-world clock sample'
    stale=[e for e in events if e['event']['type']=='stale']
    assert any(e['event']['request_id'] is None for e in stale),stale
    assert any(e['event']['request_id']=='1' for e in stale),stale
    assert all(e['stamp']['identity']==next_identity for e in stale)
    request(5,next_identity,'observe')
    assert event('completed','5')['detail']['simulation_ns']==0
    send({'type':'stop'});child.wait(timeout=12);assert child.returncode==0
    result['result']='pass'
except Exception as error: result['reason']=repr(error)
finally:
    if child and child.poll() is None:
        child.stdin.close()
        try: child.wait(timeout=12)
        except subprocess.TimeoutExpired: child.kill();child.wait()
    (a.output/'result.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result))
sys.exit(result['result']!='pass')
