#!/usr/bin/env python3
"""The description worker reads a Python launch file into a launch description (#128).

It runs the worker the way the workspace runs it: the program worker activates
a runtime prefix from a context file and runs workers/launch_description.py. The
prefix is the stub launch package under the fixtures, for the system python3, or
the real workspace environment named by ROSM_NATIVE_PREFIX.
"""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

root = Path(__file__).resolve().parents[1]
fixtures = root / 'crates/rosm-workspace/tests/fixtures/launch'
native = os.environ.get('ROSM_NATIVE_PREFIX')
prefix = Path(native) if native else fixtures / 'stub-prefix'
python = str(prefix / 'bin/python') if native else sys.executable


def describe(file, *pairs):
    """The worker's exit status and its stdout: the description, or the refusal.
    A failed assertion shows its stderr."""
    with tempfile.TemporaryDirectory() as directory:
        context = Path(directory) / 'context.json'
        context.write_text(json.dumps({'selection': {'runtime_prefix': str(prefix), 'overlays': []},
                                       'effective': {'runtime_artifacts': {}, 'overlays': []}}))
        result = subprocess.run(
            [python, '-I', '-B', '-u', str(root / 'workers/workspace_program.py'), str(context),
             str(root / 'workers/launch_description.py'), str(fixtures / file), *pairs],
            env={'AMENT_PREFIX_PATH': str(fixtures / 'prefix'), 'TMPDIR': directory},
            stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60)
        describe.leftovers = list(Path(directory).glob('launch_params_*'))
    describe.stderr = result.stderr
    return result.returncode, result.stdout


class DescriptionWorker(unittest.TestCase):
    def assertRefused(self, outcome, message):
        self.assertEqual(outcome, (1, message + '\n'), describe.stderr)

    def test_the_seven_actions_yield_the_expected_description(self):
        status, output = describe('talker.launch.py')
        self.assertEqual(status, 0, describe.stderr)
        self.assertEqual(describe.leftovers, [], 'reading writes no temporary file')
        talker = f'{fixtures}/prefix/lib/demo/talker'
        self.assertEqual(json.loads(output), {
            'arguments': [
                {'name': 'robot', 'default': 'turtle', 'description': 'Robot name'},
                {'name': 'use_gui', 'default': 'true', 'description': None},
            ],
            'environment': [['ROBOT', 'turtle']],
            'processes': [
                {'name': 'talker-1',
                 'argv': [talker, '--verbose', '--ros-args', '-r', '__node:=turtle_talker', '-r', '__ns:=/sim',
                          '-p', 'gain:=2', '-p', 'mode.fast:=true', '--params-file', f'{fixtures}/params.yaml', '-r', 'chatter:=turtle/chatter'],
                 'environment': [['ROBOT', 'turtle'], ['NODE_ONLY', '1']],
                 'node': '/sim/turtle_talker'},
                {'name': 'sleeper-2', 'argv': ['sleep', '5'], 'cwd': str(fixtures),
                 'environment': [['ROBOT', 'turtle']], 'on_exit': 'shutdown'},
                {'name': 'echo-3', 'argv': ['echo', 'rate', '10'], 'environment': [['ROBOT', 'turtle']]},
            ],
        })

    def test_a_timer_action_is_refused_naming_the_class_and_the_file(self):
        self.assertRefused(describe('timer.launch.py'),
                           f'launch action TimerAction is not executed by this increment: {fixtures}/timer.launch.py')

    def test_a_required_argument_without_a_value_is_refused_naming_it(self):
        self.assertRefused(describe('bridge.launch.py'),
                           f'launch argument world has no value: {fixtures}/bridge.launch.py')

    def test_an_undeclared_argument_is_refused_listing_the_declared_names(self):
        self.assertRefused(describe('bridge.launch.py', 'world:=empty', 'wrold:=empty'),
                           'launch argument wrold is not declared; the declared arguments are world, gui: '
                           f'{fixtures}/bridge.launch.py')

    def test_an_include_that_fails_is_refused_with_the_file_and_the_python_error(self):
        missing = f'{fixtures}/missing.launch.py'
        status, output = describe('broken_include.launch.py')
        self.assertEqual(status, 1, describe.stderr)
        self.assertTrue(output.startswith('launch file not readable: FileNotFoundError: '), output)
        self.assertTrue(output.endswith(f': {missing}\n'), output)


if __name__ == '__main__':
    unittest.main()
