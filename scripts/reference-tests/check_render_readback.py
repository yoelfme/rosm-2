#!/usr/bin/env python3
"""Characterize the public P1/resource render JSON contract, not scientific fidelity.

The names and stages are grounded in the immutable #45 P1 deterministic and
resource-relative observations. Runtime texture names, GL ids and callback counts
are retained verbatim and are not compared as reproducible numeric outputs.
"""
import argparse
from collections import defaultdict
import json
from pathlib import Path

COMMON = {'width', 'height', 'pixel_format', 'resident'}
ACTUAL = {'actual_color_samples', 'actual_coverage_samples'}
CAMERA = {'name', 'width', 'height', 'camera_requested_aa', 'final_texture_gl_id', 'ogre_camera_name'}
CALLBACK = {'camera', 'viewport_present', 'target_present', 'sample', 'texture_name', 'texture_requested_color_samples'}
INVENTORY = {'resource_name', 'resource_alias', 'texture_name', 'texture_requested_color_samples', 'texture_requested_coverage_samples'}
INVENTORY_ACTUAL = {'actual_max_samples', 'actual_msaa_pattern', 'gl_id'}
SCOPE = 'construction-read-only-native-target-observation; configured source and parser fields separately bound'
SNAPSHOTS = 'target-readback-2.json, target-readback-4.json, target-readback-8.json; resident inventories distinct from camera ownership'


def require(value, reason):
    if not value:
        raise ValueError(reason)


def integer(value):
    return type(value) is int and value >= 0


def texture(row, role):
    name, requested = ('name', 'requested_color_samples') if role == 'viewport' else ('texture_name', 'texture_requested_color_samples')
    extra = {'name', 'requested_color_samples'} if role == 'viewport' else CALLBACK if role == 'callback' else INVENTORY
    require(type(row.get('resident')) is bool, role+': resident unavailable')
    actual = ACTUAL | (INVENTORY_ACTUAL if role == 'inventory' else set()) if row['resident'] else set()
    require(set(row) == COMMON | extra | actual, role+': field inventory differs')
    require(isinstance(row[name], str) and bool(row[name]), role+': texture name unavailable')
    require(integer(row[requested]), role+': requested samples unavailable')
    for key in ('width', 'height'):
        require(integer(row[key]) and row[key] > 0, role+': dimensions unavailable')
    require(isinstance(row['pixel_format'], str) and bool(row['pixel_format']), role+': format unavailable')
    for key in actual:
        require(integer(row[key]), role+': actual field unavailable: '+key)
    if row['resident']:
        require(row['actual_color_samples'] >= 1, role+': actual color samples unavailable')
    if role == 'inventory':
        require(integer(row['texture_requested_coverage_samples']), 'inventory: requested coverage unavailable')
        require(all(isinstance(row[k], str) for k in ('resource_name', 'resource_alias')), 'inventory: resource identity unavailable')


def check(root, family):
    load = lambda name: json.loads((root/name).read_text())
    expected = {'sensor_rig::camera_body::rgb': 4, 'sensor_rig::camera_body::depth': 2} if family == 'perception' else {'camera_obj::body::camera': 4, 'camera_stl::body::camera': 4}
    frames = [load('render-cameras.json')] + [load(f'target-readback-{n}.json') for n in (2, 4, 8)]
    viewport_count = 0
    nonresident = 0
    for position, frame in enumerate(frames):
        keys = {'backend_fsaa_choices', 'cameras', 'post_render_callback', 'scope', 'textures' if position else 'texture_inventory_snapshots'}
        require(set(frame) == keys and frame['scope'] == SCOPE, 'render frame fields/stage differ')
        require(frame['backend_fsaa_choices'] == [1, 2, 4], 'backend sample choices differ')
        require(integer(frame['post_render_callback']) and frame['post_render_callback'] > 0, 'callback observation unavailable')
        if position:
            require(frame['post_render_callback'] == (2, 4, 8)[position-1], 'inventory stage differs')
            require(bool(frame['textures']), 'texture inventory unavailable')
            for row in frame['textures']:
                texture(row, 'inventory')
                nonresident += not row['resident']
        else:
            require(frame['texture_inventory_snapshots'] == SNAPSHOTS, 'inventory stage declaration differs')
        require(len(frame['cameras']) == len(expected) and {r['name'] for r in frame['cameras']} == set(expected), 'camera ownership differs')
        for camera in frame['cameras']:
            require(set(camera) == CAMERA | ({'last_scene_viewport_target'} if 'last_scene_viewport_target' in camera else set()), 'camera fields differ')
            require(camera['ogre_camera_name'] == camera['name'], 'native camera ownership differs')
            require((camera['width'], camera['height'], camera['camera_requested_aa']) == (640, 480, expected[camera['name']]), 'camera dimensions/request differ')
            require(integer(camera['final_texture_gl_id']), 'camera output id unavailable')
            if 'last_scene_viewport_target' in camera:
                texture(camera['last_scene_viewport_target'], 'viewport')
                viewport_count += 1
    rows = [json.loads(line) for line in (root/'camera-targets.jsonl').read_text().splitlines()]
    require(bool(rows), 'camera callback targets unavailable')
    samples = defaultdict(list)
    passes = defaultdict(set)
    for row in rows:
        texture(row, 'callback')
        require(row['camera'] in expected, 'callback camera ownership differs')
        require(row['viewport_present'] is True and row['target_present'] is True and row['resident'] is True, 'camera callback target unavailable')
        require((row['width'], row['height']) == (640, 480), 'callback dimensions differ')
        require(integer(row['sample']) and 1 <= row['sample'] <= 8, 'bounded callback sample differs')
        samples[(row['camera'], row['texture_name'])].append(row['sample'])
        passes[row['camera']].add((row['pixel_format'], row['texture_requested_color_samples'], row['actual_color_samples'], row['actual_coverage_samples']))
    for sequence in samples.values():
        require(sequence == list(range(1, len(sequence)+1)), 'callback ordering differs')
    for name in expected:
        required = {('PFG_D32_FLOAT', 1, 1, 0)} if name.endswith('::depth') else {('PFG_RGBA8_UNORM_SRGB', 4, 4, 0), ('PFG_RGBA8_UNORM_SRGB', 1, 1, 0)}
        require(passes[name] == required, 'camera scene/resolved stages differ: '+name)
    if family == 'perception':
        require(any(t['pixel_format'] == 'PFG_RGBA32_UINT' and t['resident'] and t['actual_color_samples'] == 1 and (t['width'], t['height']) == (640, 480) for frame in frames[1:] for t in frame['textures']), 'separate packed-depth inventory unavailable')
    return {'output_contract': 'preserved', 'family': family,
            'camera_passes': {name: sorted(passes[name]) for name in sorted(expected)},
            'last_viewport_observations': viewport_count, 'nonresident_inventory_observations': nonresident,
            'callback_records': len(rows), 'texture_inventory_records': sum(len(f['textures']) for f in frames[1:]),
            'scope': 'P1/resource-relative output characterization; absent native paths remain unexercised; no fidelity or performance claim'}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('capture', type=Path)
    parser.add_argument('--family', choices=['perception', 'resource'], required=True)
    args = parser.parse_args()
    try:
        print(json.dumps(check(args.capture, args.family), indent=2))
    except (ValueError, KeyError, TypeError, OSError) as error:
        print(json.dumps({'output_contract': 'invalid', 'error': str(error)}))
        raise SystemExit(1)
