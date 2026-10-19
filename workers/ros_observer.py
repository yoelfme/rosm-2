"""Narrow native Jazzy observation adapter. ROS remains upstream rclpy/Fast DDS."""
import hashlib
from dataclasses import dataclass
import json
import os
import queue
import sys
import threading
import time
import xml.etree.ElementTree as ET
from pathlib import Path

context = json.loads(Path(sys.argv[1]).read_text())
selection = context['selection']
identity = context['identity']
prefix = Path(selection['runtime_prefix'])
prefixes = [Path(p) for p in selection['overlays']] + [prefix]
# -I excludes ambient PYTHONPATH, user site and cwd; only declared overlays enter.
sys.path[:0] = [str(p/'lib/python3.12/site-packages') for p in prefixes]
sys.dont_write_bytecode = True
for relative, expected in context['effective']['runtime_artifacts'].items():
    if hashlib.sha256((prefix/relative).read_bytes()).hexdigest() != expected:
        raise RuntimeError('runtime artifact changed after context resolution: '+relative)
import rclpy
if not Path(rclpy.__file__).resolve().is_relative_to(prefix):
    raise RuntimeError('locked runtime dependency shadowed: rclpy')
from rclpy.context import Context
from rclpy.executors import SingleThreadedExecutor
from rclpy.serialization import deserialize_message
from rclpy.qos import QoSProfile, ReliabilityPolicy, DurabilityPolicy
from rclpy.utilities import get_rmw_implementation_identifier
from rosidl_runtime_py.utilities import get_message
from rosidl_runtime_py.convert import message_to_ordereddict
from rosidl_generator_py import import_type_support
from ament_index_python.packages import get_package_prefix, PackageNotFoundError
from rclpy.impl.implementation_singleton import rclpy_implementation

started = time.monotonic_ns()
def stamp():
    return {'identity': identity, 'origin': 'ros_observer', 'observed_ns': time.monotonic_ns()-started, 'simulation_ns': None}
def emit(value):
    encoded = json.dumps(value)
    if len(encoded.encode())+1 > 65536:
        raise RuntimeError('observation exceeds bounded 64 KiB control channel')
    print(encoded, flush=True)
def complete(request, outcome, detail):
    emit({'type': 'complete', 'request_id': request['request_id'], 'stamp': stamp(), 'outcome': outcome, 'detail': detail})
def version(package):
    return ET.parse(prefix/'share'/package/'package.xml').getroot().findtext('version')

# Resolve our own helper explicitly: isolated Python never searches project cwd.
import runpy
_integrity = runpy.run_path(str(Path(__file__).with_name('overlay_integrity.py')))
ContextChanged = _integrity['ContextChanged']
overlay_integrity = _integrity['OverlayIntegrity'](context['effective']['overlays'])

if sys.version_info[:2] != (3, 12):
    raise RuntimeError('selected native worker requires Python 3.12')
lock = hashlib.sha256(Path(selection['runtime_lock']).read_bytes()).hexdigest()
if lock != context['effective']['runtime_lock_sha256']:
    raise RuntimeError('runtime lock changed after context resolution')
overlay_integrity.verify()
ros = Context()
rclpy.init(args=[], context=ros, domain_id=selection['domain'])
node = rclpy.create_node('rosm_observer_'+identity['context_id'][4:16], context=ros,
                         use_global_arguments=False, enable_rosout=False)
executor = SingleThreadedExecutor(context=ros)
executor.add_node(node)
rmw = get_rmw_implementation_identifier()
if rmw != 'rmw_fastrtps_cpp':
    raise RuntimeError('selected middleware is not Fast DDS')
# On the qualified native platform, report the actual loaded middleware image,
# not merely a requested RMW environment variable or an unrelated package.xml.
import ctypes
dyld = ctypes.CDLL(None)
dyld._dyld_image_count.restype = ctypes.c_uint32
dyld._dyld_get_image_name.argtypes = [ctypes.c_uint32]
dyld._dyld_get_image_name.restype = ctypes.c_char_p
images = [Path(dyld._dyld_get_image_name(i).decode()).resolve() for i in range(dyld._dyld_image_count())]
rmw_path = next(p for p in images if p.name == 'librmw_fastrtps_cpp.dylib')
if not rmw_path.is_relative_to(prefix):
    raise RuntimeError('locked runtime dependency shadowed: rmw_fastrtps_cpp')
emit({'type':'hello', 'major':1, 'minor':0, 'role':'ros_observer', 'identity':identity,
      'operations':['graph','sample'], 'dependencies':{'python':sys.version.split()[0], 'rclpy':version('rclpy'),
      'rclpy_path':str(Path(rclpy.__file__).resolve()), 'rmw':rmw, 'rmw_version':version(rmw),
      'rclpy_native_sha256':hashlib.sha256(Path(rclpy_implementation.__file__).read_bytes()).hexdigest(),
      'rmw_native_path':str(rmw_path), 'rmw_native_sha256':hashlib.sha256(rmw_path.read_bytes()).hexdigest(),
      'python_executable':str(Path(sys.executable).resolve()),
      'runtime_lock_sha256':lock, 'context_id':identity['context_id']}})

commands = queue.Queue(maxsize=64)
owner_closed = threading.Event()
def read_commands():
    try:
        for line in sys.stdin:
            commands.put(json.loads(line))
    finally:
        owner_closed.set()
threading.Thread(target=read_commands, daemon=True).start()
pending = None
subscription = None
# This bounded live preview intentionally accepts loss and no historical replay.
preview_qos = QoSProfile(depth=1, reliability=ReliabilityPolicy.BEST_EFFORT,
                         durability=DurabilityPolicy.VOLATILE)
preview_qos_record = {'history':'keep_last', 'depth':1,
                      'reliability':'best_effort', 'durability':'volatile'}
last_heartbeat = 0
context_invalid = False
checking = None
sample_delivery = None

@dataclass(frozen=True)
class SampleDelivery:
    """One captured preview awaiting its overlay-integrity decision."""
    request: dict
    topic: str
    type_name: str
    message_class: type
    type_hash: str
    support: dict
    raw: bytes
    message_info: object
    verification: object


def graph():
    return {'nodes':[{'name':n,'namespace':ns,'ownership':'external_or_unknown'} for n,ns in node.get_node_names_and_namespaces()],
            'topics':[{'name':n,'types':types,'publishers':[
                {'node':p.node_name,'namespace':p.node_namespace,'type':p.topic_type,'type_hash':str(p.topic_type_hash),
                 'gid':list(p.endpoint_gid), 'qos':{'reliability':p.qos_profile.reliability.name,'durability':p.qos_profile.durability.name},
                 'ownership':'external_or_unknown'} for p in node.get_publishers_info_by_topic(n)]}
                for n,types in node.get_topic_names_and_types()]}

def schema(type_name):
    package, kind, name = type_name.split('/')
    if kind != 'msg':
        raise ValueError('type_support_unavailable: sample requires a ROS message type')
    try:
        location = Path(get_package_prefix(package)).resolve()
    except PackageNotFoundError as error:
        raise ValueError('type_support_unavailable: '+str(error)) from error
    descriptor = location/'share'/package/kind/(name+'.json')
    if not descriptor.is_file():
        raise ValueError('schema_unverified: selected type has no generated hash descriptor')
    description = json.loads(descriptor.read_text())
    local_hash = next(item['hash_string'] for item in description['type_hashes'] if item['type_name'] == type_name)
    try:
        cls = get_message(type_name)
        support = import_type_support(package)
    except (ImportError, AttributeError) as error:
        raise ValueError('type_support_unavailable: '+str(error)) from error
    module_path = Path(sys.modules[cls.__module__].__file__).resolve()
    support_path = Path(support.__file__).resolve()
    if not module_path.is_relative_to(location) or not support_path.is_relative_to(location):
        raise ValueError('schema_conflict: Python and native type support resolve to different prefixes')
    return cls, local_hash, {'prefix':str(location), 'python':str(module_path), 'native':str(support_path),
                             'native_sha256':hashlib.sha256(support_path.read_bytes()).hexdigest()}

def endpoints(topic, type_name, local_hash):
    found = node.get_publishers_info_by_topic(topic)
    for endpoint in found:
        remote_hash = str(endpoint.topic_type_hash)
        if remote_hash == 'INVALID':
            raise ValueError('schema_unverified: publisher did not advertise a valid type hash')
        if endpoint.topic_type != type_name or remote_hash != local_hash:
            raise ValueError('schema_conflict: publisher type/hash differs from selected support: '+remote_hash)
    return found

try:
    while ros.ok():
        now = time.monotonic()
        if now-last_heartbeat >= .2:
            emit({'type':'heartbeat', 'stamp':stamp()}); last_heartbeat = now
        if owner_closed.is_set(): break
        # Serialize observations through the existing bounded input queue. A
        # background integrity scan is not a failed concurrent observation.
        command = 'empty'
        if pending is None and checking is None and sample_delivery is None:
            try: command = commands.get_nowait()
            except queue.Empty: pass
        if command != 'empty':
            if command['type'] != 'request': continue
            emit({'type':'ack','request_id':command['request_id'],'stamp':stamp()})
            if command['identity'] != identity:
                complete(command, 'failure', {'diagnostic':'stale identity'})
            else:
                checking = (command, overlay_integrity.request())
        if checking is not None and checking[1].done():
            command, verification = checking
            checking = None
            try:
                verification.result()
            except Exception as error:
                complete(command, 'failure', {'diagnostic':str(error)})
                context_invalid = True
            else:
                if command['operation'] == 'graph':
                    complete(command, 'success', graph())
                elif command['operation'] == 'sample':
                    pending = {'request':command,'deadline':now+min(command['timeout_ms']/1000-.2, 8)}
                else:
                    complete(command, 'failure', {'diagnostic':'unsupported operation'})
        if pending:
            request = pending['request']
            try:
                topic = request['arguments']['topic']; type_name = request['arguments']['type']
                cls, local_hash, support = schema(type_name)
                publishers = endpoints(topic, type_name, local_hash)
                if publishers and subscription is None:
                    def receive(raw, info):
                        global pending, sample_delivery
                        # Hold at most one raw preview while verifying off-executor.
                        if sample_delivery is None and pending is not None:
                            sample_delivery = SampleDelivery(
                                request=request, topic=topic, type_name=type_name,
                                message_class=cls, type_hash=local_hash, support=support,
                                raw=raw, message_info=info, verification=overlay_integrity.request())
                            pending = None
                    subscription = node.create_subscription(cls, topic, receive, preview_qos, raw=True)
                if now >= pending['deadline']:
                    raise ValueError('missing_producer_or_sample: bounded observation deadline exceeded')
            except Exception as error:
                complete(request, 'failure', {'diagnostic':str(error)}); pending = None
                context_invalid = isinstance(error, ContextChanged)
        if sample_delivery is not None and sample_delivery.verification.done():
            delivery = sample_delivery
            sample_delivery = None
            try:
                delivery.verification.result()
                # Jazzy has no sender GID on MessageInfo; recheck the full set.
                current = endpoints(delivery.topic, delivery.type_name, delivery.type_hash)
                if not current:
                    raise ValueError('schema_unverified: no verified publisher in current graph')
                value = message_to_ordereddict(deserialize_message(delivery.raw, delivery.message_class))
                complete(delivery.request, 'success', {'topic':delivery.topic,'type':delivery.type_name,'type_hash':delivery.type_hash,
                         'support':delivery.support,'value':value,'message_info':delivery.message_info,'preview_qos':preview_qos_record,
                         'verified_publishers':[{'node':p.node_name,'gid':list(p.endpoint_gid)} for p in current]})
            except Exception as error:
                complete(delivery.request, 'failure', {'diagnostic':str(error)})
                context_invalid = isinstance(error, ContextChanged)
        if context_invalid:
            print('context_changed: invalidating native worker', file=sys.stderr, flush=True)
            break
        executor.spin_once(timeout_sec=.02)
        if pending is None and subscription is not None:
            node.destroy_subscription(subscription); subscription = None
        if context_invalid:
            print('context_changed: invalidating native worker', file=sys.stderr, flush=True)
            break
except KeyboardInterrupt:
    pass
finally:
    overlay_integrity.close()
    executor.shutdown()
    node.destroy_node()
    if ros.ok(): ros.shutdown()
