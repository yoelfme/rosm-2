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
BULK_KINDS = ('laser_scan','image','point_cloud2')
# The ROS to Gazebo kinds: unstamped commands, checked by the Harmonic adapter.
COMMAND_KINDS = ('twist','twist_stamped','int32','string')
# sensor_msgs/PointField datatypes (INT8 1 .. FLOAT64 8) and their bytes; the native adds 1 to the gz enum (INT8 0).
POINT_FIELD_BYTES = {1:1,2:1,3:2,4:2,5:4,6:4,7:4,8:8}
# The ROS image encodings the native writes for the gz pixel formats a camera emits (#214), with their bytes per pixel; the native refuses any other format by name.
IMAGE_ENCODINGS = {'mono8':1,'mono16':2,'rgb8':3,'bgr8':3,'32FC1':4,'bayer_rggb8':1,'bayer_bggr8':1,'bayer_gbrg8':1,'bayer_grbg8':1}

def keep_last(messages, packet, depth):
    """A full queue drops its oldest message, like a ROS KEEP_LAST publisher of that depth (#311). True on a drop."""
    messages.append(packet)
    if len(messages)<=depth:return False
    messages.popleft();return True

class DropLog:
    """The log of a full reliable queue's drops (#311): at most one stderr line a second per mapping, with the count."""
    def __init__(self, clock=time.monotonic, out=sys.stderr):
        self.clock=clock;self.out=out;self.unlogged={};self.logged={}
    def drop(self, key, depth, total):
        self.unlogged[key]=self.unlogged.get(key,0)+1
        now=self.clock()
        if key in self.logged and now-self.logged[key]<1:return
        print(f'bridge: full reliable queue {key} (depth {depth}) dropped its oldest {self.unlogged[key]} message(s); {total} dropped in all',file=self.out,flush=True)
        self.unlogged[key]=0;self.logged[key]=now

def descriptor(data, mapping, generation):
    """A bulk_sample descriptor against its mapping's ring: every disagreement is refused by the field's name."""
    extra = {'laser_scan':BULK_SCALARS,'point_cloud2':('fields','row_step','is_dense','is_bigendian')}.get(mapping['kind'],())
    expected = {'index','length','lease','kind','shape','encoding','stride','frame','generation',*extra}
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
    elif mapping['kind']=='point_cloud2':
        # shape is [height, width], stride the point step, length height*row_step (#322).
        if data['encoding']!='bytes':
            raise ValueError('point cloud descriptor encoding is not bytes')
        fields=data['fields']
        if not isinstance(fields,list) or not fields or any(not isinstance(f,dict) or set(f)!={'name','offset','datatype','count'} or type(f['name']) is not str
                or f['datatype'] not in POINT_FIELD_BYTES or any(type(f[k]) is not int or f[k]<0 for k in ('offset','count')) for f in fields):
            raise ValueError('malformed point cloud descriptor fields')
        if type(data['stride']) is not int or any(f['offset']+f['count']*POINT_FIELD_BYTES[f['datatype']]>data['stride'] for f in fields):
            raise ValueError('point cloud descriptor fields do not fit the stride (point step)')
        if type(data['row_step']) is not int or data['row_step']<shape[1]*data['stride']:
            raise ValueError('point cloud descriptor row_step is shorter than a row of points')
        if type(data['length']) is not int or data['length']!=shape[0]*data['row_step']:
            raise ValueError('point cloud descriptor length disagrees with height and row_step')
        for key in ('is_dense','is_bigendian'):
            if type(data[key]) is not bool:
                raise ValueError(f'malformed point cloud descriptor {key}')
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
        if kind in COMMAND_KINDS or kind=='bulk_release':
            if stamp is not None:
                raise ValueError('unstamped Twist must not fabricate simulation time')
        elif type(stamp) is not int or (not earlier and stamp<self.received_stamp.get(mapping['id'],0)) or stamp>(2**31-1)*1_000_000_000+999_999_999:
            raise ValueError('invalid/backwards simulation stamp without new generation')
        if kind in BULK_KINDS:
            descriptor(data,mapping,generation)
            self.received_sequence[mapping['id']]=sequence
            if not earlier:self.received_stamp[mapping['id']]=stamp
            return mapping
        expected={'clock':set(),'pose':{'position','orientation'},'imu':{'frame','orientation','angular_velocity','linear_acceleration'},'twist':{'linear','angular'},'odometry':{'frame','position','orientation','linear','angular'},'tf':{'transforms'},'joint_state':{'name','position','velocity'},'bulk_release':{'index','lease'},
                  'twist_stamped':{'linear','angular'},'int32':{'data'},'int32_to_ros':{'data'},'string':{'data'},'camera_info':{'frame','width','height','distortion_model','d','k','r','p'},'nav_sat_fix':{'frame','latitude','longitude','altitude'}}[kind]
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
        elif kind in ('int32','int32_to_ros'):
            if type(data['data']) is not int or not -2**31<=data['data']<2**31:
                raise ValueError('malformed typed int32')
        elif kind=='string':
            if type(data['data']) is not str:
                raise ValueError('malformed typed string')
        elif kind=='camera_info':
            # The gz header frame (#322), the size, the model name and the four matrices of sensor_msgs/CameraInfo.
            if type(data['frame']) is not str or type(data['distortion_model']) is not str or any(type(data[k]) is not int or data[k]<0 for k in ('width','height')) or not isinstance(data['d'],list):
                raise ValueError('malformed typed camera info')
            vector(data['d'],len(data['d']));vector(data['k'],9);vector(data['r'],9);vector(data['p'],12)
        elif kind=='nav_sat_fix':
            if type(data['frame']) is not str:
                raise ValueError('malformed typed nav sat fix')
            vector([data['latitude'],data['longitude'],data['altitude']],3)
        else:
            if 'frame' in data and type(data['frame']) is not str:
                raise ValueError('malformed typed frame')
            for key,values in data.items():
                if key!='frame':vector(values,4 if key=='orientation' else 3,unit=key=='orientation')
        self.received_sequence[mapping['id']]=sequence
        if stamp is not None:
            self.received_stamp[mapping['id']]=stamp
        return mapping
