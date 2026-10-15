#!/usr/bin/env python3
"""Read live Gazebo components, including the actual physics solver and detector."""
import argparse
import gzip
import json
from pathlib import Path
import subprocess

from google.protobuf.text_format import Parse
from google.protobuf.json_format import MessageToDict
from gz.msgs10.serialized_map_pb2 import SerializedStepMap


def component_id(name):
    # Installed gz-common5 Util.hh and gz-sim8 components/Factory.hh use FNV-1a.
    value = 0xcbf29ce484222325
    for byte in ('gz_sim_components.' + name).encode():
        value = ((value ^ byte) * 0x100000001b3) & ((1 << 64) - 1)
    return value


def inspect(world, output):
    response = subprocess.run(['gz', 'service', '-s', f'/world/{world}/state',
        '--reqtype', 'gz.msgs.Empty', '--reptype', 'gz.msgs.SerializedStepMap',
        '--timeout', '5000', '--req', ''], capture_output=True, text=True,
        timeout=10, check=True)
    message = Parse(response.stdout, SerializedStepMap())
    with gzip.open(output / 'runtime-state.pbtxt.gz', 'wt') as target:
        target.write(response.stdout)
    world_components = {c.type:c for c in message.state.entities[1].components.values()}
    # Reset can remove runtime-derived components, including after resuming.
    # Preserve absence instead of copying pre-reset values into a new run.
    actual = {name: world_components[component_id(name)].component.decode()
              if component_id(name) in world_components else None
              for name in ('PhysicsEnginePlugin', 'PhysicsSolver', 'PhysicsCollisionDetector')}
    actual['stats'] = MessageToDict(message.stats, preserving_proto_field_name=True)
    (output / 'physics-runtime.json').write_text(json.dumps(actual, indent=2) + '\n')
    return actual


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('world')
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    print(json.dumps(inspect(args.world, args.output), indent=2))
