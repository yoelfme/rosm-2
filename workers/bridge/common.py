"""Versioned scalar mappings, and the descriptors of the bulk ring (#213)."""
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
MAX_LINE = 65536  # bytes per line of the exchange, both adapters and the native
BULK_SCALARS = ('angle_min','angle_max','angle_increment','time_increment','scan_time','range_min','range_max')
BULK_KINDS = ('laser_scan','image')
# The ROS image encodings the native writes for the gz pixel formats a camera emits (#214), with their bytes per pixel; the native refuses any other format by name.
IMAGE_ENCODINGS = {'mono8':1,'mono16':2,'rgb8':3,'bgr8':3,'32FC1':4,'bayer_rggb8':1,'bayer_bggr8':1,'bayer_gbrg8':1,'bayer_grbg8':1}

def descriptor(data, mapping, generation):
    """A bulk_sample descriptor against its mapping's ring: every disagreement is refused by the field's name."""
    expected = {'index','length','lease','kind','shape','encoding','stride','frame','generation',*(BULK_SCALARS if mapping['kind']=='laser_scan' else ())}
    if not isinstance(data,dict) or set(data)!=expected:
        raise ValueError('malformed bulk descriptor fields')
    bulk=mapping['bulk']
    if data['kind']!=mapping['kind']:
        raise ValueError('bulk descriptor kind differs from the mapping')
    if type(data['index']) is not int or not 0<=data['index']<bulk['buffers']:
        raise ValueError(f'bulk descriptor index outside the ring of {bulk["buffers"]} buffers')
    shape=data['shape']
    if not isinstance(shape,list) or len(shape)!=2 or any(type(n) is not int or n<1 for n in shape):
        raise ValueError('bulk descriptor shape is not two positive counts')
    if mapping['kind']=='image':
        # shape is [height, width], stride the row step in bytes, length height*stride.
        if data['encoding'] not in IMAGE_ENCODINGS:
            raise ValueError(f'unknown image encoding {data["encoding"]!r}')
        if type(data['stride']) is not int or data['stride']<shape[1]*IMAGE_ENCODINGS[data['encoding']]:
            raise ValueError('image descriptor stride is shorter than a row of its encoding')
        if type(data['length']) is not int or data['length']!=shape[0]*data['stride']:
            raise ValueError('image descriptor length disagrees with height and stride')
    else:
        if data['encoding']!='float32' or data['stride']!=4:
            raise ValueError('bulk descriptor encoding/stride is not float32 with stride 4')
        if shape[0] not in (1,2):
            raise ValueError('bulk descriptor shape is not [rows, count] with 1 or 2 rows')
        if type(data['length']) is not int or data['length']!=shape[0]*shape[1]*data['stride']:
            raise ValueError('bulk descriptor length disagrees with shape and stride')
    if data['length']>bulk['max_bytes']:
        raise ValueError('bulk descriptor length exceeds the mapping\'s max_bytes')
    # An earlier generation is a historical sample: it passes, and the ROS side discards it (#216).
    if type(data['generation']) is not int or data['generation']>generation:
        raise ValueError('bulk descriptor generation is newer than the run or malformed')
    if type(data['lease']) is not int or data['lease']<1 or type(data['frame']) is not str:
        raise ValueError('malformed bulk descriptor lease/frame')
    for key in BULK_SCALARS if mapping['kind']=='laser_scan' else ():
        if type(data[key]) not in (int,float) or not math.isfinite(data[key]):
            raise ValueError(f'nonfinite bulk descriptor {key}')

def historical(descriptor, generation):
    """A bulk descriptor from an earlier run generation (#216): it passes the exchange check and the ROS side discards it."""
    return isinstance(descriptor,dict) and type(descriptor.get('generation')) is int and descriptor['generation']<generation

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
            if len(text.encode())+1>MAX_LINE:
                raise ValueError('bridge metadata frame exceeds 64KiB')
            print(text,flush=True)

    def read_commands(self):
        try:
            while not self.stopped.is_set():
                line = sys.stdin.readline(MAX_LINE+1)
                if not line:
                    break
                if len(line)>MAX_LINE or not line.endswith('\n'):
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
        kind=mapping and mapping['kind']
        if kind in BULK_KINDS and 'bulk_release' in kinds:
            kind='bulk_release'  # the ROS side's release rides back on the same mapping
        if not mapping or kind not in kinds:
            raise ValueError('unsupported mapping direction/schema')
        sequence=packet['sequence']
        if type(sequence) is not int or sequence<=self.received_sequence.get(mapping['id'],0):
            raise ValueError('replayed/out-of-order typed packet')
        stamp=packet['stamp_ns'];data=packet['data'];earlier=False
        if kind in BULK_KINDS:
            # A bulk sample from an earlier generation (#216): its stamp is from that run and bounds nothing.
            generation=self.identity['run']['generation']
            earlier=historical(data,generation)
        if kind in ('twist','bulk_release'):
            if stamp is not None:
                raise ValueError('unstamped Twist must not fabricate simulation time')
        elif type(stamp) is not int or (not earlier and stamp<self.received_stamp.get(mapping['id'],0)) or stamp>(2**31-1)*1_000_000_000+999_999_999:
            raise ValueError('invalid/backwards simulation stamp without new generation')
        if kind in BULK_KINDS:
            descriptor(data,mapping,generation)
            self.received_sequence[mapping['id']]=sequence
            if not earlier:self.received_stamp[mapping['id']]=stamp
            return mapping
        expected={'clock':set(),'pose':{'position','orientation'},'imu':{'orientation','angular_velocity','linear_acceleration'},'twist':{'linear','angular'},'odometry':{'position','orientation','linear','angular'},'tf':{'transforms'},'joint_state':{'name','position','velocity'},'bulk_release':{'index','lease'}}[kind]
        if not isinstance(data,dict) or set(data)!=expected:
            raise ValueError('malformed typed message fields')
        if kind=='bulk_release':
            if any(type(v) is not int or v<0 for v in data.values()) or data['index']>=mapping['bulk']['buffers']:
                raise ValueError('malformed bulk release')
        elif mapping['kind']=='tf':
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
