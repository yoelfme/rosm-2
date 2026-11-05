"""Read a Python launch file into a launch description (#128, ADR 0005), or
with --evaluate into the converter's records (#324).

The program worker runs this file under the workspace environment's Python, so
argv is the launch file and the given name:=value pairs. It imports launch and
launch_ros only to evaluate generate_launch_description(), resolves every
substitution, condition and include with a launch context, and prints the
description JSON that crates/rosm-workspace/src/launch.rs reads. It never calls
the launch service and never starts a process. A refusal is printed instead,
with exit status 1. The texts are the constants of launch.rs.
"""
import json
import os
import re
import shlex
import sys
import time

out = os.fdopen(os.dup(1), 'w')
os.dup2(2, 1)  # what the launch file prints goes to stderr, never into the description

UNSUPPORTED_ACTION = 'launch action {name} is not executed by this increment: {file}'
UNSUPPORTED_ATTRIBUTE = 'launch attribute {name} of {action} is not executed by this increment: {file}'
MISSING_ARGUMENT = 'launch argument {name} has no value: {file}'
UNDECLARED_ARGUMENT = 'launch argument {name} is not declared; the declared arguments are {declared}: {file}'
NOT_READABLE = 'launch file not readable: {reason}: {file}'
PACKAGE_NOT_FOUND = 'package {name} not found in AMENT_PREFIX_PATH: {file}'
WRITES_INCLUDE = 'the launch file writes the launch file {name} before it includes it, and ROSM-2 does not convert such a file: {file}'
# --evaluate (#324): these includes and nodes are recorded for the converter, never loaded or started.
ROS_GZ_INCLUDES = {'ros_gz_sim': ('gz_sim.launch.py', 'gz_server.launch.py', 'gz_spawn_model.launch.py',
                                  'ros_gz_spawn_model.launch.py'), 'ros_gz_bridge': ('ros_gz_bridge.launch.py',)}
SCOPE_ACTIONS = ('PushLaunchConfigurations', 'PopLaunchConfigurations', 'PushEnvironment', 'PopEnvironment',
                 'ResetLaunchConfigurations', 'SetLaunchConfiguration', 'UnsetLaunchConfiguration')
NAME_ONLY_ACTIONS = ('LogInfo', 'SetParameter', 'SetRemap', 'SetUseSimTime', 'Shutdown', 'EmitEvent',
                     'LoadComposableNodes')
MARKER = os.path.abspath(__file__)


class Refusal(Exception):
    pass


def parameter_rules(params, prefix=''):
    """A dict of parameters as `-p name:=value` rules, as the native reader writes
    them; JSON is YAML, so each value keeps its type."""
    for name, value in params.items():
        if isinstance(value, dict):
            yield from parameter_rules(value, f'{prefix}{name}.')
        else:
            yield from ('-p', f'{prefix}{name}:={json.dumps(value)}')


def describe(path, pairs, evaluate=False):
    from launch import LaunchContext, LaunchDescription, Substitution
    from launch.actions import (DeclareLaunchArgument, ExecuteProcess, IncludeLaunchDescription, OpaqueFunction,
                                RegisterEventHandler, SetEnvironmentVariable, SetLaunchConfiguration, Shutdown)
    from launch.event_handlers import OnProcessExit
    from launch.launch_description_sources import get_launch_description_from_python_launch_file
    from launch.substitutions import TextSubstitution
    from launch.utilities import normalize_to_list_of_substitutions, perform_substitutions
    from launch_ros.actions import Node

    given = dict(pair.split(':=', 1) for pair in pairs)
    context = LaunchContext(noninteractive=True)
    context.launch_configurations.update(given)
    files = [path]
    arguments, additions, processes, handlers, by_action = [], [], [], [], {}
    records, started = [], time.time()

    def refuse(template, **fields):
        raise Refusal(template.format(file=files[-1], **fields))

    def put(pairs, name, value):
        pairs[:] = [pair for pair in pairs if pair[0] != name] + [[name, value]]

    def shutdown(entities, action):
        for entity in entities:
            if not isinstance(entity, Shutdown):
                refuse(UNSUPPORTED_ACTION, name=type(entity).__name__)
        if not entities:
            refuse(UNSUPPORTED_ATTRIBUTE, name='on_exit', action=action)

    def process(entity):
        action = type(entity).__name__
        description = entity.process_description
        if entity.shell:
            refuse(UNSUPPORTED_ATTRIBUTE, name='shell', action=action)
        if description.env is not None:
            refuse(UNSUPPORTED_ATTRIBUTE, name='env', action=action)
        node = None
        dicts = []
        if isinstance(entity, Node):
            # launch_ros writes each dict of parameters to a temporary file; keep
            # the dict instead (reading writes no file) and mark its place with
            # this existing file, which no launch file names as parameters.
            entity._create_params_file_from_dict = lambda params: dicts.append(params) or MARKER
            # As Node.execute, without its extensions' prepare_for_execute.
            entity._perform_substitutions(context)
            full = entity.node_name
            ros = {'ns': f'__ns:={entity.expanded_node_namespace}'}
            if Node.UNSPECIFIED_NODE_NAME not in full:
                ros['name'] = '__node:=' + full.rsplit('/', 1)[-1]
                node = '/' + full.replace(Node.UNSPECIFIED_NODE_NAMESPACE, '').lstrip('/')
            context.extend_locals({'ros_specific_arguments': ros})
        before = dict(os.environ)
        entity.prepare(context)
        if getattr(entity, '_ExecuteLocal__respawn', False):
            refuse(UNSUPPORTED_ATTRIBUTE, name='respawn', action=action)
        argv, cmd = [], description.final_cmd
        index = 0
        while index < len(cmd):
            if cmd[index] == '--params-file' and cmd[index + 1:index + 2] == [MARKER] and dicts:
                argv += parameter_rules(dicts.pop(0))
                index += 2
            else:
                argv.append(cmd[index])
                index += 1
        record = {'name': description.final_name, 'argv': argv}
        if description.final_cwd is not None:
            record['cwd'] = description.final_cwd
        environment = [list(pair) for pair in additions]
        for name, value in description.final_env.items():
            if before.get(name) != value:
                put(environment, name, value)
        if environment:
            record['environment'] = environment
        if node is not None:
            record['node'] = node
        if entity.get_sub_entities():
            shutdown(entity.get_sub_entities(), action)
            record['on_exit'] = 'shutdown'
        processes.append(record)
        by_action[id(entity)] = record

    def text(value):
        return perform_substitutions(context, normalize_to_list_of_substitutions(value))

    def call(action, *args, **kwargs):
        return {'call': action, 'args': list(args), 'kwargs': [[k, v] for k, v in kwargs.items() if v is not None],
                'at': files[-1]}

    def unrun(value):
        """A value with a Command keeps its text unrun, so the converter runs xacro as the
        text reader does; None when the value has no Command."""
        parts = getattr(value, 'value', value)
        parts = normalize_to_list_of_substitutions(parts) if isinstance(parts, (str, Substitution)) else parts
        if not isinstance(parts, (list, tuple)) or not any(type(p).__name__ == 'Command' for p in parts):
            return None
        from launch.substitutions import FindExecutable
        perform = FindExecutable.perform
        # FindExecutable stays its name, as the text reader reads it.
        FindExecutable.perform = lambda self, context: perform_substitutions(context, self.name)
        try:
            return call('Command', ''.join(text(p.command) if type(p).__name__ == 'Command' else text(p)
                                           for p in parts))
        finally:
            FindExecutable.perform = perform

    def argument(value):
        return unrun(value) or text(value)

    def parameters(items):
        from launch_ros.utilities.evaluate_parameters import evaluate_parameter_dict
        result = []
        for item in items:
            if isinstance(item, dict):
                entries = []
                for name, value in item.items():
                    command = unrun(value)
                    if command is None:
                        [(name, value)] = evaluate_parameter_dict(context, {name: value}).items()
                        value = list(value) if isinstance(value, tuple) else value
                    else:
                        name = text(list(name) if isinstance(name, tuple) else name)
                    entries.append([name, command or value])
                result.append({'dict': entries})
            else:
                file = getattr(item, 'param_file', item)
                result.append(os.fspath(file) if isinstance(file, os.PathLike) else text(file))
        return result

    def node(entity):
        field = lambda name: getattr(entity, '_Node__' + name, None)  # noqa: E731
        return call(
            'Node', package=None if field('package') is None else text(field('package')),
            executable=text(field('node_executable')),
            name=None if field('node_name') is None else text(field('node_name')),
            namespace=None if field('node_namespace') is None else text(field('node_namespace')),
            arguments=None if field('arguments') is None else [argument(a) for a in field('arguments')],
            parameters=parameters(field('parameters') or []) or None,
            remappings=[[text(a), text(b)] for a, b in field('remappings') or []] or None)

    def handler_record(handler):
        name = type(handler).__name__
        if name == 'OnShutdown':
            return call(name)
        actions = getattr(handler, '_OnActionEventBase__actions_on_event', None)
        if not actions:
            return {'fail': f'{files[-1]}: the event handler {name} runs a Python function, which ROSM-2 does not run'}
        key = {'OnProcessExit': 'on_exit', 'OnProcessStart': 'on_start', 'OnExecutionComplete': 'on_completion'}
        # The target Node, so the converter keeps the start order (#325).
        target = getattr(handler, '_OnActionEventBase__action_matcher', None)
        target = node(target) if isinstance(target, Node) else None
        return call(name, target_action=target, **{key.get(name, 'on_event'): collect(actions)})

    def collect(entities):
        nonlocal records
        outer, records = records, []
        for child in entities:
            walk(child)
        inner, records = records, outer
        return inner

    def intercept(entity):
        """Evaluate mode: record an action for the converter, or return False to walk it."""
        name = type(entity).__name__
        if isinstance(entity, IncludeLaunchDescription):
            source = entity.launch_description_source
            location = os.path.abspath(text(getattr(source, '_LaunchDescriptionSource__location')))
            package = os.path.basename(os.path.dirname(os.path.dirname(location)))
            if os.path.basename(os.path.dirname(location)) == 'launch' and \
                    os.path.basename(location) in ROS_GZ_INCLUDES.get(package, ()):
                records.append(call(name, location, launch_arguments=[
                    [text(n), text(v)] for n, v in entity.launch_arguments]))
                return True
            if os.path.isfile(location) and os.stat(location).st_mtime >= started:
                refuse(WRITES_INCLUDE, name=os.path.basename(location))
            return False
        if isinstance(entity, Node):
            records.append(node(entity))
        elif isinstance(entity, ExecuteProcess):
            cmd = [perform_substitutions(context, part) for part in entity.process_description.cmd]
            records.append(call(name, cmd=shlex.split(' '.join(cmd)) if entity.shell else cmd))
        elif name == 'TimerAction':
            period = entity.period
            period = period if isinstance(period, (int, float)) else text(period)
            records.append(call(name, period=period, actions=collect(entity.actions)))
        elif isinstance(entity, RegisterEventHandler):
            handler = handler_record(entity.event_handler)
            records.append(handler if 'fail' in handler else call(name, handler))
        elif name == 'GroupAction':
            # Nested, so the converter scopes a pushed namespace to the group (#325).
            records.append(call(name, actions=collect(entity.execute(context) or [])))
        elif name in SCOPE_ACTIONS:
            entity.execute(context)
        elif name in ('SetEnvironmentVariable', 'AppendEnvironmentVariable', 'PrependEnvironmentVariable'):
            records.append(call(name, text(entity.name), text(entity.value)))
            entity.execute(context)
        elif name in ('PushRosNamespace', 'PushROSNamespace'):
            records.append(call(name, text(entity.namespace)))
        elif name in NAME_ONLY_ACTIONS:
            records.append(call(name))
        else:
            return False
        return True

    def walk(entity):
        if isinstance(entity, LaunchDescription):
            for child in entity.entities:
                walk(child)
            return
        if isinstance(entity, DeclareLaunchArgument) and len(files) == 1:
            default = entity.default_value
            arguments.append({
                'name': entity.name,
                'default': None if default is None else ''.join(
                    s.text if isinstance(s, TextSubstitution) else s.describe() for s in default),
                'description': None if entity.description == 'no description given' else entity.description,
            })
        if entity.condition is not None and not entity.condition.evaluate(context):
            return
        if evaluate and not isinstance(entity, DeclareLaunchArgument) and intercept(entity):
            return
        if isinstance(entity, DeclareLaunchArgument):
            if entity.name not in context.launch_configurations and entity.default_value is None:
                refuse(MISSING_ARGUMENT, name=entity.name)
            entity.execute(context)
        elif isinstance(entity, SetEnvironmentVariable):
            entity.execute(context)
            name = perform_substitutions(context, entity.name)
            put(additions, name, os.environ[name])
        elif isinstance(entity, IncludeLaunchDescription):
            try:
                children = entity.execute(context)
            except Refusal:
                raise
            except Exception as error:
                files.append(entity.launch_description_source.location)
                refuse(NOT_READABLE, reason=f'{type(error).__name__}: {error}')
            # launch keeps the included file in the locals afterwards, so $(dirname) does too.
            files.append(context.get_locals_as_dict()['current_launch_file_path'])
            for child in children:
                if isinstance(child, SetLaunchConfiguration):
                    child.execute(context)
                else:
                    walk(child)
            files.pop()
        elif isinstance(entity, OpaqueFunction):
            for child in entity.execute(context) or []:
                walk(child)
        elif isinstance(entity, ExecuteProcess):
            process(entity)
        elif isinstance(entity, RegisterEventHandler):
            handler = entity.event_handler
            if type(handler) is not OnProcessExit:
                refuse(UNSUPPORTED_ACTION, name=type(handler).__name__)
            shutdown(handler.describe()[1], 'OnProcessExit')
            handlers.append(getattr(handler, '_OnActionEventBase__action_matcher', None))
        else:
            refuse(UNSUPPORTED_ACTION, name=type(entity).__name__)

    context.extend_locals({'current_launch_file_path': path, 'current_launch_file_directory': os.path.dirname(path)})
    try:
        description = get_launch_description_from_python_launch_file(path)
        walk(description)
    except Refusal:
        raise
    except Exception as error:
        cause = error
        while cause is not None and type(cause).__name__ != 'PackageNotFoundError':
            cause = cause.__cause__ or cause.__context__
        if cause is not None:
            found = re.match(r"package '([^']+)'", str(cause.args[0]) if cause.args else '')
            refuse(PACKAGE_NOT_FOUND, name=found.group(1) if found else str(cause))
        refuse(NOT_READABLE, reason=f'{type(error).__name__}: {error}')
    files[1:] = []
    declared = [argument['name'] for argument in arguments]
    for name in given:
        if name not in declared:
            refuse(UNDECLARED_ARGUMENT, name=name, declared=', '.join(declared))
    if evaluate:
        return records
    result = {'arguments': arguments, 'environment': additions, 'processes': processes, 'event_handlers': []}
    for target in handlers:
        if target is None:
            result['event_handlers'].append({'on_exit': 'shutdown'})
        elif id(target) in by_action:
            by_action[id(target)]['on_exit'] = 'shutdown'
        elif callable(target) and not hasattr(target, 'process_description'):
            refuse(UNSUPPORTED_ATTRIBUTE, name='target_action', action='OnProcessExit')
    return {key: value for key, value in result.items() if value}


if __name__ == '__main__':
    try:
        evaluate = sys.argv[1] == '--evaluate'
        argv = sys.argv[1 + evaluate:]
        print(json.dumps(describe(os.path.abspath(argv[0]), argv[1:], evaluate)), file=out, flush=True)
    except Refusal as refusal:
        print(refusal, file=out, flush=True)
        sys.exit(1)
