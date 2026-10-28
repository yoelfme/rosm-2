#!/usr/bin/env python3
"""Verify the additive recorder closure preserves every accepted ROS artifact."""
import argparse
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]


def records(path):
    text = path.read_text()
    if not text.startswith(('version: 6\n', 'version: 7\n')):
        raise ValueError('unsupported native lock schema')
    result = {}
    for block in re.split(r'(?m)^- conda: ', text)[1:]:
        lines = block.splitlines()
        hashes = [line.split(': ', 1)[1] for line in lines if line.startswith('  sha256: ')]
        if len(hashes) != 1 or not re.fullmatch('[0-9a-f]{64}', hashes[0]):
            raise ValueError('missing artifact SHA-256')
        result[lines[0]] = hashes[0]
    if not result:
        raise ValueError('empty lock')
    return result


def verify(prefix=None, lock=None):
    """The prefix must match a lock: the selected runtime's lock when given
    (#189), else the repository's recorder extension lock."""
    base_path = ROOT/'runtime-inputs/ros/pixi.lock'
    extended_path = ROOT/'runtime-inputs/ros-recorder/pixi.lock'
    base, extended = records(base_path), records(extended_path)
    if any(extended.get(url) != sha for url, sha in base.items()):
        raise ValueError('recorder extension replaced or removed an accepted ROS artifact')
    lock_path = lock or extended_path
    expected = records(lock_path) if lock else extended
    if prefix:
        installed = [json.loads(p.read_text()) for p in (prefix/'conda-meta').glob('*.json')]
        actual = {p['url']: p['sha256'] for p in installed}
        if actual != expected or len(actual) != len(installed):
            raise ValueError('selected recorder prefix does not match the selected runtime lock')
    return {'base_artifacts': len(base), 'added_artifacts': len(extended)-len(base),
            'base_lock_sha256': hashlib.sha256(base_path.read_bytes()).hexdigest(),
            'runtime_lock_sha256': hashlib.sha256(lock_path.read_bytes()).hexdigest(),
            'installed_verified': prefix is not None}


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--prefix', type=Path)
    parser.add_argument('--lock', type=Path, help='the lock the prefix must match; default the recorder extension lock')
    arguments = parser.parse_args()
    print(json.dumps(verify(arguments.prefix, arguments.lock), indent=2))
