"""Evaluate retained observer samples against expectations frozen before execution."""
from collections import defaultdict
from pathlib import Path
import csv
import json
import math
import statistics
import sys

HERE = Path(__file__).resolve().parent

def analyze(directory, configuration):
    expected = json.loads((HERE/'expectations.json').read_text())
    data = defaultdict(list)
    sample_file = directory/'samples.csv'
    if sample_file.exists():
        for row in csv.reader(sample_file.open()):
            if row:
                data[row[0]].append([float(v) for v in row[1:]])
    checks, observations = {}, {}
    def check(name, value): checks[name] = bool(value)
    def median(values):
        values = [v for v in values if math.isfinite(v)]
        return statistics.median(values) if values else None
    def close(value, target, tolerance):
        return value is not None and abs(value-target) <= tolerance
    streams = ['pose', 'joint', 'contact', 'imu']
    if configuration != 'physics-only': streams += ['scan', 'rgb', 'depth']
    for kind in streams:
        rows = data[kind]
        times = [r[0] for r in rows]
        check(f'{kind}_samples', len(rows) >= expected['minimum_sensor_samples'])
        check(f'{kind}_timestamps', bool(times) and all(math.isfinite(t) for t in times)
              and all(a <= b for a,b in zip(times,times[1:])) and len(set(times)) >= 2)
        duration = max(times)-min(times) if times else 0
        observations[kind] = {'samples': len(rows), 'first_sim_time': min(times) if times else None,
                              'last_sim_time': max(times) if times else None,
                              'observed_sim_hz': (len(set(times))-1)/duration if duration > 0 else None}
    heights = [r[3] for r in data['pose']]
    rest = median([r[3] for r in data['pose'] if r[0] >= 2])
    drop = max(heights)-min(heights) if heights else 0
    gravity_errors = [abs(r[3]-(2-0.5*9.8*r[0]**2)) for r in data['pose'] if 0.1 <= r[0] <= 0.4]
    observations['physics'] = {'observed_drop_m': drop, 'rest_z_m': rest,
                               'freefall_median_position_error_m': median(gravity_errors)}
    check('gravity_drop', drop >= expected['observed_drop_min_m'])
    check('gravity_acceleration', close(median(gravity_errors), 0, 0.04))
    check('resting_contact_height', close(rest, expected['fall_rest_z_m'], expected['fall_rest_tolerance_m']))
    check('contact_payload', any(r[1] > 0 for r in data['contact']))
    joint_positions = [r[1] for r in data['joint'] if math.isfinite(r[1])]
    joint_span = max(joint_positions)-min(joint_positions) if joint_positions else 0
    observations['joint_position_span_rad'] = joint_span
    check('joint_motion', joint_span >= expected['joint_position_span_min_rad'])
    freefall_accels = [math.sqrt(sum(v*v for v in r[1:4])) for r in data['imu'] if 0.1 <= r[0] <= 0.4]
    settled_accel_z = median([r[3] for r in data['imu'] if r[0] >= expected['imu_settled_after_s']])
    observations['imu_response'] = {'freefall_median_accel_norm': median(freefall_accels), 'settled_median_accel_z': settled_accel_z}
    check('imu_finite', bool(data['imu']) and all(math.isfinite(v) for r in data['imu'] for v in r))
    check('imu_freefall', close(median(freefall_accels), 0, expected['imu_freefall_max_abs_accel_m_s2']))
    check('imu_rest', close(settled_accel_z, expected['imu_settled_accel_z_m_s2'], expected['imu_settled_tolerance_m_s2']))
    if configuration != 'physics-only':
        distance = expected['target_front_distance_m'][configuration]
        scan_distance = median([r[2] for r in data['scan']])
        depth_distance = median([r[5] for r in data['depth']])
        check('gpu_lidar_shape', bool(data['scan']) and all(r[1] == expected['lidar_samples'] for r in data['scan']))
        check('gpu_lidar_center_finite', bool(data['scan']) and all(math.isfinite(r[2]) for r in data['scan']))
        check('gpu_lidar_distance', close(scan_distance, distance, expected['distance_tolerance_m']))
        check('depth_shape', bool(data['depth']) and all(r[1:3] == [96,64] for r in data['depth']))
        check('depth_payload', bool(data['depth']) and all(r[3] == 13 and r[4] == 96*64*4 and math.isfinite(r[5]) for r in data['depth']))
        check('depth_distance', close(depth_distance, distance, expected['distance_tolerance_m']))
        check('rgb_shape', bool(data['rgb']) and all(r[1:3] == [96,64] for r in data['rgb']))
        check('rgb_payload', bool(data['rgb']) and all(r[3] == 3 and r[4] == 96*64*3 and all(0 <= v <= 255 for v in r[5:8]) for r in data['rgb']))
        rgb = [median([r[i] for r in data['rgb']]) for i in (5,6,7)]
        check('rgb_known_color', all(v is not None and v >= 0 for v in rgb) and (
              rgb[0]-rgb[2] >= expected['color_channel_margin'] if configuration == 'near-red'
              else rgb[2]-rgb[0] >= expected['color_channel_margin']))
        observations['geometry'] = {'expected_front_m': distance, 'laser_center_m': scan_distance,
                                     'depth_center_m': depth_distance, 'rgb_center_median': rgb}
    report = {'configuration': configuration, 'passed': all(checks.values()), 'checks': checks,
              'observations': observations, 'failed': [key for key,ok in checks.items() if not ok]}
    (directory/'analysis.json').write_text(json.dumps(report, indent=2, allow_nan=False)+'\n')
    return report

if __name__ == '__main__':
    result = analyze(Path(sys.argv[1]), sys.argv[2])
    print(json.dumps(result, indent=2, allow_nan=False))
    raise SystemExit(0 if result['passed'] else 1)
