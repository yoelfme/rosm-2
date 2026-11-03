#!/usr/bin/env python3
"""Harmonic worker stall rule (#278), against a fake native adapter and a fake gz server."""
import json
import os
import runpy
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
WORKER=ROOT/'workers/harmonic/worker.py'
describe=runpy.run_path(str(ROOT/'workers/harmonic/payload.py'))['describe']
LOCKED={'libgz-sim8':'8.10.0','libgz-transport13':'13.5.0','libgz-msgs10':'10.3.2',
        'libgz-sensors8':'8.2.2','libgz-rendering8':'8.2.2','libgz-physics7':'7.5.0','libgz-common5':'5.7.1'}
IDENTITY={'context_id':'harmonic','context_generation':1,'run':{'id':'case','generation':1}}
# Clock, stats and pose every 20 ms. FAKE_PLAN selects a silence: 'stall' stops
# all samples after 1.5 s; 'slow' stops them for 2 s after the spawn pose (the
# render engine start on montreal_line); 'hung' stops them after the spawn pose.
NATIVE='#!'+sys.executable+'''
import json,os,sys,threading,time
plan=os.environ['FAKE_PLAN'];lock=threading.Lock();spawned=[];quiet=[0.0]
def out(value):
    with lock:print(json.dumps(value),flush=True)
def commands():
    for line in sys.stdin:
        rid,mode,_,factory=line.split(' ',3);factory=json.loads(factory)
        out({'kind':'control','request_id':rid,'executed':True,'result':True,'data':True})
        spawned.append(factory)
out({'kind':'ready','transport':'fake','msgs':'fake'})
threading.Thread(target=commands,daemon=True).start()
began=time.monotonic();sim=0
while True:
    now=time.monotonic()
    if plan=='stall' and now-began>1.5 or now<quiet[0]:time.sleep(.02);continue
    stamp={'sec':sim//10**9,'nsec':sim%10**9}
    poses=[{'name':f['name'],'position':f['pose']['position'],'orientation':f['pose']['orientation']} for f in spawned]
    out({'kind':'clock','message':{'sim':stamp}})
    out({'kind':'stats','message':{'simTime':stamp}})
    out({'kind':'pose','message':{'header':{'stamp':stamp},'pose':poses}})
    if spawned and not quiet[0]:quiet[0]=now+(2 if plan=='slow' else 600)
    sim+=20_000_000;time.sleep(.02)
'''

class HarmonicWorkerStall(unittest.TestCase):
    def start(self,plan):
        self.directory=tempfile.TemporaryDirectory();root=Path(self.directory.name)
        (root/'conda-meta').mkdir();(root/'bin').mkdir()
        for name,version in LOCKED.items():
            (root/'conda-meta'/f'{name}-{version}-h0_0.json').write_text(json.dumps(
                {'name':name,'version':version,'build':'h0_0','sha256':'ab'*32,
                 'url':f'https://prefix.dev/conda-forge/osx-arm64/{name}-{version}-h0_0.conda'}))
        native=root/'native';native.write_text(NATIVE);native.chmod(0o700)
        gz=root/'bin/gz';gz.write_text('#!/bin/sh\nexec sleep 600\n');gz.chmod(0o700)
        world=root/'world.sdf';world.write_text('<sdf version="1.9"><world name="w"/></sdf>')
        spec=root/'launch.json';spec.write_text(json.dumps({'identity':IDENTITY,'runtime_lock_sha256':describe(root)['runtime_lock_sha256']}))
        env=dict(os.environ,CONDA_PREFIX=str(root),GZ_PARTITION='fixture',FAKE_PLAN=plan)
        # The worker writes one stderr line per sample: a pipe would fill and block it.
        self.stderr=(root/'worker.stderr').open('w+')
        self.worker=subprocess.Popen([sys.executable,str(WORKER),str(spec),str(native),str(world)],
                                     env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=self.stderr,text=True)
        self.assertEqual(json.loads(self.worker.stdout.readline())['type'],'hello')
    def tearDown(self):
        # End of input stops the worker, which then interrupts its children.
        self.worker.stdin.close();self.worker.wait(timeout=10);self.worker.stdout.close()
        self.stderr.close();self.directory.cleanup()
    def records(self):
        self.stderr.flush()
        return [json.loads(line) for line in Path(self.stderr.name).read_text().splitlines() if line.startswith('{')]
    def stall(self):
        return next((r for r in self.records() if r.get('error')=='world observations stalled; live data invalidated'),None)
    def spawn(self):
        self.worker.stdin.write(json.dumps({'type':'request','request_id':'1','identity':IDENTITY,'operation':'spawn','timeout_ms':5000,
            'arguments':{'name':'f1','sdf_filename':'f1.sdf','pose':{'position':[1.0,2.0,0.0],'orientation':[0.0,0.0,0.0,1.0]}}})+'\n')
        self.worker.stdin.flush()
        while True:
            value=json.loads(self.worker.stdout.readline())
            if value['type']=='complete':return value
    def test_a_slow_render_start_after_the_spawn_does_not_stop_the_world(self):
        self.start('slow')
        time.sleep(.5)
        self.assertEqual(self.spawn()['outcome'],'success')
        time.sleep(3.5)
        self.assertIsNone(self.worker.poll())
        self.assertIsNone(self.stall())
    def test_a_stall_in_steady_running_stops_the_world_in_about_one_second(self):
        self.start('stall')
        self.worker.wait(timeout=10)
        stall=self.stall();self.assertIsNotNone(stall)
        last=max(r['monotonic_ns'] for r in self.records() if r.get('native',{}).get('kind') in ('clock','stats','pose'))
        self.assertLess(stall['monotonic_ns']-last,1_500_000_000)
    def test_a_stall_after_the_spawn_still_stops_the_world_after_the_window(self):
        self.start('hung')
        time.sleep(.5)
        self.assertEqual(self.spawn()['outcome'],'success')
        self.worker.wait(timeout=10)
        self.assertIsNotNone(self.stall())

if __name__=='__main__':unittest.main()
