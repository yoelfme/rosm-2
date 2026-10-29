"""Versioned scalar mappings only; bulk sensor payloads require a separate transport."""
from collections import deque
import json
import math
from pathlib import Path
import queue
import signal
import sys
import threading
import time

MAX_BATCH = 16

def vector(values,length,unit=False):
    if not isinstance(values,list) or len(values)!=length or any(type(v) not in (int,float) or not math.isfinite(v) for v in values):
        raise ValueError('malformed/nonfinite typed vector')
    if unit and abs(sum(x*x for x in values)-1)>1e-3:
        raise ValueError('invalid orientation quaternion')

class Protocol:
    """The worker side of the supervised line protocol: hello, heartbeats, the
    command reader and the request check every worker shares."""
    def __init__(self, config, role, dependencies, operations=('exchange',)):
        self.config = config
        self.identity = config['identity']
        self.role = role
        self.operations = list(operations)
        self.mappings = {m['id']: m for m in config['mappings']['mappings']} if 'mappings' in config else {}
        self.stopped = threading.Event()
        self.commands = queue.Queue(maxsize=64)
        self.write_lock = threading.Lock()
        self.started = time.monotonic_ns()
        self.received_sequence = {}
        self.received_stamp = {}
        self.emit({'type':'hello','major':1,'minor':0,'role':role,'identity':self.identity,
                   'operations':self.operations,'dependencies':dependencies})
        threading.Thread(target=self.read_commands,daemon=True).start()
        threading.Thread(target=self.health,daemon=True).start()
        for sig in (signal.SIGINT, signal.SIGTERM):
            signal.signal(sig,lambda *_:self.stopped.set())

    def emit(self, value):
        with self.write_lock:
            if 'stamp' in value:
                value['stamp'] = {'identity':self.identity,'origin':self.role,
                                  'observed_ns':time.monotonic_ns()-self.started,'simulation_ns':None}
            text = json.dumps(value,separators=(',',':'),allow_nan=False)
            if len(text.encode())+1>65536:
                raise ValueError('bridge metadata frame exceeds 64KiB')
            print(text,flush=True)

    def read_commands(self):
        try:
            while not self.stopped.is_set():
                line = sys.stdin.readline(65537)
                if not line:
                    break
                if len(line)>65536 or not line.endswith('\n'):
                    raise ValueError('oversized bridge control')
                value=json.loads(line)
                if value['type']=='stop':
                    break
                self.commands.put_nowait(value)
        except Exception as error:
            print(json.dumps({'control_error':repr(error)}),file=sys.stderr,flush=True)
        self.stopped.set()

    def health(self):
        while not self.stopped.wait(.1):
            self.emit({'type':'heartbeat','stamp':{}})

    def accept(self, request):
        if request.get('type')!='request' or request.get('identity')!=self.identity or request.get('operation') not in self.operations:
            raise ValueError(f'stale identity or unsupported {self.role} request')
        self.emit({'type':'ack','request_id':request['request_id'],'stamp':{}})
        return request['arguments']

    def exchange(self, request):
        args=self.accept(request)
        if set(args)!= {'version','packets'} or args['version']!=1 or not isinstance(args['packets'],list) or len(args['packets'])>MAX_BATCH:
            raise ValueError('unsupported version or oversized typed batch')
        return args['packets']

    def complete(self, request, detail):
        self.emit({'type':'complete','request_id':request['request_id'],'stamp':{},'outcome':'success','detail':detail})

    def packet(self, raw):
        return {'version':1,'identity':self.identity,'mapping':raw['mapping'],
                'sequence':raw['sequence'],'stamp_ns':raw['stamp_ns'],'data':raw['data']}

    def validate(self, packet, kinds):
        if set(packet)!= {'version','identity','mapping','sequence','stamp_ns','data'} or packet['version']!=1 or packet['identity']!=self.identity:
            raise ValueError('stale generation or unsupported typed packet')
        mapping=self.mappings.get(packet['mapping'])
        if not mapping or mapping['kind'] not in kinds:
            raise ValueError('unsupported mapping direction/schema')
        sequence=packet['sequence']
        if type(sequence) is not int or sequence<=self.received_sequence.get(mapping['id'],0):
            raise ValueError('replayed/out-of-order typed packet')
        stamp=packet['stamp_ns']
        if mapping['kind']=='twist':
            if stamp is not None:
                raise ValueError('unstamped Twist must not fabricate simulation time')
        elif type(stamp) is not int or stamp<self.received_stamp.get(mapping['id'],0) or stamp>(2**31-1)*1_000_000_000+999_999_999:
            raise ValueError('invalid/backwards simulation stamp without new generation')
        data=packet['data']
        expected={'clock':set(),'pose':{'position','orientation'},'imu':{'orientation','angular_velocity','linear_acceleration'},'twist':{'linear','angular'},'odometry':{'position','orientation','linear','angular'},'tf':{'transforms'},'joint_state':{'name','position','velocity'}}[mapping['kind']]
        if not isinstance(data,dict) or set(data)!=expected:
            raise ValueError('malformed typed message fields')
        if mapping['kind']=='tf':
            # One entry per Pose_V pose (#210): the frames are strings here, the ROS side refuses an empty one.
            entries=data['transforms']
            if not isinstance(entries,list) or not entries:
                raise ValueError('malformed typed message fields')
            for entry in entries:
                if not isinstance(entry,dict) or set(entry)!={'frame_id','child_frame_id','translation','rotation'} or any(type(entry[k]) is not str for k in ('frame_id','child_frame_id')):
                    raise ValueError('malformed typed message fields')
                vector(entry['translation'],3);vector(entry['rotation'],4,unit=True)
        elif mapping['kind']=='joint_state':
            # One entry per joint (#211): a non-empty name and finite position and velocity.
            if not data['name'] or any(not isinstance(v,list) or len(v)!=len(data['name']) for v in data.values()) or any(type(n) is not str or not n for n in data['name']) or any(type(v) not in (int,float) or not math.isfinite(v) for v in data['position']+data['velocity']):
                raise ValueError('malformed typed joint state')
        else:
            for key,values in data.items():
                vector(values,4 if key=='orientation' else 3,unit=key=='orientation')
        self.received_sequence[mapping['id']]=sequence
        if stamp is not None:
            self.received_stamp[mapping['id']]=stamp
        return mapping
