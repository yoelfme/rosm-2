#!/usr/bin/env python3
"""Versioned description-only correction; never changes simulator source assets."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import xml.etree.ElementTree as ET

PROFILE = 'burger-measurement-frames-v1'
IMU_FRAME = 'turtlebot3_burger/imu_link/tb3_imu'
EXPECTED = {'imu_link': [0., 0., 0.], 'base_scan': [-.032, 0., .171],
            IMU_FRAME: [0., 0., 0.]}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def prepare(source, target):
    target.mkdir(parents=True, exist_ok=False)
    manifest = json.loads((source / 'assets.json').read_text())
    # Validate every original input against the preserved image's manifest.
    for relative, expected in manifest['sha256'].items():
        assert digest(source / relative) == expected, relative
    (target / 'sources').symlink_to(source / 'sources', target_is_directory=True)
    shutil.copytree(source / 'worlds', target / 'worlds')
    for name in ('burger.source.urdf', 'burger.urdf', 'assets.json'):
        shutil.copyfile(source / name, target / ('vendor-' + name))
    shutil.copyfile(source / 'burger.source.urdf', target / 'burger.source.urdf')
    robot = ET.parse(source / 'burger.urdf')
    for name, old, new in [('imu_joint', '-0.032 0 0.068', '0 0 0'),
                          ('scan_joint', '-0.032 0 0.172', '-0.032 0 0.171')]:
        origin = robot.find(f"./joint[@name='{name}']/origin")
        assert origin is not None and origin.attrib == {'rpy': '0 0 0', 'xyz': old}
        origin.set('xyz', new)
    # Keep the upstream IMU header intact, with an accurate zero-offset alias.
    # Only robot_state_publisher consumes this description; Gazebo uses the
    # byte-identical source SDF, not this URDF.
    assert robot.find(f"./link[@name='{IMU_FRAME}']") is None
    ET.SubElement(robot.getroot(), 'link', name=IMU_FRAME)
    joint = ET.SubElement(robot.getroot(), 'joint', name='imu_measurement_frame', type='fixed')
    ET.SubElement(joint, 'parent', link='imu_link')
    ET.SubElement(joint, 'child', link=IMU_FRAME)
    ET.SubElement(joint, 'origin', xyz='0 0 0', rpy='0 0 0')
    ET.indent(robot)
    robot.write(target / 'burger.urdf', encoding='unicode', xml_declaration=True)
    manifest['sha256']['burger.urdf'] = digest(target / 'burger.urdf')
    manifest['description_adaptation'] = PROFILE
    manifest['profile'] = PROFILE
    (target / 'assets.json').write_text(json.dumps(manifest, indent=2) + '\n')
    profile = {'id': PROFILE, 'upstream_assets_verified': len(manifest['sha256']),
               'base_assets_sha256': digest(source / 'assets.json'),
               'vendor_description_sha256': digest(source / 'burger.urdf'),
               'corrected_description_sha256': digest(target / 'burger.urdf'),
               'imu_header': IMU_FRAME, 'sensor_origins_relative_to_base_link_m': EXPECTED,
               'simulator_assets_changed': False,
               'changes': ['imu_joint origin xyz to 0 0 0',
                           'scan_joint origin xyz to -0.032 0 0.171',
                           'fixed identity alias imu_link to ' + IMU_FRAME]}
    (target / 'profile.json').write_text(json.dumps(profile, indent=2) + '\n')
    return profile


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('target', type=Path)
    parser.add_argument('--source', type=Path, default=Path('/reference'))
    args = parser.parse_args()
    print(json.dumps(prepare(args.source, args.target), indent=2))
