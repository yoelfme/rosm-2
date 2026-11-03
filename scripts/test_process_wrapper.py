#!/usr/bin/env python3
"""Program wrapper check (audit 4, 10): a closed input is not a hot loop, a stop line interrupts, a stale request is refused."""
import json
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

WRAPPER=Path(__file__).resolve().parents[1]/'workers/reset/process.py'
IDENTITY={'context_id':'wrapper','context_generation':1,'run':{'id':'case','generation':1}}

class WrapperCheck(unittest.TestCase):
    def setUp(self):
        self.directory=tempfile.TemporaryDirectory();self.record=Path(self.directory.name)/'exit.json'
    def tearDown(self):
        if self.child.poll() is None:self.child.kill();self.child.wait()
        self.directory.cleanup()
    def start(self,source,role='program',**extra):
        config={**extra,'identity':IDENTITY,'role':role,'runtime_lock_sha256':'0'*64,'exit_record':str(self.record),
                'command':[sys.executable,'-c',source]}
        self.child=subprocess.Popen([sys.executable,'-I',str(WRAPPER),json.dumps(config)],stdin=subprocess.PIPE,
                                    stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        self.assertEqual(json.loads(self.child.stdout.readline())['type'],'hello')
    def finish(self):
        out,err=self.child.communicate(timeout=5)
        return out.splitlines(),err,json.loads(self.record.read_text())
    def test_a_closed_input_sends_ordinary_heartbeats_until_the_program_exits(self):
        # The program ignores the interrupt and runs one more second: the old loop emitted thousands of heartbeats then.
        self.start('import signal,sys,time;signal.signal(signal.SIGINT,signal.SIG_IGN);print("armed",file=sys.stderr,flush=True);time.sleep(1)')
        while 'armed' not in self.child.stderr.readline():pass  # the program installed its handler
        self.child.stdin.close()
        lines,_,record=self.finish()
        self.assertEqual(self.child.returncode,0)
        self.assertLess(len(lines),40,'heartbeat per loop iteration after end of file')
        self.assertEqual((record['outcome'],record['graceful_requested']),('completed',True))
    def test_a_stop_line_interrupts_the_program_and_writes_its_record(self):
        self.start('import time;time.sleep(30)')
        self.child.stdin.write('{"type":"stop"}\n');self.child.stdin.close()
        _,_,record=self.finish()
        self.assertEqual(self.child.returncode,0)
        self.assertEqual((record['outcome'],record['exit_code']),('interrupted',-signal.SIGINT))
    def test_a_recorder_stop_writes_its_record_without_inspecting_the_bag(self):
        # The inspection outlasted the stop grace on a large bag; the coordinator runs it after the stop (#250).
        # The fake recorder closes its bag on the interrupt and exits zero.
        self.start('import signal,sys,time;signal.signal(signal.SIGINT,lambda *_:sys.exit(0));print("armed",file=sys.stderr,flush=True);time.sleep(30)',
                   role='recorder',bag=str(Path(self.directory.name)/'bag'))
        while 'armed' not in self.child.stderr.readline():pass
        self.child.stdin.write('{"type":"stop"}\n');self.child.stdin.close()
        _,_,record=self.finish()
        self.assertEqual((self.child.returncode,record['outcome']),(0,'completed'))
        self.assertNotIn('inspection_exit_code',record)
    def test_a_stale_identity_is_refused(self):
        # The program outlives the refused wrapper and holds its stderr for two seconds.
        self.start('import time;time.sleep(2)')
        stale=dict(IDENTITY,run={'id':'case','generation':0})
        self.child.stdin.write(json.dumps({'type':'request','request_id':'1','identity':stale,'operation':'status','arguments':{},'timeout_ms':1000})+'\n')
        self.child.stdin.flush()
        out,err=self.child.communicate(timeout=5)
        self.assertEqual(self.child.returncode,1)
        self.assertIn('stale identity or unsupported process request',err)
        self.assertNotIn('"complete"',out)

if __name__=='__main__':unittest.main()
