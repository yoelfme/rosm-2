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
from rclpy.action import get_action_client_names_and_types_by_node, get_action_server_names_and_types_by_node
from rclpy.qos import QoSProfile, ReliabilityPolicy, DurabilityPolicy
from rclpy.utilities import get_rmw_implementation_identifier
from rosidl_runtime_py.utilities import get_message
from rosidl_runtime_py.convert import message_to_ordereddict
from rosidl_generator_py import import_type_support
from ament_index_python.packages import get_package_prefix, PackageNotFoundError
from rclpy.impl.implementation_singleton import rclpy_implementation
from rcl_interfaces.msg import Parameter as ParameterMsg, ParameterType, ParameterValue
from rcl_interfaces.srv import (DescribeParameters, GetParameters, ListParameters, SetParameters,
                                SetParametersAtomically)
from lifecycle_msgs.msg import Transition
from lifecycle_msgs.srv import ChangeState, GetAvailableTransitions, GetState
import datetime
from functools import partial
import math

started = time.monotonic_ns()
def stamp():
    return {'identity': identity, 'origin': 'ros_observer', 'observed_ns': time.monotonic_ns()-started, 'simulation_ns': simulation_ns}
def emit(value):
    encoded = json.dumps(_finite(value))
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
_finite = runpy.run_path(str(Path(__file__).with_name('finite_json.py')))['finite']
TopicRate = runpy.run_path(str(Path(__file__).with_name('topic_rate.py')))['TopicRate']
RateSet = runpy.run_path(str(Path(__file__).with_name('rate_set.py')))['RateSet']
SceneFeed = runpy.run_path(str(Path(__file__).with_name('scene_feed.py')))['SceneFeed']
RosoutLog = runpy.run_path(str(Path(__file__).with_name('rosout_log.py')))['RosoutLog']
PreviewRing = runpy.run_path(str(Path(__file__).with_name('preview_ring.py')))['PreviewRing']
_graph = runpy.run_path(str(Path(__file__).with_name('ros_graph.py')))['graph']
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
      'operations':['graph','sample','release','list_parameters','get_parameters','set_parameters','set_parameters_atomically',
                    'get_lifecycle_state','get_available_transitions','change_lifecycle_state'], 'dependencies':{'python':sys.version.split()[0], 'rclpy':version('rclpy'),
      'rclpy_path':str(Path(rclpy.__file__).resolve()), 'rmw':rmw, 'rmw_version':version(rmw),
      'rclpy_native_sha256':hashlib.sha256(Path(rclpy_implementation.__file__).read_bytes()).hexdigest(),
      'rmw_native_path':str(rmw_path), 'rmw_native_sha256':hashlib.sha256(rmw_path.read_bytes()).hexdigest(),
      'python_executable':str(Path(sys.executable).resolve()),
      'runtime_lock_sha256':lock, 'context_id':identity['context_id']}})

# Every /rosout message of the domain goes to the window as a log (#154).
# The observer itself keeps enable_rosout=False, so it publishes none.
rosout_log = RosoutLog('rosm_observer_')
def on_rosout(message):
    log = rosout_log.log(message, time.monotonic_ns())
    if log is not None:
        emit({'type':'log', 'stamp':stamp(), 'log':log})
node.create_subscription(get_message('rcl_interfaces/msg/Log'), '/rosout', on_rosout,
                         QoSProfile(depth=100, reliability=ReliabilityPolicy.RELIABLE))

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
# The preview subscription stays while the same topic is sampled again, so it
# also measures the selected topic's rate (#157). /clock is read as the rate's
# time base and as every envelope's stamp (#222), only while it is published.
subscription_key = None
subscription_until = 0
subscription_kept = False
topic_rate = None
clock_subscription = None
simulation_ns = None
def on_clock(message):
    global simulation_ns
    simulation_ns = message.clock.sec*1_000_000_000+message.clock.nanosec
def sync_clock():
    global clock_subscription, simulation_ns
    wanted = node.count_publishers('/clock') > 0
    if wanted and clock_subscription is None:
        clock_subscription = node.create_subscription(
            get_message('rosgraph_msgs/msg/Clock'), '/clock', on_clock,
            QoSProfile(depth=1, reliability=ReliabilityPolicy.BEST_EFFORT))
    elif not wanted and clock_subscription is not None:
        node.destroy_subscription(clock_subscription); clock_subscription = simulation_ns = None
def drop_subscription():
    global subscription, subscription_key, topic_rate
    if subscription is not None: node.destroy_subscription(subscription)
    subscription = subscription_key = topic_rate = None
    sync_clock()
# Parameter and lifecycle requests in arrival order (#304): a started
# ServiceCall, or a (command, arrival) that waits for an earlier request to the
# same node, so one node's requests keep their order. They run beside every
# other observation, so a node that does not answer delays only its own
# requests, each for at most 8 s from its arrival.
service_calls = []
# An Image preview (#227) writes one frame at a time into the window's ring,
# at most one every IMAGE_PERIOD_NS, and sends only its descriptor.
IMAGE = 'sensor_msgs/msg/Image'
IMAGE_PERIOD_NS = 200_000_000
preview_ring = None
image_due_ns = 0
# This bounded live preview intentionally accepts loss. It takes the kept
# message only when every publisher keeps one, since a transient local
# subscription would not match a volatile publisher (#112). Fast DDS replays a
# kept message only to a reliable reader, so a kept preview is reliable when
# every publisher is; a reliable reader would not match a best-effort one.
# An Image preview is reliable whenever every publisher is (#227): a
# best-effort reader lost 239 of 282 640x480 frames on loopback (#223).
def preview_qos(publishers, image=False):
    kept = all(p.qos_profile.durability == DurabilityPolicy.TRANSIENT_LOCAL for p in publishers)
    reliable = all(p.qos_profile.reliability == ReliabilityPolicy.RELIABLE for p in publishers)
    durability = DurabilityPolicy.TRANSIENT_LOCAL if kept else DurabilityPolicy.VOLATILE
    reliability = ReliabilityPolicy.RELIABLE if (kept or image) and reliable else ReliabilityPolicy.BEST_EFFORT
    return (QoSProfile(depth=1, reliability=reliability, durability=durability),
            {'history':'keep_last', 'depth':1, 'reliability':reliability.name.lower(), 'durability':durability.name.lower()})

# Every topic drawn around the selection has a rate-only raw subscription
# (#170); the window names the drawn set with each graph request. It is best
# effort, except an Image whose publishers are all reliable (#299): a best
# effort reader of 640x480 frames got none in 6 s on loopback. So an Image
# with a best-effort publisher still has no drawn rate (#223). Each graph
# request computes this again, so a new publisher changes the reader.
def rate_qos(topic, type_name):
    publishers = node.get_publishers_info_by_topic(topic) if type_name == IMAGE else []
    reliable = bool(publishers) and all(p.qos_profile.reliability == ReliabilityPolicy.RELIABLE for p in publishers)
    return QoSProfile(depth=10, reliability=ReliabilityPolicy.RELIABLE if reliable else ReliabilityPolicy.BEST_EFFORT)
rates = RateSet(node, get_message, rate_qos, lambda: (time.monotonic_ns(), simulation_ns))

# The Scene overlays' topics (#354), named with each graph request. A topic
# whose publishers all keep their message (/tf_static) is read kept and
# reliable; any other is read best effort, deep enough for a busy /tf.
def feed_qos(topic, type_name):
    publishers = node.get_publishers_info_by_topic(topic)
    if publishers and all(p.qos_profile.durability == DurabilityPolicy.TRANSIENT_LOCAL for p in publishers):
        return QoSProfile(depth=100, reliability=ReliabilityPolicy.RELIABLE, durability=DurabilityPolicy.TRANSIENT_LOCAL)
    return QoSProfile(depth=10, reliability=ReliabilityPolicy.BEST_EFFORT)
scene_feed = SceneFeed(node, get_message, feed_qos,
                       lambda feed: emit({'type':'scene_feed', 'stamp':stamp(), 'feed':feed}), time.monotonic_ns)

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
    preview_qos: dict
    verification: object
    deadline: float


def graph():
    return _graph(node, partial(get_action_server_names_and_types_by_node, node),
                  partial(get_action_client_names_and_types_by_node, node))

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

# Parameter operations use the node's standard parameter services through
# upstream rclpy service clients (#79). The worker declares no parameter of its
# own and never sets a value without a request. Each result names the node and
# the service that answered, so endpoint identity is visible in the inspector.
PARAMETER_OPERATIONS = ('list_parameters', 'get_parameters', 'set_parameters', 'set_parameters_atomically')
PARAMETER_TYPE_NAMES = {
    ParameterType.PARAMETER_NOT_SET: 'not_set', ParameterType.PARAMETER_BOOL: 'bool',
    ParameterType.PARAMETER_INTEGER: 'integer', ParameterType.PARAMETER_DOUBLE: 'double',
    ParameterType.PARAMETER_STRING: 'string', ParameterType.PARAMETER_BYTE_ARRAY: 'byte_array',
    ParameterType.PARAMETER_BOOL_ARRAY: 'bool_array', ParameterType.PARAMETER_INTEGER_ARRAY: 'integer_array',
    ParameterType.PARAMETER_DOUBLE_ARRAY: 'double_array', ParameterType.PARAMETER_STRING_ARRAY: 'string_array'}
PARAMETER_TYPE_CODES = {name: code for code, name in PARAMETER_TYPE_NAMES.items()}
PARAMETER_FIELDS = {name: name+'_value' for name in PARAMETER_TYPE_NAMES.values() if name != 'not_set'}
# A value that would exceed the bounded control channel is cut to a preview
# with the omitted count, in the same way a sample is bounded.
PREVIEW_ELEMENTS = 32
PREVIEW_CHARS = 1024

def finite(number):
    """JSON has no NaN or infinity; those read as their repr text."""
    return number if math.isfinite(number) else repr(number)

def parameter_json(value):
    """A ParameterValue as its type name, a bounded JSON preview and the omitted count."""
    name = PARAMETER_TYPE_NAMES.get(value.type, 'not_set')
    if name == 'not_set':
        return name, None, 0
    raw = getattr(value, PARAMETER_FIELDS[name])
    if name == 'byte_array':
        raw = [item[0] if isinstance(item, (bytes, bytearray)) else int(item) for item in raw]
    if name.endswith('_array'):
        items = list(raw)
        preview = [finite(item) if name == 'double_array' else item for item in items[:PREVIEW_ELEMENTS]]
        return name, preview, max(0, len(items)-PREVIEW_ELEMENTS)
    if name == 'string':
        return name, raw[:PREVIEW_CHARS], max(0, len(raw)-PREVIEW_CHARS)
    if name == 'double':
        return name, finite(raw), 0
    return name, raw, 0

def parameter_element(value, element):
    if element == 'bool' and isinstance(value, bool):
        return value
    if isinstance(value, bool):
        raise ValueError(f'value is not a {element}')
    if element == 'integer' and isinstance(value, int):
        return value
    if element == 'double' and isinstance(value, (int, float)):
        return float(value)
    if element == 'string' and isinstance(value, str):
        return value
    if element == 'byte' and isinstance(value, int) and 0 <= value <= 255:
        return bytes([value])
    raise ValueError(f'value is not a {element}')

def parameter_message(item):
    """A requested name, type name and JSON value as the upstream Parameter message."""
    name, type_name, value = str(item['name']), str(item['type']), item.get('value')
    if type_name not in PARAMETER_TYPE_CODES:
        raise ValueError('unknown parameter type: '+type_name)
    parameter_value = ParameterValue(type=PARAMETER_TYPE_CODES[type_name])
    if type_name != 'not_set':
        if type_name.endswith('_array'):
            if not isinstance(value, list):
                raise ValueError(f'value is not a {type_name}')
            converted = [parameter_element(element, type_name[:-6]) for element in value]
        else:
            converted = parameter_element(value, type_name)
        setattr(parameter_value, PARAMETER_FIELDS[type_name], converted)
    return ParameterMsg(name=name, value=parameter_value)

class ServiceCall:
    """One request against a named node's standard services, advanced by the main loop.

    A subclass begins its first call in `begin` and maps each response in
    `finish`. A timeout is never a success: the node's state is unknown.
    """
    unknown = 'state unknown'

    def __init__(self, request, now):
        self.request = request
        arguments = request['arguments']
        self.namespace = str(arguments.get('namespace', '/')) or '/'
        self.name = str(arguments.get('node', ''))
        self.node_name = f"{self.namespace.rstrip('/')}/{self.name}"
        self.operation = request['operation']
        self.deadline = now+min(request['timeout_ms']/1000-.2, 8)
        self.client = None
        self.future = None
        self.make_request = None
        self.service = None
        self.finished = False
        self.begin(arguments)

    def identity(self):
        return {'node': self.node_name, 'service': self.service}

    def call(self, service_type, suffix, make_request):
        self.close()
        self.service = f'{self.node_name}/{suffix}'
        self.client = node.create_client(service_type, self.service)
        self.make_request = make_request
        self.future = None

    def close(self):
        if self.client is not None:
            node.destroy_client(self.client)
            self.client = None

    def answer(self, outcome, detail):
        complete(self.request, outcome, detail)
        self.close()
        self.finished = True
        return True

    def step(self, now):
        """Advance the call. Returns True once the request is complete."""
        if self.finished:
            return True
        try:
            if self.future is None:
                if not self.client.service_is_ready():
                    if now >= self.deadline:
                        return self.timed_out('service not available')
                    return False
                self.future = self.client.call_async(self.make_request())
            if not self.future.done():
                if now >= self.deadline:
                    return self.timed_out('service did not answer')
                return False
            return self.finish(self.future.result())
        except Exception as error:
            return self.answer('failure', {**self.identity(), 'diagnostic': str(error)})

    def timed_out(self, why):
        return self.answer('timed_out', {**self.identity(), 'diagnostic': f'{why}; {self.unknown}'})

    def begin(self, arguments):
        raise NotImplementedError

    def finish(self, response):
        raise NotImplementedError


class ParameterCall(ServiceCall):
    """One parameter request against the named node's standard parameter services."""
    unknown = 'values unknown'

    def begin(self, arguments):
        self.names = [str(name) for name in arguments.get('names', [])]
        self.parameters = list(arguments.get('parameters', []))
        if self.operation == 'list_parameters':
            self.call(ListParameters, 'list_parameters', lambda: ListParameters.Request(prefixes=[], depth=0))
        elif self.operation == 'get_parameters':
            names = list(self.names)
            self.call(GetParameters, 'get_parameters', lambda: GetParameters.Request(names=names))
        elif self.operation == 'set_parameters':
            messages = [parameter_message(item) for item in self.parameters]
            self.call(SetParameters, 'set_parameters', lambda: SetParameters.Request(parameters=messages))
        else:
            messages = [parameter_message(item) for item in self.parameters]
            self.call(SetParametersAtomically, 'set_parameters_atomically',
                      lambda: SetParametersAtomically.Request(parameters=messages))

    def timed_out(self, why):
        return super().timed_out('parameter '+why)

    def finish(self, response):
        if self.operation == 'list_parameters' and self.service.endswith('/list_parameters'):
            names = list(response.result.names)
            if not names:
                return self.answer('success', {**self.identity(), 'listed_by': self.service, 'parameters': []})
            self.call(DescribeParameters, 'describe_parameters', lambda: DescribeParameters.Request(names=names))
            return False
        if self.operation == 'list_parameters':
            parameters = [{'name': d.name, 'type': PARAMETER_TYPE_NAMES.get(d.type, 'not_set')} for d in response.descriptors]
            detail = {**self.identity(), 'listed_by': f'{self.node_name}/list_parameters', 'parameters': parameters}
        elif self.operation == 'get_parameters':
            values = []
            for name, value in zip(self.names, response.values):
                type_name, preview, omitted = parameter_json(value)
                values.append({'name': name, 'type': type_name, 'value': preview, 'omitted': omitted})
            read_at = datetime.datetime.now(datetime.timezone.utc).isoformat(timespec='milliseconds')
            detail = {**self.identity(), 'read_at': read_at.replace('+00:00', 'Z'), 'values': values}
        elif self.operation == 'set_parameters':
            results = [{'name': item['name'], 'successful': bool(result.successful), 'reason': result.reason}
                       for item, result in zip(self.parameters, response.results)]
            detail = {**self.identity(), 'results': results}
        else:
            detail = {**self.identity(), 'result': {'successful': bool(response.result.successful),
                                                    'reason': response.result.reason}}
        return self.answer('success', detail)


# Lifecycle operations use the node's standard lifecycle services through
# upstream rclpy service clients (#81). A node is managed when its lifecycle
# services are present in the graph. The worker never requests a transition
# without a request, and it reports the node's own answer and the state it
# reads back as separate results, so a failed process is never shown as a
# successful shutdown.
LIFECYCLE_OPERATIONS = ('get_lifecycle_state', 'get_available_transitions', 'change_lifecycle_state')
LIFECYCLE_SERVICES = {'get_state': 'lifecycle_msgs/srv/GetState', 'change_state': 'lifecycle_msgs/srv/ChangeState'}

def lifecycle_label(state):
    return {'id': int(state.id), 'label': str(state.label)}

class LifecycleCall(ServiceCall):
    """One lifecycle request against the named node's standard lifecycle services."""

    def begin(self, arguments):
        self.transition = arguments.get('transition')
        self.label = str(arguments.get('label', ''))
        if (self.name, self.namespace) not in node.get_node_names_and_namespaces():
            # The node is not in the graph: unreachable is an observation, not a state.
            self.answer('success', {**self.identity(), 'reachable': False, 'managed': None,
                                    'reason': 'node not in graph'})
            return
        offered = dict(node.get_service_names_and_types_by_node(self.name, self.namespace))
        managed = all(offered.get(f'{self.node_name}/{suffix}') == [kind] for suffix, kind in LIFECYCLE_SERVICES.items())
        if not managed:
            self.answer('success', {**self.identity(), 'reachable': True, 'managed': False})
            return
        if self.operation == 'get_lifecycle_state':
            self.call(GetState, 'get_state', GetState.Request)
        elif self.operation == 'get_available_transitions':
            self.call(GetAvailableTransitions, 'get_available_transitions', GetAvailableTransitions.Request)
        else:
            transition = int(self.transition)
            self.call(ChangeState, 'change_state', lambda: ChangeState.Request(transition=Transition(id=transition)))

    def timed_out(self, why):
        return super().timed_out('lifecycle '+why)

    def finish(self, response):
        detail = {**self.identity(), 'reachable': True, 'managed': True}
        if self.operation == 'get_lifecycle_state':
            detail['state'] = lifecycle_label(response.current_state)
        elif self.operation == 'get_available_transitions':
            detail['transitions'] = [{**lifecycle_label(item.transition), 'start': lifecycle_label(item.start_state),
                                      'goal': lifecycle_label(item.goal_state)} for item in response.available_transitions]
        else:
            detail['transition'] = {'id': int(self.transition), 'label': self.label}
            detail['successful'] = bool(response.success)
        return self.answer('success', detail)

try:
    while ros.ok():
        now = time.monotonic()
        if now-last_heartbeat >= .2:
            emit({'type':'heartbeat', 'stamp':stamp()}); last_heartbeat = now
        if owner_closed.is_set(): break
        # Serialize observations through the existing bounded input queue. A
        # background integrity scan is not a failed concurrent observation.
        # A parameter or lifecycle request does not hold the queue (#304).
        command = 'empty'
        if pending is None and checking is None and sample_delivery is None:
            try: command = commands.get_nowait()
            except queue.Empty: pass
        if command != 'empty':
            if command['type'] != 'request': continue
            emit({'type':'ack','request_id':command['request_id'],'stamp':stamp()})
            if command['identity'] != identity:
                complete(command, 'failure', {'diagnostic':'stale identity'})
            elif command['operation'] == 'release':
                # The window gives a frame's lease back once it holds its copy.
                try:
                    preview_ring.release(command['arguments']['index'], command['arguments']['lease'])
                    complete(command, 'success', {})
                except Exception as error:
                    complete(command, 'failure', {'diagnostic':str(error)})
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
                    drawn = (command.get('arguments') or {}).get('rates')
                    if drawn is not None:
                        rates.replace(drawn)
                        sync_clock()
                    wanted = (command.get('arguments') or {}).get('scene_feed')
                    if wanted is not None:
                        scene_feed.replace(wanted)
                    complete(command, 'success', {**graph(), 'rates':rates.report()})
                elif command['operation'] == 'sample':
                    pending = {'request':command,'deadline':now+min(command['timeout_ms']/1000-.2, 8)}
                elif command['operation'] in PARAMETER_OPERATIONS or command['operation'] in LIFECYCLE_OPERATIONS:
                    service_calls.append((command, now))
                else:
                    complete(command, 'failure', {'diagnostic':'unsupported operation'})
        if pending:
            request = pending['request']
            try:
                topic = request['arguments']['topic']; type_name = request['arguments']['type']
                if type_name == IMAGE and (preview_ring is None or preview_ring.name != request['arguments']['ring']['name']):
                    preview_ring = PreviewRing(request['arguments']['ring'])
                cls, local_hash, support = schema(type_name)
                publishers = endpoints(topic, type_name, local_hash)
                subscription_until = now+1
                if subscription is not None and subscription_key != (topic, type_name):
                    drop_subscription()
                if publishers and subscription is None:
                    def receive(raw, info):
                        global pending, sample_delivery
                        topic_rate.arrived(time.monotonic_ns(), simulation_ns)
                        if type_name == IMAGE and time.monotonic_ns() < image_due_ns:
                            return
                        # Hold at most one raw preview while verifying off-executor.
                        if sample_delivery is None and pending is not None:
                            sample_delivery = SampleDelivery(
                                request=pending['request'], topic=topic, type_name=type_name,
                                message_class=cls, type_hash=local_hash, support=support,
                                raw=raw, message_info=info, preview_qos=qos_record,
                                verification=overlay_integrity.request(), deadline=pending['deadline'])
                            pending = None
                    qos, qos_record = preview_qos(publishers, type_name == IMAGE)
                    topic_rate = TopicRate()
                    subscription = node.create_subscription(cls, topic, receive, qos, raw=True)
                    subscription_key = (topic, type_name)
                    subscription_kept = qos_record['durability'] == 'transient_local'
                sync_clock()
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
                message = deserialize_message(delivery.raw, delivery.message_class)
                leased = image = None
                if delivery.type_name == IMAGE:
                    # The bytes go to the ring, never into this JSON channel; a
                    # frame that finds every buffer leased is dropped and the
                    # request waits for the next one.
                    leased = preview_ring.write(message.data)
                    if leased is None:
                        pending = {'request':delivery.request,'deadline':delivery.deadline}
                    else:
                        image_due_ns = time.monotonic_ns()+IMAGE_PERIOD_NS
                        # A lease number is new for every frame, so it is the frame's sequence too.
                        image = {'index':leased[0], 'lease':leased[1], 'sequence':leased[1], 'shape':[message.height, message.width],
                                 'encoding':message.encoding, 'length':len(message.data), 'stride':message.step,
                                 'stamp':{'sec':message.header.stamp.sec, 'nanosec':message.header.stamp.nanosec},
                                 'frame':message.header.frame_id, 'dropped':preview_ring.dropped}
                    message.data = []
                if delivery.type_name == 'sensor_msgs/msg/PointCloud2':
                    message.data = []  # a cloud's bytes exceed the 64 KiB channel; the fields, size and rate stay (#322)
                if delivery.type_name != IMAGE or leased is not None:
                    value = message_to_ordereddict(message)
                    if topic_rate is not None:
                        topic_rate.previewed(time.monotonic_ns(), simulation_ns)
                    subscription_until = now+1
                    complete(delivery.request, 'success', {'topic':delivery.topic,'type':delivery.type_name,'type_hash':delivery.type_hash,
                             'support':delivery.support,'value':value,'image':image,'message_info':delivery.message_info,'preview_qos':delivery.preview_qos,
                             'rate':topic_rate.report() if topic_rate is not None else None,
                             'verified_publishers':[{'node':p.node_name,'gid':list(p.endpoint_gid)} for p in current]})
            except Exception as error:
                complete(delivery.request, 'failure', {'diagnostic':str(error)})
                context_invalid = isinstance(error, ContextChanged)
        busy, waiting = set(), []
        for call in service_calls:
            request = call.request if isinstance(call, ServiceCall) else call[0]
            arguments = request.get('arguments') or {}
            target = (arguments.get('namespace'), arguments.get('node'))
            if target in busy:
                waiting.append(call); continue
            busy.add(target)
            if not isinstance(call, ServiceCall):
                kind = ParameterCall if request['operation'] in PARAMETER_OPERATIONS else LifecycleCall
                try:
                    call = kind(*call)
                except Exception as error:
                    complete(request, 'failure', {'diagnostic':str(error)}); continue
            if not call.step(now):
                waiting.append(call)
        service_calls = waiting
        if context_invalid:
            print('context_changed: invalidating native worker', file=sys.stderr, flush=True)
            break
        executor.spin_once(timeout_sec=.02)
        scene_feed.tick()
        # A kept preview is taken again by a new subscription; a live one
        # stays for the next request and goes a second after the last.
        if pending is None and sample_delivery is None and subscription is not None and (
                subscription_kept or now >= subscription_until):
            drop_subscription()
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
