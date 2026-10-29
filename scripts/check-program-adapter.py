#!/usr/bin/env python3
"""Ordinary child completion is data; the adapter remains the supervised worker."""
import argparse
import json
import os
from pathlib import Path
import queue
import signal
import subprocess
import sys
import threading
import time

root = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser()
p.add_argument('--output', type=Path, required=True)
a = p.parse_args()
a.output.mkdir(parents=True, exist_ok=False)
results = []
for name, source, expected, natural in [
    ('complete', 'raise SystemExit(0)', 0, True),
    ('failed', 'raise SystemExit(7)', 7, True),
    ('interrupt', 'import time; print("ready", flush=True); time.sleep(60)', -signal.SIGINT, False),
    ('interrupt130', 'import signal,time; signal.signal(signal.SIGINT,lambda *_:exit(130)); print("ready",flush=True); time.sleep(60)', 130, False),
]:
    directory = a.output / name
    directory.mkdir()
    record = directory / 'exit.json'
    config = {'identity': {'context_id':'adapter','context_generation':1,'run':{'id':name,'generation':1}},
              'role':'program','runtime_lock_sha256':'0'*64,'exit_record':str(record.resolve()),
              'command':[sys.executable,'-c',source]}
    messages = queue.Queue()
    with (directory / 'stderr').open('w') as stderr:
        child = subprocess.Popen([sys.executable,str(root/'workers/reset/process.py'),json.dumps(config)],
                                 stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=stderr,text=True)
        def consume():
            with (directory/'stdout').open('w') as log:
                for line in child.stdout:
                    log.write(line); log.flush(); messages.put(json.loads(line))
        reader = threading.Thread(target=consume)
        reader.start()
        try:
            assert messages.get(timeout=3)['type'] == 'hello'
            deadline = time.monotonic()+3
            if natural:
                while not record.exists() and time.monotonic()<deadline: time.sleep(.01)
                assert record.exists(), 'child completion not recorded'
                time.sleep(.1)  # Give the adapter's terminal branch time to run.
                assert child.poll() is None, 'ordinary child completion terminated the supervised adapter'
                request={'type':'request','request_id':'1','identity':config['identity'],'operation':'status','arguments':{},'timeout_ms':1000}
                child.stdin.write(json.dumps(request)+'\n');child.stdin.flush()
                while True:
                    status=messages.get(timeout=3)
                    if status['type']=='complete':break
                assert not status['detail']['running'] and status['detail']['exit']['exit_code']==expected,status
            else:
                while 'ready' not in (directory/'stderr').read_text() and time.monotonic()<deadline:time.sleep(.01)
                assert 'ready' in (directory/'stderr').read_text()
            # The guardian interrupts the adapter and its program alike (#129).
            child.send_signal(signal.SIGINT)
            if not natural:
                program = json.loads((directory/'stderr').read_text().splitlines()[0])['child_pid']
                os.kill(program, signal.SIGINT)
            child.wait(timeout=3)
            actual=json.loads(record.read_text())
            assert actual['exit_code']==expected,actual
            assert actual['graceful_requested'] is (not natural),actual
            assert child.returncode==0,'expected program outcome reported as adapter failure'
            results.append({'case':name,'result':'pass','exit':actual})
        except Exception as error:
            results.append({'case':name,'result':'fail','reason':repr(error)})
        finally:
            if child.poll() is None:child.kill();child.wait()
            reader.join(timeout=2)
            (a.output/'results.json').write_text(json.dumps(results,indent=2)+'\n')
print(json.dumps(results,indent=2))
raise SystemExit(any(item['result']!='pass' for item in results))
