#!/usr/bin/env python3
"""Native protocol seam: prove leased bytes cannot be reused under slow consumption."""
import ctypes
import hashlib
import json
import mmap
import os
from pathlib import Path
import subprocess
import sys
import time

config = json.loads(Path(sys.argv[1]).read_text())
output = Path(config['evidence']);output.mkdir()
root = Path(config['repository']);prefix = Path(config['harmonic_prefix'])
libc = ctypes.CDLL(None, use_errno=True)
libc.shm_open.argtypes = [ctypes.c_char_p, ctypes.c_int]  # Darwin ARM64 variadic mode argument
libc.shm_unlink.argtypes = [ctypes.c_char_p]
name = f'/rst{os.getpid():x}{time.time_ns() & 0xffffff:x}'.encode()
fd = libc.shm_open(name, os.O_CREAT | os.O_EXCL | os.O_RDWR, ctypes.c_uint(0o600))
if fd < 0:
    raise OSError(ctypes.get_errno(), 'shm_open')
slot_bytes = 1920*1080*4
os.ftruncate(fd, 3*slot_bytes)
ring = mmap.mmap(fd, 3*slot_bytes, access=mmap.ACCESS_READ)
os.close(fd)
process = None
try:
    lock = hashlib.sha256((root/'runtime-inputs/harmonic/pixi.lock').read_bytes()).hexdigest()
    spec = {'identity':config['identity'], 'role':'scene', 'required_operations':['frame','release','camera','scene'],
            'executable':str(prefix/'bin/python3.12'),
            'args':[str(root/'workers/scene/worker.py'),str(output/'launch.json'),config['native'],name.decode(),config['world'],'320','200'],
            'cwd':str(root),'runtime_lock_sha256':lock,'closure':'harmonic',
            'environment':{'PATH':str(prefix/'bin')+':/usr/bin:/bin','CONDA_PREFIX':str(prefix),
                           'GZ_PARTITION':config['partition'],'GZ_IP':'127.0.0.1','HOME':os.environ['HOME'],
                           'OGRE2_RESOURCE_PATH':str(prefix/'lib/OGRE-Next'),
                           'GZ_RENDERING_RESOURCE_PATH':str(prefix/'share/gz/gz-rendering8'),
                           'PYTHONUNBUFFERED':'1','PYTHONDONTWRITEBYTECODE':'1'}}
    (output/'launch.json').write_text(json.dumps(spec, indent=2))
    stderr = (output/'supervisor.stderr').open('w')
    events = (output/'events.jsonl').open('w')
    process = subprocess.Popen([config['supervisor'],'run',str(output/'launch.json'),str(output/'supervision')],
                               stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=stderr,text=True)
    def event():
        line = process.stdout.readline()
        if not line:
            raise RuntimeError('supervisor disconnected')
        events.write(line);events.flush()
        return json.loads(line)['event']
    while event()['type'] != 'ready':
        pass
    rid = 0
    def request(operation, arguments, timeout=2000):
        global rid
        rid += 1
        process.stdin.write(json.dumps({'type':'request','identity':config['identity'],'request_id':str(rid),
                                       'operation':operation,'arguments':arguments,'timeout_ms':timeout})+'\n')
        process.stdin.flush()
        while True:
            e = event()
            if e['type'] in ('invalidated','stopped'):
                raise RuntimeError(e)
            if e['type']=='completed' and e['request_id']==str(rid):
                return e
    assert request('scene',{},10000)['outcome']=='success'
    libc.shm_unlink(name)
    leases=[]
    for _ in range(3):
        deadline=time.monotonic()+3
        while True:
            response=request('frame',{})
            assert response['outcome']=='success',response
            frame=response['detail']['frame']
            if frame:
                start=frame['slot']*slot_bytes
                leases.append((frame,hashlib.sha256(ring[start:start+frame['length']]).hexdigest()))
                break
            assert time.monotonic()<deadline,'no free slot frame'
            time.sleep(.05)
    assert len({frame['slot'] for frame,_ in leases})==3
    time.sleep(.3)
    saturated=request('frame',{})
    assert saturated['detail']['frame'] is None,saturated
    assert request('camera',{'command':'resize','width':400,'height':300})['outcome']=='failure'
    for frame,digest in leases:
        start=frame['slot']*slot_bytes
        assert hashlib.sha256(ring[start:start+frame['length']]).hexdigest()==digest,'producer overwrote a leased frame'
        assert request('release',{'slot':frame['slot'],'lease':frame['lease']})['outcome']=='success'
    assert request('release',{'slot':leases[0][0]['slot'],'lease':leases[0][0]['lease']})['outcome']=='failure'
    resized=request('camera',{'command':'resize','width':400,'height':300})
    assert resized['outcome']=='success' and resized['detail']['size_generation']==2,resized
    result={'schema':1,'status':'passed','leases':[f for f,_ in leases],
            'saturated':saturated['detail'],'resized':resized['detail'],
            'checks':['three distinct leases','leased bytes unchanged','fourth acquire empty','resize waits for drain','duplicate release rejected']}
    (output/'result.json').write_text(json.dumps(result,indent=2));print(json.dumps(result))
finally:
    if process:
        try:
            process.stdin.write('{"type":"stop"}\n');process.stdin.flush();process.stdin.close()
            for line in process.stdout:
                events.write(line)
            code=process.wait(timeout=12)
            if code:
                raise RuntimeError(f'supervisor exited {code}')
        finally:
            stderr.close();events.close()
    ring.close();libc.shm_unlink(name)
