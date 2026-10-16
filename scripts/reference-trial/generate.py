#!/usr/bin/env python3
"""Expand the versioned generic freefall source into fully local SDF."""
import argparse
import json
from pathlib import Path
import xml.etree.ElementTree as ET


def generate(profile, destination):
    root = ET.Element('sdf', version='1.10')
    world = ET.SubElement(root, 'world', name='reference_freefall')
    def tag(parent, name, value):
        ET.SubElement(parent, name).text = str(value)
    tag(world, 'gravity', ' '.join(map(str, profile['gravity_world_m_s2'])))
    physics = ET.SubElement(world, 'physics', name='declared_dart', type='dart')
    for name, key in [('max_step_size', 'step_s'), ('real_time_factor', 'real_time_factor'), ('max_contacts', 'max_contacts')]:
        tag(physics, name, profile['physics'][key])
    tag(physics, 'real_time_update_rate', 1000)
    dart = ET.SubElement(physics, 'dart')
    tag(dart, 'collision_detector', profile['physics']['collision_detector'])
    tag(ET.SubElement(dart, 'solver'), 'solver_type', profile['physics']['solver'])
    plugin = ET.SubElement(world, 'plugin', filename='gz-sim-physics-system', name='gz::sim::systems::Physics')
    tag(plugin, 'engine', profile['physics']['engine'])
    plugin = ET.SubElement(world, 'plugin', filename='/evidence/observer.so', name='rosm::ReferenceObserver')
    tag(plugin, 'model_name', 'freefall_cube')
    tag(plugin, 'output_path', '/evidence/raw.jsonl')
    tag(plugin, 'effective_path', '/evidence/effective.json')
    tag(plugin, 'maps_path', '/evidence/loaded-maps.txt')
    for name, position, size, mass in [('ground', '0 0 0 0 0 0', None, None),
                                     ('freefall_cube', ' '.join(map(str, profile['cube']['center_world_m'])) + ' 0 0 0', profile['cube']['side_m'], profile['cube']['mass_kg'])]:
        model = ET.SubElement(world, 'model', name=name)
        tag(model, 'static', str(mass is None).lower())
        tag(model, 'pose', position)
        tag(model, 'self_collide', 'false')
        link = ET.SubElement(model, 'link', name='body')
        tag(link, 'gravity', 'true')
        tag(link, 'kinematic', 'false')
        if mass is not None:
            inertial = ET.SubElement(link, 'inertial')
            tag(inertial, 'pose', '0 0 0 0 0 0')
            tag(inertial, 'mass', mass)
            inertia = ET.SubElement(inertial, 'inertia')
            for axis in ['ixx', 'iyy', 'izz']: tag(inertia, axis, mass * size * size / 6)
            for axis in ['ixy', 'ixz', 'iyz']: tag(inertia, axis, 0)
            decay = ET.SubElement(link, 'velocity_decay')
            tag(decay, 'linear', 0)
            tag(decay, 'angular', 0)
        collision = ET.SubElement(link, 'collision', name='collision')
        tag(collision, 'max_contacts', profile['physics']['max_contacts'])
        geometry = ET.SubElement(collision, 'geometry')
        if mass is None:
            plane = ET.SubElement(geometry, 'plane')
            tag(plane, 'normal', '0 0 1')
            tag(plane, 'size', '20 20')
        else: tag(ET.SubElement(geometry, 'box'), 'size', f'{size} {size} {size}')
        surface = ET.SubElement(collision, 'surface')
        ode = ET.SubElement(ET.SubElement(surface, 'friction'), 'ode')
        for key in ['mu', 'mu2', 'slip1', 'slip2']: tag(ode, key, profile['contact'][key])
        tag(ode, 'fdir1', '1 0 0')
        tag(ET.SubElement(surface, 'bounce'), 'restitution_coefficient', profile['contact']['restitution'])
        tag(ET.SubElement(surface, 'contact'), 'collide_bitmask', profile['contact']['collide_bitmask'])
    ET.indent(root)
    ET.ElementTree(root).write(destination, encoding='utf-8', xml_declaration=True)

if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('profile', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    generate(json.loads(args.profile.read_text()), args.output)
