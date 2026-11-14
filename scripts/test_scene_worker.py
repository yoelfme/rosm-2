#!/usr/bin/env python3
"""Scene worker check (audit 18): hello, one forwarded request, a refused request and stop, against a fake native adapter."""
import json
import os
import runpy
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
WORKER=ROOT/'workers/scene/worker.py'
describe=runpy.run_path(str(ROOT/'workers/harmonic/payload.py'))['describe']
LOCKED={'libgz-sim8':'8.10.0','libgz-transport13':'13.5.0','libgz-msgs10':'10.3.2',
        'libgz-sensors8':'8.2.2','libgz-rendering8':'8.2.2','libgz-physics7':'7.5.0','libgz-common5':'5.7.1'}
IDENTITY={'context_id':'scene','context_generation':1,'run':{'id':'case','generation':1}}
NATIVE='#!'+sys.executable+'''
import sys,json
print(json.dumps({'kind':'ready'}),flush=True)
for line in sys.stdin:
    print(json.dumps({'echo':json.loads(line)}),flush=True)
'''

class SceneWorkerCheck(unittest.TestCase):
    def setUp(self):
        self.directory=tempfile.TemporaryDirectory();root=Path(self.directory.name)
        (root/'conda-meta').mkdir()
        for name,version in LOCKED.items():
            (root/'conda-meta'/f'{name}-{version}-h0_0.json').write_text(json.dumps(
                {'name':name,'version':version,'build':'h0_0','sha256':'ab'*32,
                 'url':f'https://prefix.dev/conda-forge/osx-arm64/{name}-{version}-h0_0.conda'}))
        native=root/'native';native.write_text(NATIVE);native.chmod(0o700)
        spec=root/'launch.json';spec.write_text(json.dumps({'identity':IDENTITY,'runtime_lock_sha256':describe(root)['runtime_lock_sha256']}))
        env=dict(os.environ,CONDA_PREFIX=str(root),GZ_PARTITION='fixture')
        self.worker=subprocess.Popen([sys.executable,str(WORKER),str(spec),str(native),'/ring','world','320','200'],
                                     env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        self.hello=json.loads(self.worker.stdout.readline())
    def tearDown(self):
        if self.worker.poll() is None:self.worker.kill();self.worker.wait()
        self.directory.cleanup()
    def send(self,value):
        self.worker.stdin.write(json.dumps(value)+'\n');self.worker.stdin.flush()
    def request(self,operation):
        return {'type':'request','request_id':'1','identity':IDENTITY,'operation':operation,'arguments':{'a':1},'timeout_ms':1000}
    def event(self,kind):
        while True:
            value=json.loads(self.worker.stdout.readline())
            if value['type']==kind:return value
    def test_a_request_is_acknowledged_forwarded_and_completed_then_stop_ends_the_worker(self):
        self.assertEqual((self.hello['type'],self.hello['role'],self.hello['operations']),('hello','scene',['frame','release','camera','scene','overlay']))
        self.send(self.request('scene'))
        self.assertEqual(self.event('ack')['request_id'],'1')
        complete=self.event('complete')
        self.assertEqual((complete['outcome'],complete['detail']),('success',{'echo':{'operation':'scene','arguments':{'a':1}}}))
        self.send({'type':'stop'})
        _,err=self.worker.communicate(timeout=5)
        self.assertEqual(self.worker.returncode,0)
        self.assertIn('native_exit',err)
    def test_an_unlisted_operation_is_refused(self):
        self.send(self.request('reset_world'))
        self.assertEqual(self.worker.wait(timeout=5),1)
        self.assertIn('unsupported scene request',self.worker.stderr.read())

if __name__=='__main__':unittest.main()
