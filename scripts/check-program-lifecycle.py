#!/usr/bin/env python3
"""Real coordinator/guardian/native world checks for ordinary program outcomes."""
import argparse
import hashlib
import json
from pathlib import Path
import queue
import signal
import platform
import subprocess
import threading
import time

p=argparse.ArgumentParser()
for name in ['binary','ros-prefix','harmonic-prefix','native','output']:p.add_argument('--'+name,type=Path,required=True)
p.add_argument('--case',choices=['complete','failed','interrupt','interrupt130','rclpy_interrupt','adapter_kill','completion_stop'],required=True)
a=p.parse_args()
for name in ['binary','ros_prefix','harmonic_prefix','native','output']:setattr(a,name,getattr(a,name).resolve())
root=Path(__file__).resolve().parents[1]
a.output.mkdir(parents=True,exist_ok=False)
gate=a.output/'finish-program'
source='import pathlib,time; print("program ready",flush=True)\n'
if a.case in ['complete','failed','completion_stop']:
    source+='while not pathlib.Path('+repr(str(gate))+').exists(): time.sleep(.02)\nraise SystemExit('+('7' if a.case=='failed' else '0')+')\n'
elif a.case=='interrupt130':source+='import signal; signal.signal(signal.SIGINT,lambda *_:exit(130))\ntime.sleep(300)\n'
elif a.case=='rclpy_interrupt':source+='import rclpy\nrclpy.init()\nnode=rclpy.create_node("ordinary_spin")\nprint("native rclpy ready",flush=True)\nrclpy.spin(node)\n'
else:source+='time.sleep(300)\n'
program=a.output/'program.py';program.write_text(source)
selection={'ros_prefix':str(a.ros_prefix),'harmonic_prefix':str(a.harmonic_prefix),'harmonic_native':str(a.native),
           'domain':89,'context_generation':1,'run_id':'program-outcome-'+a.case,
           'program':[str(a.ros_prefix/'bin/python'),'-I','-B',str(program)],
           'scope_topics':['/clock'],'record_topics':['/intentionally_absent']}
(a.output/'selection.json').write_text(json.dumps(selection,indent=2))
command=[str(a.binary),'reset-run',str(a.output/'selection.json'),str(a.output/'run')]
result={'result':'fail','case':a.case,'command':command,
        'revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip(),
        'working_tree':subprocess.check_output(['git','status','--short'],cwd=root,text=True),
        'host':platform.platform(),
        'source_sha256':{name:hashlib.sha256((root/name).read_bytes()).hexdigest() for name in
                         ['crates/rosm-runtime/src/reset.rs','workers/reset/process.py','scripts/check-program-lifecycle.py']},
        'binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest(),
        'native_sha256':hashlib.sha256(a.native.read_bytes()).hexdigest()}
stderr=(a.output/'stderr').open('w')
child=subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=stderr,text=True)
events=[];messages=queue.Queue()
def consume():
    with (a.output/'events.jsonl').open('w') as log:
        for line in child.stdout:
            log.write(line);log.flush();value=json.loads(line);events.append(value);messages.put(value)
reader=threading.Thread(target=consume);reader.start()
def event(kind,timeout=50):
    deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        try:value=messages.get(timeout=.1)
        except queue.Empty:
            assert child.poll() is None,'coordinator exited: '+(a.output/'stderr').read_text()
            continue
        if value['event']['type']==kind:return value
    raise AssertionError('missing '+kind)
sequence=0
def call(operation,arguments=None,success=True):
    global sequence
    sequence+=1
    child.stdin.write(json.dumps({'type':'request','request_id':str(sequence),'identity':identity,
        'operation':operation,'arguments':arguments or {},'timeout_ms':30000})+'\n');child.stdin.flush()
    done=event('completed')['event'];assert done['request_id']==str(sequence),done
    assert (done['outcome']=='success') is success,done
    return done['detail']
def recording_ready(generation):
    path=a.output/'run'/('recorder-g'+str(generation))/'worker.stderr'
    deadline=time.monotonic()+20
    while 'Recording...' not in path.read_text():
        assert child.poll() is None,'coordinator exited before recorder readiness'
        assert time.monotonic()<deadline,'actual recorder not ready'
        time.sleep(.02)
def program_ready(generation):
    if a.case!='rclpy_interrupt':return
    deadline=time.monotonic()+10
    while 'native rclpy ready' not in (a.output/'run'/('program-g'+str(generation))/'worker.stderr').read_text():
        assert time.monotonic()<deadline,'rclpy spin not ready'
        time.sleep(.02)
try:
    identity=event('ready')['stamp']['identity']
    recording_ready(1)
    before=call('observe')
    assert not before['programs_stopped'] and before['recording']['active'],before
    if a.case=='adapter_kill':
        journal=a.output/'run/program-g1/supervisor.jsonl'
        records=[json.loads(line) for line in journal.read_text().splitlines()]
        worker=next(item['value']['event']['worker_pid'] for item in records if item.get('kind')=='event' and item['value']['event'].get('type')=='started')
        import os
        os.kill(worker,signal.SIGKILL)
        event('invalidated');child.wait(timeout=20)
        assert child.returncode!=0
    else:
        expected={'complete':0,'failed':7,'interrupt':-signal.SIGINT,'interrupt130':130,'rclpy_interrupt':-signal.SIGINT,'completion_stop':0}[a.case]
        program_ready(1)
        if a.case=='completion_stop':
            gate.touch()
            deadline=time.monotonic()+5
            while not (a.output/'run/program-g1.exit.json').exists():
                assert time.monotonic()<deadline
                time.sleep(.001)
            child.stdin.write('{"type":"stop"}\n');child.stdin.flush();child.wait(timeout=20)
            assert child.returncode==0,events[-5:]
            history=json.loads((a.output/'run/history-g1.json').read_text())
            assert history['program_exit']['exit_code']==0 and not history['program_exit']['graceful_requested'],history
        elif a.case in ['complete','failed']:
            gate.touch()
            deadline=time.monotonic()+5
            while True:
                after=call('observe')
                if after['programs_stopped']:break
                assert time.monotonic()<deadline,'completed program still active'
            assert after['program_exit']['exit_code']==expected,after
            assert after['program_exit']['graceful_requested'] is False,after
            assert after['recording']['active'] and after['world']['state']=='running',after
            assert after['world']['simulation_ns']>before['world']['simulation_ns'],after
            rejected=call('start',success=False)
            assert 'reset' in str(rejected),rejected
            assert child.poll() is None,'rejected start invalidated simulation'
            assert not any(item['event']['type']=='invalidated' for item in events),events
        if a.case!='completion_stop':
            reset=call('reset',{'confirm_external':True});identity=reset['identity']
        else:
            reset=None
        if reset is not None:
            assert identity['run']['generation']==2 and reset['world']['state']=='paused',reset
            assert reset['program_exit']['exit_code']==expected,reset
            assert reset['program_exit']['graceful_requested'] is (a.case not in ['complete','failed']),reset
            assert reset['recorder']['messages']==0 and not reset['recording']['active'],reset
            history=json.loads((a.output/'run/history-g1.json').read_text())
            assert history['program_exit']==reset['program_exit'],history
            started=call('start');assert not started['programs_stopped'],started
            recording_ready(2)
            program_ready(2)
            if a.case in ['complete','failed']:
                deadline=time.monotonic()+5
                while not call('observe')['programs_stopped']:
                    assert time.monotonic()<deadline
            child.stdin.write('{"type":"stop"}\n');child.stdin.flush();child.wait(timeout=20)
            assert child.returncode==0,events[-5:]
            second=json.loads((a.output/'run/history-g2.json').read_text())
            assert second['program_exit']['exit_code']==expected,second
            assert second['recording']['inspection_exit_code']==0,second
    cleanups=[json.loads(path.read_text()) for path in (a.output/'run').rglob('cleanup.json')]
    assert cleanups and all(value['complete'] for value in cleanups),cleanups
    result.update(result='pass',cleanup_count=len(cleanups))
except Exception as error:
    result['reason']=repr(error)
    raise
finally:
    if child.poll() is None:
        child.stdin.close()
        try:child.wait(timeout=20)
        except subprocess.TimeoutExpired:child.kill();child.wait()
    reader.join(timeout=2);stderr.close()
    result['cleanups']={str(path.relative_to(a.output)):json.loads(path.read_text()) for path in (a.output/'run').rglob('cleanup.json')}
    (a.output/'result.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({key:value for key,value in result.items() if key!='cleanups'},indent=2))
