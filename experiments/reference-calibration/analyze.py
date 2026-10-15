#!/usr/bin/env python3
"""Reference-only calibration summaries; no candidate or equivalence acceptance.

Analysis units are independent seeds within a condition. Sensor samples stay
within their run. Repeated seeds describe reproducibility, never additional n.
"""

import argparse
import bisect
from collections import Counter, defaultdict
import gzip
import hashlib
import json
import math
import os
from pathlib import Path
import random
import statistics


def read_jsonl(path):
    opener = gzip.open if path.suffix == '.gz' else open
    with opener(path, 'rt') as stream:
        for line in stream:
            if line.strip():
                yield json.loads(line)


def stamp_ns(stamp):
    return int(stamp.get('sec', 0)) * 1_000_000_000 + int(stamp.get('nanosec', stamp.get('nsec', 0)))


def message_ns(topic, message):
    if topic == '/clock':
        return stamp_ns(message['clock'])
    if 'header' in message and 'stamp' in message['header']:
        return stamp_ns(message['header']['stamp'])
    return None


def finite(value):
    return isinstance(value, (float, int)) and not isinstance(value, bool) and math.isfinite(value)


def quantile(values, probability):
    values = sorted(values)
    if not values:
        return None
    position = (len(values) - 1) * probability
    low = int(position)
    return values[low] + (values[min(low + 1, len(values) - 1)] - values[low]) * (position - low)


def stats(values):
    values = [float(value) for value in values if finite(value)]
    if not values:
        return None
    return dict(n=len(values), mean=statistics.mean(values), minimum=min(values), maximum=max(values),
                sample_stddev=statistics.stdev(values) if len(values) > 1 else None,
                p05=quantile(values, .05), median=quantile(values, .5), p95=quantile(values, .95),
                rms=math.sqrt(statistics.mean(value * value for value in values)))


def lag1(values):
    if len(values) < 3:
        return None
    left, right = values[:-1], values[1:]
    left_mean, right_mean = statistics.mean(left), statistics.mean(right)
    numerator = sum((a-left_mean)*(b-right_mean) for a, b in zip(left, right))
    denominator = math.sqrt(sum((a-left_mean)**2 for a in left) * sum((b-right_mean)**2 for b in right))
    return numerator / denominator if denominator else None


def vector(value):
    if isinstance(value, dict):
        return [float(value.get(axis, 0)) for axis in ('x', 'y', 'z')]
    return [float(v) for v in value]


def norm(value):
    return math.sqrt(sum(v*v for v in value))


def valid_vector(value, length=3):
    return isinstance(value, (tuple, list)) and len(value) == length and all(finite(item) for item in value)


def sub(left, right):
    return [a-b for a, b in zip(left, right)]


def rotate(quaternion, value, inverse=False):
    """Quaternion is world-from-local, ordered x,y,z,w; inverse maps to local."""
    if isinstance(quaternion, dict):
        quaternion = [quaternion.get(axis, 0) for axis in ('x', 'y', 'z', 'w')]
    length = math.sqrt(sum(v*v for v in quaternion))
    if length == 0:
        raise ValueError('Zero quaternion in measured truth')
    x, y, z, w = [v / length for v in quaternion]
    if inverse:
        x, y, z = -x, -y, -z
    vx, vy, vz = value
    tx, ty, tz = 2*(y*vz-z*vy), 2*(z*vx-x*vz), 2*(x*vy-y*vx)
    return [vx + w*tx + y*tz-z*ty, vy+w*ty+z*tx-x*tz, vz+w*tz+x*ty-y*tx]


def yaw(quaternion):
    if isinstance(quaternion, dict):
        quaternion = [quaternion.get(axis, 0) for axis in ('x', 'y', 'z', 'w')]
    x, y, z, w = quaternion
    return math.atan2(2*(w*z+x*y), 1-2*(y*y+z*z))


def wrapped(angle):
    return math.atan2(math.sin(angle), math.cos(angle))


def cadence(rows, topic):
    stamps = [message_ns(topic, row['message']) for row in rows]
    stamps = [value for value in stamps if value is not None]
    unique = sorted(set(stamps))
    differences = [(b-a)/1e9 for a, b in zip(unique, unique[1:])]
    return dict(messages=len(stamps), distinct_stamps=len(unique),
                repeated_stamps=len(stamps)-len(unique),
                arrival_order_regressions=sum(b<a for a, b in zip(stamps, stamps[1:])),
                first_ns=unique[0] if unique else None, last_ns=unique[-1] if unique else None,
                unique_stamp_hz=(len(unique)-1)*1e9/(unique[-1]-unique[0]) if differences else None,
                dt_seconds=stats(differences))


def ray_box(origin, direction, lower, upper):
    """First forward hit of a ray on a closed axis-aligned box, metres."""
    near, far = -math.inf, math.inf
    for o, d, lo, hi in zip(origin, direction, lower, upper):
        if abs(d) < 1e-14:
            if o < lo or o > hi:
                return None
            continue
        a, b = (lo-o)/d, (hi-o)/d
        near, far = max(near, min(a, b)), min(far, max(a, b))
    if far < max(near, 0):
        return None
    return near if near >= 0 else far


def ray_ground(origin, direction, ground):
    if abs(direction[2]) < 1e-14:
        return None
    distance = (ground['z_m']-origin[2])/direction[2]
    if distance < 0:
        return None
    hit = [origin[i]+distance*direction[i] for i in range(2)]
    if all(ground['min_xy_m'][i] <= hit[i] <= ground['max_xy_m'][i] for i in range(2)):
        return distance
    return None


def range_class(value):
    if finite(value):
        return 'finite'
    if value == 'Infinity' or value == math.inf:
        return 'positive_infinity'
    if value == '-Infinity' or value == -math.inf:
        return 'negative_infinity'
    if value == 'NaN' or isinstance(value, float) and math.isnan(value):
        return 'nan'
    return 'invalid_encoding'


def body_pose(body):
    if not body or not body.get('pose'):
        return None
    pose = body['pose']
    if not valid_vector(pose.get('position_m')) or not valid_vector(pose.get('quaternion_wxyz'), 4):
        return None
    w, x, y, z = pose['quaternion_wxyz']
    return pose['position_m'], [x, y, z, w]


def window_contains(t, window):
    return t is not None and window['start_ns'] <= t < window['end_ns']


def grid_count(window, period):
    """Count exact regular-grid stamps in a half-open non-startup window."""
    return max(0, (window['end_ns']-1)//period - (window['start_ns']+period-1)//period + 1)


def contact_role(a, b):
    names = [item.get('scoped_name', item.get('name', '')) for item in (a, b)]
    robot = ['::turtlebot3_burger::' in '::'+name for name in names]
    if all(robot):
        return 'robot_self'
    if sum(robot) == 1:
        other = names[robot.index(False)]
        return 'robot_ground' if '::ground_plane::' in '::'+other else 'robot_obstacle'
    return 'unclassified'


def load_steps(path, sensor_stamps, window):
    sensors, motion = {}, []
    depth, force, slip, wheel_slip, contact_times = [], [], [], [], []
    step_force, step_max_depth = [], []
    raw_points = duplicate_points = unavailable_force = unavailable_depth = unavailable_slip = 0
    previous_t = None
    step_gaps, unexpected_gaps, steps, pairs = Counter(), Counter(), 0, Counter()
    contact_reporting_failures, observed_gravity = 0, set()
    contact_recording_steps, contact_disabled_steps, sample_periods = 0, 0, set()
    by_pair, by_role = {}, {}
    command_transitions, last_wheel_command, pre_window_command = [], None, None
    for row in read_jsonl(path):
        t = row['sim_ns']
        if t < window['start_ns'] and not row.get('paused'):
            joints = row.get('joints', {})
            pre_window_command = dict(sim_ns=t, **{side: joints.get('wheel_'+side+'_joint', {}).get('velocity_command_rad_s')
                                                  for side in ('left', 'right')})
        if not window_contains(t, window) or row.get('paused'):
            continue
        if steps == 0 and pre_window_command is not None:
            command_transitions.append(pre_window_command)
            last_wheel_command = {side: pre_window_command[side] for side in ('left', 'right')}
        steps += 1
        joints = row.get('joints', {})
        wheel_command = {side: joints.get('wheel_'+side+'_joint', {}).get('velocity_command_rad_s')
                         for side in ('left', 'right')}
        if wheel_command != last_wheel_command:
            command_transitions.append(dict(sim_ns=t, **wheel_command))
            last_wheel_command = wheel_command
        sample_periods.add(row.get('sample_period_ns', 1_000_000))
        availability = row.get('contact_availability', {})
        if row.get('record_contacts', True):
            contact_recording_steps += 1
            monitored = availability.get('monitored_robot_collisions', 0)
            if not monitored or availability.get('freshly_requested_collisions') != monitored:
                contact_reporting_failures += 1
        else:
            contact_disabled_steps += 1
        if row.get('gravity_world_m_s2') is not None:
            observed_gravity.add(tuple(row['gravity_world_m_s2']))
        if previous_t is not None:
            gap = t-previous_t
            step_gaps[gap] += 1
            period = row.get('sample_period_ns', 1_000_000)
            if gap != period and not (previous_t == 1_000_000 and t == period):
                unexpected_gaps[gap] += 1
        previous_t = t
        if t in sensor_stamps:
            sensors[t] = {name: row.get(name) for name in ('imu', 'lidar', 'gravity_world_m_s2')}
        base = row.get('links', {}).get('base_link')
        pose = body_pose(base) or body_pose(row.get('model'))
        if pose:
            motion.append(dict(t=t, p=pose[0], q=pose[1],
                               v=base.get('linear_velocity_world_m_s') if base else None,
                               w=base.get('angular_velocity_world_rad_s') if base else None))
        seen, total_force, max_depth, contact_present = set(), 0., None, False
        for contact in row.get('contacts') or []:
            a, b = contact['collision1'], contact['collision2']
            identity = tuple(sorted((a['entity'], b['entity'])))
            pair_name = '|'.join(sorted((a.get('scoped_name', a.get('name', str(a['entity']))),
                                        b.get('scoped_name', b.get('name', str(b['entity']))))))
            pair_key = f'{identity[0]}:{identity[1]}'
            role_name = contact_role(a, b)
            for point in contact.get('points', []):
                raw_points += 1
                # Physics copies each contact to both colliders. Do not count it twice.
                key = (identity, tuple(point.get('position_world_m') or []), point.get('depth_m'))
                if key in seen:
                    duplicate_points += 1
                    continue
                seen.add(key)
                pairs[pair_name] += 1
                pair = by_pair.setdefault(pair_key, dict(names=pair_name, first_ns=t, last_ns=t,
                                                         depth=[], force=[], slip=[], points=0))
                pair['last_ns'] = t
                pair['points'] += 1
                role = by_role.setdefault(role_name, dict(first_ns=t, last_ns=t, depth=[], force=[], slip=[], points=0))
                role['last_ns'] = t
                role['points'] += 1
                contact_present = True
                d = point.get('depth_m')
                if finite(d):
                    depth.append(d)
                    pair['depth'].append(d)
                    role['depth'].append(d)
                    max_depth = d if max_depth is None else max(max_depth, d)
                else:
                    unavailable_depth += 1
                f = point.get('force_world_raw_n')
                if valid_vector(f):
                    magnitude = norm(f)
                    force.append(magnitude)
                    pair['force'].append(magnitude)
                    role['force'].append(magnitude)
                    total_force += magnitude
                else:
                    unavailable_force += 1
                s = point.get('relative_tangential_speed_m_s')
                if finite(s):
                    slip.append(s)
                    pair['slip'].append(s)
                    role['slip'].append(s)
                    if 'wheel' in pair_name:
                        wheel_slip.append(s)
                else:
                    unavailable_slip += 1
        if contact_present:
            contact_times.append(t)
            step_force.append(total_force)
            if max_depth is not None:
                step_max_depth.append(max_depth)
    return dict(sensors=sensors, motion=motion, steps=steps,
                wheel_command_transitions=command_transitions,
                observed_gravity_world_m_s2=[list(value) for value in sorted(observed_gravity)],
                declared_sample_period_ns=sorted(sample_periods),
                step_gap_ns_counts={str(k): v for k, v in sorted(step_gaps.items())},
                unexpected_step_gap_ns_counts={str(k): v for k, v in sorted(unexpected_gaps.items())},
                contacts=dict(recording_steps=contact_recording_steps, deliberately_unrecorded_steps=contact_disabled_steps,
                              observation='Observed contact reporting' if contact_recording_steps else 'Intentionally unrecorded; no contact absence claim',
                              raw_points=raw_points if contact_recording_steps else None,
                              duplicate_points_removed=duplicate_points if contact_recording_steps else None,
                              steps_without_verified_fresh_contact_reporting=contact_reporting_failures,
                              distinct_points=raw_points-duplicate_points if contact_recording_steps else None,
                              collision_pair_point_counts=dict(sorted(pairs.items())),
                              by_collision_entity_pair={key: dict(names=value['names'],
                                  first_ns=value['first_ns'], last_ns=value['last_ns'], points=value['points'],
                                  depth_m=stats(value['depth']), force_magnitude_n=stats(value['force']),
                                  relative_tangential_speed_m_s=stats(value['slip'])) for key, value in by_pair.items()},
                              by_contact_role={key: dict(first_ns=value['first_ns'], last_ns=value['last_ns'],
                                  points=value['points'], depth_m=stats(value['depth']),
                                  force_magnitude_n=stats(value['force']),
                                  relative_tangential_speed_m_s=stats(value['slip'])) for key, value in by_role.items()},
                              steps_with_contacts=len(contact_times) if contact_recording_steps else None,
                              first_contact_ns=contact_times[0] if contact_times else None,
                              last_contact_ns=contact_times[-1] if contact_times else None,
                              depth_m=stats(depth), max_depth_per_contact_step_m=stats(step_max_depth),
                              raw_force_magnitude_n=stats(force),
                              sum_raw_force_magnitudes_per_contact_step_n=stats(step_force),
                              relative_tangential_speed_m_s=stats(slip),
                              wheel_relative_tangential_speed_m_s=stats(wheel_slip),
                              unavailable_force_points=unavailable_force,
                              unavailable_depth_points=unavailable_depth,
                              unavailable_slip_points=unavailable_slip,
                              signed_force_and_impulse='unavailable: raw contact body assignment/sign is ambiguous; no invented robot wrench or impulse'))


def lidar_summary(scans, truth, manifest):
    counts, class_by_truth = Counter(), defaultdict(Counter)
    errors, per_ray, ray_values = [], defaultdict(list), defaultdict(list)
    ray_classes, ray_endpoints, ray_geometry = defaultdict(Counter), defaultdict(Counter), defaultdict(Counter)
    ray_expected, ray_threshold = defaultdict(list), defaultdict(Counter)
    edge_counts, face_edge_counts, occlusion_counts, boundary_counts = Counter(), Counter(), Counter(), Counter()
    errors_by_edge = defaultdict(list)
    errors_by_face_edge = defaultdict(list)
    truth_classes = Counter()
    boxes = manifest.get('expected', {}).get('boxes')
    ground = manifest.get('expected', {}).get('ground_plane')
    lidar_config = manifest.get('expected', {}).get('lidar', {})
    threshold = lidar_config.get('threshold_m', .5)
    endpoint_counts = Counter()
    selected_indices = sorted(set([0] + lidar_config.get('ray_indices', [0])))
    declared_angles = all(key in lidar_config for key in ('angle_min_rad', 'angle_max_rad', 'samples'))
    matched = missing = 0
    metadata = {}
    for row in scans:
        scan = row['message']
        t = message_ns('/scan', scan)
        body = truth.get(t, {}).get('lidar')
        pose = body_pose(body)
        if pose and boxes is not None:
            matched += 1
        else:
            missing += 1
        metadata = {key: scan[key] for key in ('angle_min', 'angle_max', 'angle_increment', 'range_min', 'range_max', 'time_increment', 'scan_time')}
        metadata['ray_count'] = len(scan['ranges'])
        predictions = []
        inside_box = bool(pose) and any(all(lo < value < hi for lo, value, hi in zip(box['min'], pose[0], box['max'])) for box in (boxes or []))
        for index, reading in enumerate(scan['ranges']):
            reading_class = range_class(reading)
            counts[reading_class] += 1
            ray_classes[index][reading_class] += 1
            if finite(reading):
                endpoint = ('minimum' if reading == scan['range_min'] else
                            'maximum' if reading == scan['range_max'] else 'finite_interior')
                endpoint_counts[endpoint] += 1
                ray_endpoints[index][endpoint] += 1
                ray_values[index].append(reading)
                ray_threshold[index]['finite_below_threshold' if reading < threshold else 'finite_at_or_above_threshold'] += 1
            else:
                ray_threshold[index][reading_class] += 1
            if not pose or boxes is None:
                continue
            angle = scan['angle_min'] + index*scan['angle_increment']
            if declared_angles:
                angle = lidar_config['angle_min_rad'] + index*(lidar_config['angle_max_rad']-lidar_config['angle_min_rad'])/(lidar_config['samples']-1)
            direction = rotate(pose[1], [math.cos(angle), math.sin(angle), 0])
            hits = [(distance, box['name']) for box in boxes
                    if (distance := ray_box(pose[0], direction, box['min'], box['max'])) is not None]
            if ground is not None and (distance := ray_ground(pose[0], direction, ground)) is not None:
                hits.append((distance, 'ground_plane'))
            expected, surface = min(hits) if hits else (None, None)
            surface_face = None
            if surface is not None:
                hit = [pose[0][axis]+expected*direction[axis] for axis in range(3)]
                box = next((box for box in boxes if box['name'] == surface), None)
                faces = tuple((axis, side) for axis in range(3) for side in ('min', 'max')
                              if box and abs(hit[axis]-box[side][axis]) < 1e-8)
                surface_face = (surface, faces if box else ('ground_plane',))
            geometry_class = ('inside_target' if inside_box else 'no_geometry_hit' if expected is None else
                              'below_minimum' if expected < scan['range_min'] else
                              'beyond_maximum' if expected > scan['range_max'] else 'in_range')
            truth_classes[geometry_class] += 1
            ray_geometry[index][geometry_class] += 1
            class_by_truth[geometry_class][reading_class] += 1
            if expected is not None:
                ray_expected[index].append(expected)
            error = None
            if finite(reading) and geometry_class == 'in_range':
                error = reading-expected
                errors.append(error)
                per_ray[index].append(error)
            predictions.append(dict(surface=surface, surface_face=surface_face, geometry_class=geometry_class, error=error))
        if len(predictions) == len(scan['ranges']):
            for index, prediction in enumerate(predictions):
                neighbors = [predictions[(index-1) % len(predictions)], predictions[(index+1) % len(predictions)]]
                edge = any(neighbor['surface'] != prediction['surface'] for neighbor in neighbors)
                face_edge = any(neighbor['surface_face'] != prediction['surface_face'] for neighbor in neighbors)
                occlusion = prediction['surface'] is not None and any(neighbor['surface'] is not None and neighbor['surface'] != prediction['surface'] for neighbor in neighbors)
                boundary = any(neighbor['geometry_class'] != prediction['geometry_class'] for neighbor in neighbors)
                if edge:
                    edge_counts[index] += 1
                if face_edge:
                    face_edge_counts[index] += 1
                if occlusion:
                    occlusion_counts[index] += 1
                if boundary:
                    boundary_counts[index] += 1
                if prediction['error'] is not None:
                    errors_by_edge['silhouette_adjacent' if edge else 'other_rays'].append(prediction['error'])
                    errors_by_face_edge['analytic_face_edge_adjacent' if face_edge else 'nonadjacent_planar_face'].append(prediction['error'])
    selected = {}
    for index in selected_indices:
        classes = ray_classes[index]
        total = sum(classes.values())
        selected[str(index)] = dict(samples=total, return_class_counts=dict(classes),
            return_class_fractions={key: value/total for key, value in classes.items()} if total else {},
            finite_endpoint_counts=dict(ray_endpoints[index]), geometry_class_counts=dict(ray_geometry[index]),
            measured_finite_range_m=stats(ray_values[index]), expected_geometry_range_m=stats(ray_expected[index]),
            finite_in_range_error_m=stats(per_ray[index]), threshold_m=threshold,
            threshold_counts=dict(ray_threshold[index]), silhouette_adjacent_scans=edge_counts[index],
            geometry_class_boundary_adjacent_scans=boundary_counts[index])
    return dict(scans=len(scans), metadata=metadata,
                return_class_counts=dict(counts),
                finite_endpoint_counts=dict(endpoint_counts),
                return_class_fractions={key: value/sum(counts.values()) for key, value in counts.items()} if counts else {},
                exact_step_matched_scans=matched, unavailable_truth_scans=missing,
                geometry_class_counts=dict(truth_classes),
                observed_return_class_by_geometry={key: dict(value) for key, value in class_by_truth.items()},
                finite_in_range_error_m=stats(errors),
                per_ray_error_m={str(key): dict(summary=stats(value), lag1_correlation=lag1(value)) for key, value in per_ray.items()},
                per_ray_return_class_counts={str(key): dict(value) for key, value in ray_classes.items()},
                per_ray_geometry_class_counts={str(key): dict(value) for key, value in ray_geometry.items()},
                selected_rays=selected,
                edge_coverage=dict(silhouette_adjacent_ray_scan_counts={str(key): value for key, value in edge_counts.items()},
                    analytic_face_edge_adjacent_ray_scan_counts={str(key): value for key, value in face_edge_counts.items()},
                    nearest_surface_occlusion_transition_ray_scan_counts={str(key): value for key, value in occlusion_counts.items()},
                    geometry_class_boundary_adjacent_ray_scan_counts={str(key): value for key, value in boundary_counts.items()},
                    finite_in_range_error_m={key: stats(value) for key, value in errors_by_edge.items()},
                    analytic_face_strata_error_m={key: stats(value) for key, value in errors_by_face_edge.items()},
                    definition='A ray is silhouette-adjacent when either neighboring ray has a different nearest declared surface; geometry-class boundaries are tracked separately. This detects sampled edge/occlusion coverage, not every possible sub-ray raster edge or a pure sensor-noise distribution.'),
                front_ray_reading_m=stats(ray_values.get(0, [])),
                front_ray_threshold=dict(threshold_m=threshold, counts=dict(ray_threshold[0]),
                                         purpose='Infrastructure observation only; no student FSM implementation'),
                angle_source='Declared SDF angles' if declared_angles else 'Received float-rounded LaserScan angles',
                geometry_scope='Ray intersections with declared original static boxes and optional finite ground plane; exact measured sensor pose. Robot meshes and other omitted geometry are not silently modeled.')


def imu_summary(rows, truth, manifest):
    gyro, acceleration = [[], [], []], [[], [], []]
    declared_gravity = manifest.get('expected', {}).get('gravity_world_m_s2')
    matched_gyro = matched_accel = 0
    missing = Counter()
    for row in rows:
        message = row['message']
        sample_truth = truth.get(message_ns('/imu', message), {})
        body = sample_truth.get('imu')
        gravity = sample_truth.get('gravity_world_m_s2') or declared_gravity
        pose = body_pose(body)
        if not pose:
            missing['no_exact_step_sensor_pose'] += 1
            continue
        angular = body.get('angular_velocity_world_rad_s')
        if valid_vector(angular):
            expected = rotate(pose[1], angular, inverse=True)
            measured = vector(message['angular_velocity'])
            for axis in range(3):
                gyro[axis].append(measured[axis]-expected[axis])
            matched_gyro += 1
        else:
            missing['angular_velocity_unavailable'] += 1
        linear = body.get('linear_acceleration_world_m_s2')
        if valid_vector(linear) and valid_vector(gravity):
            expected = rotate(pose[1], sub(linear, gravity), inverse=True)
            measured = vector(message['linear_acceleration'])
            for axis in range(3):
                acceleration[axis].append(measured[axis]-expected[axis])
            matched_accel += 1
        else:
            missing['acceleration_or_gravity_unavailable'] += 1
    summarize_axes = lambda axes: {axis: dict(summary=stats(values), lag1_correlation=lag1(values))
                                  for axis, values in zip(('x', 'y', 'z'), axes)}
    return dict(messages=len(rows), exact_step_gyro_matches=matched_gyro,
                exact_step_acceleration_matches=matched_accel, missing=dict(missing),
                gyro_residual_rad_s=summarize_axes(gyro),
                specific_force_residual_m_s2=summarize_axes(acceleration),
                definition='Measured minus R_world_from_sensor^-1(omega_world), and measured minus R^-1(a_world - gravity_world). No odometry truth.',
                timing_limit='Integer simulation timestamps are matched exactly. Update-phase alignment must be verified against stationary and controlled-motion pilots before interpreting residuals as sensor noise.')


def displacement(rows):
    if len(rows) < 2:
        return None
    first, last = rows[0], rows[-1]
    delta = sub(last['p'], first['p'])
    return dict(first_ns=first['t'], last_ns=last['t'], delta_position_m=delta,
                translation_xy_m=norm(delta[:2]),
                yaw_change_rad=wrapped(yaw(last['q'])-yaw(first['q'])),
                path_length_xy_m=sum(norm(sub(b['p'][:2], a['p'][:2])) for a, b in zip(rows, rows[1:])),
                speed_xy_m_s=stats(norm(row['v'][:2]) for row in rows if valid_vector(row['v'])),
                angular_speed_rad_s=stats(norm(row['w']) for row in rows if valid_vector(row['w'])))


def motion_summary(rows, commands):
    times = [row['t'] for row in rows]
    phases = []
    normalized = []
    for command in commands:
        t = command.get('sim_ns')
        if t is None and 'sim' in command:
            t = round(command['sim']*1e9)
        if t is not None:
            normalized.append(dict(command, sim_ns=t))
    # Collector command repeats do not constitute separate stimulus phases.
    for command in sorted(normalized, key=lambda item: item['sim_ns']):
        signature = (command.get('phase'), command.get('linear_x', command.get('x')),
                     command.get('angular_z', command.get('z')))
        if not phases or phases[-1]['signature'] != signature:
            phases.append(dict(command=command, signature=signature))
    output = []
    for index, phase in enumerate(phases):
        command = phase['command']
        start = command['sim_ns']
        end = phases[index+1]['command']['sim_ns'] if index+1 < len(phases) else (times[-1]+1 if times else start)
        section = rows[bisect.bisect_left(times, start):bisect.bisect_left(times, end)]
        item = dict(command=command, measurement=displacement(section))
        if command.get('linear_x', command.get('x')) == 0 and command.get('angular_z', command.get('z')) == 0:
            stopping = rows[bisect.bisect_left(times, start):bisect.bisect_left(times, min(end, start+500_000_000))]
            item['first_0_5_sim_seconds_after_stop'] = displacement(stopping)
        output.append(item)
    return dict(whole_window=displacement(rows), phases=output,
                observed_command_publications=len(normalized),
                command_stamp_regressions=sum(b['sim_ns'] < a['sim_ns'] for a, b in zip(normalized, normalized[1:])),
                held_command_publications=sum(item.get('phase') == 'held_command' for item in normalized),
                position_source='Simulator base_link world pose; wheel odometry is not ground truth',
                stop_definition='World displacement and speed over first 0.5 simulation seconds after observed zero command; no arbitrary near-zero velocity threshold or inferred response latency')


def odometry_summary(rows, motion):
    truth = {row['t']: row for row in motion}
    matched, missing = [], 0
    for row in rows:
        message = row['message']
        t = message_ns('/odom', message)
        if t not in truth:
            missing += 1
            continue
        pose = message['pose']['pose']
        matched.append(dict(t=t, estimated_p=vector(pose['position']), estimated_yaw=yaw(pose['orientation']),
                            physical_p=truth[t]['p'], physical_yaw=yaw(truth[t]['q'])))
    if not matched:
        return dict(exact_step_matches=0, unmatched_messages=missing, relative_error=None)
    first = matched[0]
    errors, yaw_errors = [], []
    last = None
    for sample in matched:
        vectors = {}
        for kind in ('estimated', 'physical'):
            delta = sub(sample[kind+'_p'], first[kind+'_p'])
            heading = first[kind+'_yaw']
            vectors[kind] = [math.cos(heading)*delta[0]+math.sin(heading)*delta[1],
                             -math.sin(heading)*delta[0]+math.cos(heading)*delta[1]]
        difference = sub(vectors['estimated'], vectors['physical'])
        angular_difference = wrapped((sample['estimated_yaw']-first['estimated_yaw']) -
                                     (sample['physical_yaw']-first['physical_yaw']))
        errors.append(norm(difference))
        yaw_errors.append(angular_difference)
        last = dict(sim_ns=sample['t'], estimated_delta_initial_local_xy_m=vectors['estimated'],
                    physical_delta_initial_local_xy_m=vectors['physical'],
                    difference_xy_m=difference, difference_norm_m=norm(difference),
                    yaw_difference_rad=angular_difference)
    return dict(exact_step_matches=len(matched), unmatched_messages=missing,
                first_match_ns=first['t'], last=last, translation_difference_norm_m=stats(errors),
                yaw_difference_rad=stats(yaw_errors),
                definition='Planar relative displacement in each initial local heading, anchored to the first matched sample. This removes initial spawn/odom offsets and is not a full world-to-odom or six-degree-of-freedom transform validation.')


def command_application_summary(transitions, motion, manifest):
    drive = manifest.get('expected', {}).get('drive')
    output = dict(wheel_command_transitions=transitions, matched_phases=[],
                  definition='First both-wheel command-vector change and eventual target at/after ROS publication. Target-reaching delay includes the declared DiffDrive acceleration limiter; neither metric is measured body velocity-response latency.')
    if not drive:
        output['unavailable_reason'] = 'No declared pinned wheel radius/separation; raw transitions retained without inferred phase correspondence'
        return output
    radius, separation = drive['wheel_radius_m'], drive['wheel_separation_m']
    phases = [phase['command'] for phase in motion['phases']]
    for index, phase in enumerate(phases):
        start = phase['sim_ns']
        if start < manifest['window']['start_ns']:
            continue
        end = phases[index+1]['sim_ns'] if index+1 < len(phases) else manifest['window']['end_ns']
        x, z = phase.get('linear_x', phase.get('x')), phase.get('angular_z', phase.get('z'))
        if x is None or z is None:
            continue
        targets = {'left': (x-z*separation/2)/radius, 'right': (x+z*separation/2)/radius}
        eligible = [row for row in transitions if start <= row['sim_ns'] < end]
        observed = next((row for row in eligible if all(row[side] and len(row[side]) == 1 and
                         abs(row[side][0]-targets[side]) <= 1e-10 for side in targets)), None)
        # A constant zero command may already be applied before the window.
        prior = [row for row in transitions if row['sim_ns'] < start]
        already = bool(prior) and all(prior[-1][side] and len(prior[-1][side]) == 1 and
                                     abs(prior[-1][side][0]-targets[side]) <= 1e-10 for side in targets)
        changed = next((row for row in eligible if prior and any(row[side] != prior[-1][side] for side in targets)), None)
        output['matched_phases'].append(dict(phase=phase.get('phase'), published_ns=start,
            target_wheel_rad_s=targets, already_applied_before_publication=already,
            first_change_ns=changed['sim_ns'] if changed and not already else None,
            first_change_delay_sim_s=(changed['sim_ns']-start)/1e9 if changed and not already else None,
            target_reached_ns=observed['sim_ns'] if observed and not already else None,
            target_reached_delay_sim_s=(observed['sim_ns']-start)/1e9 if observed and not already else None,
            status='already applied' if already else 'observed transition' if observed else 'unmatched'))
    output['first_change_delay_sim_s'] = stats(row['first_change_delay_sim_s'] for row in output['matched_phases'])
    output['target_reached_delay_sim_s'] = stats(row['target_reached_delay_sim_s'] for row in output['matched_phases'])
    return output


def analyze_run(folder):
    manifest = json.loads((folder/'result.json').read_text())
    if not manifest.get('success', False):
        return dict(run_id=manifest.get('run_id', folder.name), condition_id=manifest['condition_id'],
                    world=manifest['world'], seed=manifest['seed'], repeat_of=manifest.get('repeat_of'),
                    success=False, errors=manifest.get('errors', []),
                    reference_analysis_eligible=False,
                    analysis='Not analyzed as a successful trial: collection did not complete', metrics={})
    window = manifest['window']
    trace_path = folder/'trace.jsonl.gz'
    if not trace_path.exists():
        trace_path = folder/'trace.jsonl'
    rows = defaultdict(list)
    commands = list(manifest.get('commands', []))
    for row in read_jsonl(trace_path):
        topic = row['channel']
        t = message_ns(topic, row['message'])
        if window_contains(t, window):
            rows[topic].append(row)
        if topic == 'command_sent' and not manifest.get('commands'):
            commands.append(row['message'])
    needed_stamps = {message_ns(topic, row['message']) for topic in ('/scan', '/imu') for row in rows[topic]}
    steps_path = folder/'steps.jsonl.gz'
    if not steps_path.exists():
        steps_path = folder/'steps.jsonl'
    step = load_steps(steps_path, needed_stamps, window)
    lidar = lidar_summary(rows['/scan'], step['sensors'], manifest)
    imu = imu_summary(rows['/imu'], step['sensors'], manifest)
    motion = motion_summary(step['motion'], commands)
    command_application = command_application_summary(step['wheel_command_transitions'], motion, manifest)
    odometry = odometry_summary(rows['/odom'], step['motion'])
    rates = {topic: cadence(samples, topic) for topic, samples in rows.items() if topic.startswith('/')}
    metrics = {}
    for topic, value in rates.items():
        metrics[f'cadence{topic}_hz'] = value['unique_stamp_hz']
    for name in ('mean', 'sample_stddev', 'rms'):
        if lidar['finite_in_range_error_m']:
            metrics[f'lidar_finite_in_range_error_{name}_m'] = lidar['finite_in_range_error_m'][name]
    for name, fraction in lidar['return_class_fractions'].items():
        metrics[f'lidar_{name}_fraction'] = fraction
    if lidar['front_ray_reading_m']:
        for name in ('mean', 'sample_stddev'):
            metrics[f'lidar_front_ray_{name}_m'] = lidar['front_ray_reading_m'][name]
    for index, selected in lidar['selected_rays'].items():
        for name in ('measured_finite_range_m', 'expected_geometry_range_m', 'finite_in_range_error_m'):
            if selected[name]:
                for statistic in ('mean', 'sample_stddev'):
                    metrics[f'lidar_ray{index}_{name}_{statistic}'] = selected[name][statistic]
        for name, fraction in selected['return_class_fractions'].items():
            metrics[f'lidar_ray{index}_{name}_fraction'] = fraction
        if selected['samples']:
            metrics[f'lidar_ray{index}_finite_below_threshold_fraction_all_samples'] = selected['threshold_counts'].get('finite_below_threshold', 0)/selected['samples']
    for stratum, values in lidar['edge_coverage']['analytic_face_strata_error_m'].items():
        if values:
            for statistic in ('n', 'mean', 'sample_stddev', 'rms'):
                metrics[f'lidar_{stratum}_error_m_{statistic}'] = values[statistic]
    for name in ('silhouette_adjacent_ray_scan_counts', 'analytic_face_edge_adjacent_ray_scan_counts', 'nearest_surface_occlusion_transition_ray_scan_counts'):
        metrics['lidar_'+name] = sum(lidar['edge_coverage'][name].values())
    for measure in ('gyro_residual_rad_s', 'specific_force_residual_m_s2'):
        for axis, summary in imu[measure].items():
            if summary['summary']:
                for name in ('mean', 'sample_stddev', 'rms'):
                    metrics[f'{measure}_{axis}_{name}'] = summary['summary'][name]
    for name in ('depth_m', 'raw_force_magnitude_n', 'wheel_relative_tangential_speed_m_s'):
        if step['contacts'][name]:
            for statistic in ('mean', 'maximum', 'p95'):
                metrics[f'contact_{name}_{statistic}'] = step['contacts'][name][statistic]
    for role, summaries in step['contacts']['by_contact_role'].items():
        for name in ('depth_m', 'force_magnitude_n', 'relative_tangential_speed_m_s'):
            if summaries[name]:
                for statistic in ('mean', 'maximum', 'p95'):
                    metrics[f'contact_{role}_{name}_{statistic}'] = summaries[name][statistic]
    if step['contacts']['recording_steps']:
        metrics['robot_obstacle_contact_observed'] = int('robot_obstacle' in step['contacts']['by_contact_role'])
    for index, phase in enumerate(motion['phases']):
        label = phase['command'].get('phase', str(index))
        for measurement_name in ('measurement', 'first_0_5_sim_seconds_after_stop'):
            measurement = phase.get(measurement_name)
            if measurement:
                for name in ('translation_xy_m', 'yaw_change_rad', 'path_length_xy_m'):
                    metrics[f'motion_{index}_{label}_{measurement_name}_{name}'] = measurement[name]
                for name in ('speed_xy_m_s', 'angular_speed_rad_s'):
                    if measurement[name]:
                        metrics[f'motion_{index}_{label}_{measurement_name}_{name}_mean'] = measurement[name]['mean']
    if odometry.get('last'):
        metrics['odometry_final_relative_translation_difference_m'] = odometry['last']['difference_norm_m']
        metrics['odometry_final_relative_yaw_difference_rad'] = odometry['last']['yaw_difference_rad']
    for phase in command_application['matched_phases']:
        for name in ('first_change_delay_sim_s', 'target_reached_delay_sim_s'):
            if phase[name] is not None:
                metrics[f"command_{phase['phase']}_{name}"] = phase[name]
    declared_period = step['declared_sample_period_ns'][0] if len(step['declared_sample_period_ns']) == 1 else None
    coverage = dict(
        imu_gyro_matched_fraction=imu['exact_step_gyro_matches']/imu['messages'] if imu['messages'] else None,
        imu_acceleration_matched_fraction=imu['exact_step_acceleration_matches']/imu['messages'] if imu['messages'] else None,
        lidar_geometry_matched_fraction=lidar['exact_step_matched_scans']/lidar['scans'] if lidar['scans'] else None,
        time_window_s=(window['end_ns']-window['start_ns'])/1e9,
        recorded_truth_steps=step['steps'],
        contact_steps_without_verified_fresh_reporting=step['contacts']['steps_without_verified_fresh_contact_reporting'],
        observed_gravity_world_m_s2=step['observed_gravity_world_m_s2'],
        gravity_matches_declared=all(value == manifest.get('expected', {}).get('gravity_world_m_s2') for value in step['observed_gravity_world_m_s2']) if step['observed_gravity_world_m_s2'] else None,
        declared_truth_period_ns=step['declared_sample_period_ns'],
        unexpected_step_gap_ns_counts=step['unexpected_step_gap_ns_counts'],
        expected_truth_steps=grid_count(window, declared_period) if declared_period else None,
        recorded_scan_messages=lidar['scans'],
        expected_5hz_scan_messages=grid_count(window, 200_000_000),
        recorded_imu_messages=imu['messages'],
        expected_200hz_imu_messages=grid_count(window, 5_000_000),
        interpretation='Expected counts describe the declared truth sampling interval and pinned 5 Hz/200 Hz sensors; they are coverage diagnostics, not acceptance tolerances. Physics remains 1 ms even when the truth log is decimated. Startup/phase boundaries can affect counts.')
    sensor_frames = {topic: sorted({row['message']['header']['frame_id'] for row in rows[topic]})
                     for topic in ('/scan', '/imu')}
    checks = dict(
        declared_truth_grid_complete=coverage['expected_truth_steps'] == step['steps'] and not step['unexpected_step_gap_ns_counts'],
        lidar_expected_count=coverage['recorded_scan_messages'] == coverage['expected_5hz_scan_messages'],
        imu_expected_count=coverage['recorded_imu_messages'] == coverage['expected_200hz_imu_messages'],
        no_sensor_stamp_duplicates_or_regressions=all(not rates[topic]['repeated_stamps'] and not rates[topic]['arrival_order_regressions'] for topic in ('/scan', '/imu') if topic in rates),
        all_lidar_samples_have_pose_and_geometry=lidar['scans'] > 0 and lidar['exact_step_matched_scans'] == lidar['scans'],
        all_imu_samples_have_gyro_and_acceleration_truth=imu['messages'] > 0 and imu['exact_step_gyro_matches'] == imu['messages'] and imu['exact_step_acceleration_matches'] == imu['messages'],
        observed_gravity_matches_manifest=coverage['gravity_matches_declared'] is True,
        scan_frame=sensor_frames['/scan'] == ['base_scan'],
        imu_frame=sensor_frames['/imu'] == ['turtlebot3_burger/imu_link/tb3_imu'],
        scan_ray_count=all(len(row['message']['ranges']) == 360 for row in rows['/scan']) and bool(rows['/scan']),
        fresh_contact_reporting=step['contacts']['steps_without_verified_fresh_contact_reporting'] == 0 if step['contacts']['recording_steps'] else None,
        consistent_contact_recording=not (step['contacts']['recording_steps'] and step['contacts']['deliberately_unrecorded_steps']),
        monotonic_published_command_stamps=motion['command_stamp_regressions'] == 0,
        held_command_published_once=motion['held_command_publications'] == 1 if manifest.get('condition', {}).get('mode') == 'motion' or motion['held_command_publications'] else None,
        contact_condition_has_contact_recording=step['contacts']['recording_steps'] == step['steps'] if manifest.get('condition', {}).get('mode') == 'contact' else None)
    validity = dict(checks=checks, failed=[key for key, value in checks.items() if value is False],
                    not_applicable_or_unavailable=[key for key, value in checks.items() if value is None],
                    purpose='Evidence completeness for reference summaries, not native equivalence or release acceptance. Nominal grid coverage requires the declared settled non-startup window.')
    return dict(run_id=manifest.get('run_id', folder.name), condition_id=manifest['condition_id'],
                world=manifest['world'], seed=manifest['seed'], repeat_of=manifest.get('repeat_of'),
                success=manifest.get('success', False), frame_profile=manifest.get('frame_profile'),
                reference_analysis_eligible=not validity['failed'], analysis_validity=validity,
                observed_sensor_frames=sensor_frames,
                window=window, cadence=rates, lidar=lidar, imu=imu, motion=motion, command_application=command_application,
                odometry=odometry, contacts=step['contacts'],
                truth_steps=step['steps'], step_gap_ns_counts=step['step_gap_ns_counts'],
                coverage=coverage, metrics=metrics)


def file_sha256(path):
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(1024*1024), b''):
            digest.update(block)
    return digest.hexdigest()


def cache_write(path, value):
    """Publish a complete cache entry once; never overwrite an existing entry."""
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name+f'.{os.getpid()}.tmp')
    temporary.write_text(json.dumps(value, indent=2, allow_nan=False)+'\n')
    try:
        os.link(temporary, path)
    except FileExistsError:
        pass
    finally:
        temporary.unlink()


def cached_analyze_run(folder, cache):
    paths = {'result': folder/'result.json', 'trace': folder/'trace.jsonl.gz', 'steps': folder/'steps.jsonl.gz'}
    for name in ('trace', 'steps'):
        if not paths[name].exists():
            paths[name] = folder/(name+'.jsonl')
    hashes = {name: file_sha256(path) if path.exists() else None for name, path in paths.items()}
    hashes['analyzer'] = file_sha256(Path(__file__))
    key = hashlib.sha256(json.dumps(hashes, sort_keys=True).encode()).hexdigest()
    cached = cache/('run-'+key+'.json') if cache else None
    if cached and cached.exists():
        return json.loads(cached.read_text())
    result = analyze_run(folder)
    result['analysis_input_sha256'] = hashes
    if cached:
        cache_write(cached, result)
    return result


def grouped_summaries(runs, cache=None):
    """Cluster bootstrap is exploratory; repeated seeds receive no extra weight."""
    conditions = defaultdict(list)
    for run in runs:
        conditions[run['condition_id']].append(run)
    summaries = {}
    for condition, members in sorted(conditions.items()):
        group_inputs = [file_sha256(Path(__file__)), condition,
                        [{key: run.get(key) for key in ('run_id', 'seed', 'repeat_of', 'success', 'reference_analysis_eligible', 'metrics')} for run in members]]
        key = hashlib.sha256(json.dumps(group_inputs, sort_keys=True).encode()).hexdigest()
        cached = cache/('condition-'+key+'.json') if cache else None
        if cached and cached.exists():
            summaries[condition] = json.loads(cached.read_text())
            continue
        successful = [run for run in members if run['success'] and run.get('reference_analysis_eligible', True)]
        by_seed = defaultdict(list)
        for run in successful:
            by_seed[str(run['seed'])].append(run)
        for group in by_seed.values():
            group.sort(key=lambda run: (run['repeat_of'] is not None, run['run_id']))
        metric_names = sorted({key for run in successful for key in run['metrics']})
        metrics = {}
        for name in metric_names:
            seed_values = {seed: [run['metrics'][name] for run in group if finite(run['metrics'].get(name))]
                           for seed, group in by_seed.items()}
            seed_values = {seed: values for seed, values in seed_values.items() if values}
            # A seed cluster's first recorded trial is the primary observation.
            values = [samples[0] for samples in seed_values.values()]
            repeated_deltas = [value-samples[0] for samples in seed_values.values() for value in samples[1:]]
            interval = None
            if len(values) >= 3:
                rng = random.Random(int.from_bytes(hashlib.sha256((condition+'\0'+name).encode()).digest()[:8], 'big'))
                means = [statistics.mean(rng.choices(values, k=len(values))) for _ in range(4000)]
                interval = [quantile(means, .025), quantile(means, .975)]
            metrics[name] = dict(independent_seed_count=len(values), all_run_values_by_seed=seed_values,
                                 primary_value_by_seed={seed: samples[0] for seed, samples in seed_values.items()},
                                 between_seed_summary=stats(values), repeated_seed_deltas=stats(repeated_deltas),
                                 exploratory_95_percent_bootstrap_mean_interval=interval,
                                 interval_method='4000 fixed-RNG percentile resamples of independent seed primary values; not an equivalence bound')
        summaries[condition] = dict(runs=len(members), successful_collections=sum(run['success'] for run in members),
                                     eligible_reference_runs=len(successful),
                                     excluded_run_ids=[run['run_id'] for run in members if run not in successful],
                                     independent_seeds=len(by_seed), metrics=metrics)
        if cached:
            cache_write(cached, summaries[condition])
    return summaries


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('trials', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--cache', type=Path, help='Immutable per-run/condition summary cache; raw input hashes are still verified on every invocation')
    args = parser.parse_args()
    runs = [cached_analyze_run(path.parent, args.cache) for path in sorted(args.trials.glob('*/result.json'))]
    output = dict(schema='rosm-reference-calibration-summary-v1',
                  purpose='Reference-only descriptive calibration; no native comparison or accepted margins',
                  runs=runs, conditions=grouped_summaries(runs, args.cache))
    args.output.write_text(json.dumps(output, indent=2, allow_nan=False)+'\n')
    print(f'Analyzed {len(runs)} reference runs into {args.output}')


if __name__ == '__main__':
    main()
