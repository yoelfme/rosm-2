"""Bounded integrated native camera/GPUI/server run with owned-process cleanup."""
from pathlib import Path
import argparse
import datetime
import hashlib
import json
import os
import shutil
import signal
import subprocess
import time

ROOT=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser()
p.add_argument('label'); p.add_argument('--fixture',default='simulation/fixtures/near-red.sdf')
a=p.parse_args()
output=ROOT/'.local'/a.label; output.mkdir(parents=True,exist_ok=False)
evidence=ROOT/'evidence'/a.label; evidence.mkdir(parents=True,exist_ok=False)
env=dict(os.environ,GZ_PARTITION=f'rosm-owned-{os.getpid()}-{time.time_ns()}',GZ_IP='127.0.0.1',
         ROSM_VIEWPORT_HELPER=str(ROOT/'.local/viewport-build/owned-camera'),ROSM_VIEWPORT_OUTPUT=str(output))
app=ROOT/'.local/ROSM Owned 3D Probe.app/Contents/MacOS/viewport'
fixture=ROOT/a.fixture
record={'started_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'partition':env['GZ_PARTITION'],
        'fixture':a.fixture,'fixture_sha256':hashlib.sha256(fixture.read_bytes()).hexdigest(),
        'ui_command':[str(app)],'server_command':['gz','sim','-s','-r','-v','4',str(fixture)]}
ui=server=None; started=time.monotonic(); samples=[]
def stop(proc):
    if proc is not None and proc.poll() is None:
        proc.send_signal(signal.SIGINT)
        try: proc.wait(timeout=7)
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid,signal.SIGKILL); proc.wait(timeout=5)
try:
    with (evidence/'ui.log').open('w') as uilog, (evidence/'server.log').open('w') as serverlog:
        ui=subprocess.Popen(record['ui_command'],env=env,stdout=uilog,stderr=subprocess.STDOUT,start_new_session=True)
        record['ui_pid']=ui.pid
        until=time.monotonic()+25
        while not (output/'latest.frame').exists():
            if ui.poll() is not None or time.monotonic()>until: raise RuntimeError('No native visualization frame within 25 seconds')
            time.sleep(.1)
        server=subprocess.Popen(record['server_command'],env=env,stdout=serverlog,stderr=subprocess.STDOUT,start_new_session=True)
        record['server_pid']=server.pid
        print(json.dumps({'ready':True,'output':str(output),'ui_pid':ui.pid,'server_pid':server.pid}),flush=True)
        until=time.monotonic()+280
        while ui.poll() is None:
            if time.monotonic()>until: record['timed_out']=True; raise RuntimeError('UI watchdog')
            if shutil.disk_usage(ROOT).free<4*1024**3: raise RuntimeError('Disk reserve reached')
            listing=subprocess.run(['ps','-axo','pid=,ppid=,rss=,pcpu=,comm='],capture_output=True,text=True,check=True).stdout.splitlines()
            for line in listing:
                fields=line.strip().split(None,4)
                if len(fields)==5 and (int(fields[0]) in (ui.pid,server.pid) or int(fields[1])==ui.pid):
                    samples.append({'elapsed_s':round(time.monotonic()-started,3),'pid':int(fields[0]),'ppid':int(fields[1]),'rss_kib':int(fields[2]),'cpu_pct':float(fields[3]),'command':fields[4]})
            time.sleep(1)
        record['ui_exit']=ui.returncode
finally:
    stop(ui); stop(server)
    record['ui_exit']=ui.returncode if ui else None
    record['server_exit']=server.returncode if server else None
    record['elapsed_s']=round(time.monotonic()-started,3)
    for f in ('helper-events.log','helper-stderr.log','latest.frame.timings.csv'):
        if (output/f).exists(): shutil.copyfile(output/f,evidence/f)
    record['owned_pids']=sorted({x['pid'] for x in samples}|{x.pid for x in (ui,server) if x})
    living={int(line) for line in subprocess.run(['ps','-axo','pid='],capture_output=True,text=True,check=True).stdout.split()}
    record['owned_pids_still_present']=[pid for pid in record['owned_pids'] if pid in living]
    (evidence/'run.json').write_text(json.dumps(record,indent=2)+'\n')
    (evidence/'process-samples.json').write_text(json.dumps(samples,indent=2)+'\n')
    print(json.dumps(record,indent=2),flush=True)
raise SystemExit(0 if record['ui_exit']==0 and record['server_exit']==0 and not record['owned_pids_still_present'] else 1)
