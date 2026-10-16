from pathlib import Path
import json
import math
import statistics
import sys

HERE = Path(__file__).resolve().parent

def analyze(output):
    expected = json.loads((HERE/'expectations.json').read_text())
    data = json.loads((output/'exercise.json').read_text()) if (output/'exercise.json').exists() else {}
    checks, observations = {}, {}
    scans, joints, clocks = [data.get(k,[]) for k in ['scans','joints','clocks']]
    checks['scan_samples'] = len(scans) >= expected['scan_samples_min']
    checks['scan_shape'] = bool(scans) and all(s['count']==expected['scan_range_count'] for s in scans)
    checks['scan_geometry'] = bool(scans) and all(math.isfinite(s['center']) and abs(s['center']-expected['scan_center_expected_m'])<=expected['scan_tolerance_m'] for s in scans)
    checks['scan_frame_mapping'] = bool(scans) and all(s['frame']=='probe_lidar' for s in scans)
    checks['clock_samples'] = len(clocks) >= expected['clock_samples_min']
    checks['clock_increases'] = len(set(clocks))>=2 and all(a<=b for a,b in zip(clocks,clocks[1:]))
    checks['simulated_node_clock'] = data.get('use_sim_time') is True and data.get('final_node_time',0)>=expected['final_node_time_min_s']
    checks['simulated_timer'] = len(data.get('timer_times',[]))>=100 and data.get('timer_times',[0])[-1]>=7.4
    skew = [abs(j['node_time']-j['time']) for j in joints if j['time']>1]
    observations['joint_clock_skew_max_s'] = max(skew) if skew else None
    checks['joint_clock_alignment'] = bool(skew) and max(skew)<=expected['clock_header_skew_max_s']
    windows = []
    for window in expected['velocity_windows']:
        values = [j['velocity'] for j in joints if window['begin'] <= j['time'] <= window['end']]
        value = statistics.median(values) if values else None
        ok = len(values)>=expected['minimum_velocity_samples_per_window'] and value is not None and abs(value-window['velocity'])<=expected['velocity_tolerance_rad_s']
        checks[f"velocity_{window['velocity']}"] = ok
        windows.append(dict(window,samples=len(values),measured_median=value))
    positions = [j['position'] for j in joints]
    span = max(positions)-min(positions) if positions else 0
    checks['joint_motion'] = span>=expected['joint_motion_span_min_rad']
    observed_commands = {c['value'] for c in data.get('commands',[])}
    checks['all_python_commands'] = {0.75,-0.5,0.0}.issubset(observed_commands)
    acks=[]
    if (output/'native-messages.jsonl').exists():
        for line in (output/'native-messages.jsonl').read_text().splitlines():
            try:
                item=json.loads(line)
                if item.get('kind')=='command_ack':acks.append(item)
            except ValueError: pass
    checks['native_command_acknowledgements'] = bool(acks) and all(a['published'] for a in acks) and {0.75,-0.5,0.0}.issubset({a['data'] for a in acks})
    observations.update({'scans':len(scans),'joints':len(joints),'clocks':len(clocks),
                         'final_node_time_s':data.get('final_node_time'),
                         'joint_position_span_rad':span,'velocity_windows':windows,
                         'native_command_acknowledgements':len(acks)})
    result={'passed':all(checks.values()),'checks':checks,'failed':[k for k,v in checks.items() if not v], 'observations':observations}
    (output/'analysis.json').write_text(json.dumps(result,indent=2,allow_nan=False)+'\n')
    return result

if __name__=='__main__':
    result=analyze(Path(sys.argv[1]))
    print(json.dumps(result,indent=2))
    raise SystemExit(0 if result['passed'] else 1)
