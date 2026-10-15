#!/usr/bin/env python3
"""Summarize observed traces; no acceptance thresholds or fabricated samples."""
import argparse
from collections import defaultdict
import gzip
import json
import math
from pathlib import Path
import statistics


def stamp(message):
    return int(message.get('sec', 0)) + int(message.get('nanosec', message.get('nsec', 0))) / 1e9


def stats(values):
    return dict(n=len(values), mean=statistics.mean(values), minimum=min(values), maximum=max(values),
                sample_stddev=statistics.stdev(values) if len(values) > 1 else None) if values else None


def yaw(orientation):
    x, y, z, w = (orientation.get(k, 0) for k in ('x', 'y', 'z', 'w'))
    return math.atan2(2 * (w*z + x*y), 1 - 2*(y*y + z*z))


def summarize(folder):
    result = json.loads((folder / 'result.json').read_text())
    rows = defaultdict(list)
    for line in gzip.open(folder / 'trace.jsonl.gz', 'rt'):
        row = json.loads(line)
        rows[row['channel']].append(row)
    summary = {k: result[k] for k in ('world', 'seed', 'mode', 'initial_pose', 'success', 'errors', 'pause')}
    summary['run'] = folder.name
    summary['rates'] = {}
    for topic in ('/scan', '/imu', '/odom', '/joint_states', '/clock'):
        samples = rows[topic]
        times = [stamp(r['message']['clock'] if topic == '/clock' else r['message']['header']['stamp']) for r in samples]
        unique = sorted(set(times))
        differences = [b-a for a,b in zip(unique,unique[1:])]
        summary['rates'][topic] = dict(messages=len(times), distinct_stamps=len(unique),
            unique_stamp_hz=(len(unique)-1)/(unique[-1]-unique[0]) if differences else None,
            dt_seconds=stats(differences))
    scans = [r['message'] for r in rows['/scan']]
    first = scans[0]
    summary['scan_metadata'] = {k:v for k,v in first.items() if k not in ('ranges','intensities')}
    summary['scan_metadata']['ray_count'] = len(first['ranges'])
    summary['scan_classes'] = dict(finite=0, infinity=0, nan=0, negative_infinity=0)
    for scan in scans:
        for value in scan['ranges']:
            key = {"Infinity": "infinity", "-Infinity": "negative_infinity", "NaN": "nan"}.get(value,'finite')
            summary['scan_classes'][key] += 1
    stationary = [s for s in scans if .5 <= stamp(s['header']['stamp']) <= 1.9]
    summary['stationary_ray0_m'] = stats([s['ranges'][0] for s in stationary if isinstance(s['ranges'][0], (float,int))])
    summary['imu_frames'] = sorted({r['message']['header']['frame_id'] for r in rows['/imu']})
    summary['joint_frames'] = sorted({r['message']['header']['frame_id'] for r in rows['/joint_states']})
    summary['joint_names'] = rows['/joint_states'][0]['message']['name']
    summary['physics_steps_s'] = sorted({stamp(r['message']['step_size']) for r in rows['world_stats'] if 'step_size' in r['message']})
    poses = []
    for row in rows['world_pose']:
        message = row['message']
        for pose in message.get('pose', []):
            if pose['name'] == 'turtlebot3_burger':
                poses.append(dict(t=stamp(message['header']['stamp']),
                    x=pose.get('position',{}).get('x',0), y=pose.get('position',{}).get('y',0),
                    z=pose.get('position',{}).get('z',0), yaw=yaw(pose['orientation'])))
    summary['world_pose_at'] = {}
    summary['odom_at'] = {}
    for t in (1.9, 3.9, 4.9, 5.9, 6.9, 7.9, 9.9, 11.9):
        if poses and t <= poses[-1]['t']:
            summary['world_pose_at'][str(t)] = min(poses, key=lambda p: abs(p['t']-t))
        odoms = [r['message'] for r in rows['/odom']]
        if odoms and t <= stamp(odoms[-1]['header']['stamp']):
            odom = min(odoms, key=lambda m: abs(stamp(m['header']['stamp'])-t))
            summary['odom_at'][str(t)] = dict(t=stamp(odom['header']['stamp']),
                **odom['pose']['pose']['position'], yaw=yaw(odom['pose']['pose']['orientation']))
    summary['timer_count'] = len(rows['timer'])
    summary['own_log_event'] = any(r['message']['name']=='reference_probe' and
        r['message']['msg']=='ROSM reference probe: real logging event' for r in rows['/rosout'])
    summary['own_parameter_change'] = any(p['name']=='reference_trial' and
        p['value']['string_value']==folder.name for r in rows['/parameter_events']
        for p in r['message']['changed_parameters'])
    summary['diagnostics_present'] = '/diagnostics' in result['topics']
    summary['late_join_snapshots'] = sorted(result['late_join_snapshots'])
    summary['tf_edges'] = sorted({(t['header']['frame_id'], t['child_frame_id'])
        for topic in ('/tf','/tf_static') for r in rows[topic] for t in r['message']['transforms']})
    summary['command_phases'] = list(dict.fromkeys(r['message']['phase'] for r in rows['command_sent']))
    return summary


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('trials',type=Path)
    parser.add_argument('output',type=Path)
    args=parser.parse_args()
    summaries = [summarize(p.parent) for p in sorted(args.trials.glob('*/result.json'))]
    args.output.write_text(json.dumps(summaries,indent=2)+'\n')
    print(f'Summarized {len(summaries)} trials into {args.output}')
