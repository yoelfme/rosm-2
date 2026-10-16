"""Audit recorded native UI runs; visual checks are recorded separately by inspection."""
from pathlib import Path
import csv,json,statistics,re,subprocess
ROOT=Path(__file__).resolve().parents[1]
summary={}
for label in ('owned-ui-01','owned-ui-02','owned-ui-03'):
    output=ROOT/'evidence'/label
    run=json.loads((output/'run.json').read_text())
    text=(output/'helper-events.log').read_text(errors='replace')
    events=[]
    for line in text.splitlines():
        if line.startswith('ROSM_'):
            kind,payload=line.split(' ',1)
            events.append((kind,json.loads(payload)))
    by=lambda kind:[v for k,v in events if k==kind]
    states=by('ROSM_STATE'); commands=by('ROSM_COMMAND'); picks=by('ROSM_PICK'); controls=by('ROSM_CONTROL')
    paused=[s for s in states if s['received'] and s['paused']]
    pauses=[c for c in controls if c['op']=='pause' and c['executed'] and c['accepted']]
    resumes=[c for c in controls if c['op']=='resume' and c['executed'] and c['accepted']]
    stable=[(a,b) for a,b in zip(paused,paused[1:]) if a['simulation_seconds']==b['simulation_seconds']]
    resumed=bool(paused) and any(s['received'] and not s['paused'] and s['simulation_seconds']>paused[-1]['simulation_seconds']+.5 for s in states)
    dimensions={(c['width'],c['height']) for c in commands if c['op']=='resize'}
    png=output/('resize-aspect-failure.jpg' if label=='owned-ui-01' else 'resized.jpg')
    image_info=subprocess.run(['sips','-g','pixelWidth','-g','pixelHeight',str(png)],capture_output=True,text=True,check=True).stdout
    sw=int(re.search(r'pixelWidth: (\d+)',image_info)[1]); sh=int(re.search(r'pixelHeight: (\d+)',image_info)[1]); display_aspect=(sw-32)/(sh-186)
    resized=min((d for d in dimensions if d[0]==1024),key=lambda d:d[1]) if label!='owned-ui-01' else (1024,768)
    ratio_error=abs(resized[0]/resized[1]/display_aspect-1)
    ui=(output/'ui.log').read_text()
    checks={
        'real_independent_metal_camera':bool(by('ROSM_META')) and all(x['graphics_api']=='metal' and x['robot_sensor'] is False for x in by('ROSM_META')),
        'red_blue_gpu_picks':all(any(p['entity']==color+'_reference' and p['hit'] and p['gpu'] for p in picks) for color in ('red','blue')),
        'camera_controls_received':{'orbit','pan','zoom','reset','resize'}.issubset({c['op'] for c in commands}),
        'resize_aspect_error_under_0_2_percent':ratio_error<.002,
        'pause_and_stable_simulation_time':bool(pauses) and len(stable)>=2,
        'resume_advances_simulation_time':bool(resumes) and resumed,
        'live_physics_pose_updates':any(s['pose_messages']>100 and abs(s['falling_z']-.2)<.04 for s in states),
        'pendulum_moves':max(s['pendulum_pitch'] for s in states)-min(s['pendulum_pitch'] for s in states)>.2,
        'helper_clean_requested_exit': 'HELPER_EXIT exit status: 0' in ui and 'HELPER_FORCED_EXIT' not in ui and bool(by('ROSM_STOP')) and by('ROSM_STOP')[-1]['reason']=='requested',
        'ui_server_clean_exit':run['ui_exit']==0 and run['server_exit']==0,
        'no_owned_process_remaining':not run['owned_pids_still_present'],
    }
    rows=list(csv.DictReader((output/'latest.frame.timings.csv').open()))
    costs={}
    for key in ('capture_ms','convert_write_ms'):
        values=sorted(float(row[key]) for row in rows)
        costs[key]={'samples':len(values),'median':statistics.median(values),'p95':values[int(.95*(len(values)-1))],'max':max(values)}
    lines=[line for line in ui.splitlines() if line.startswith('UI_STATS ')]
    if lines:
        costs['last_ui_stats']={k:float(v) for k,v in re.findall(r'(\w+)=([0-9.]+)',lines[-1])}
    processes=json.loads((output/'process-samples.json').read_text())
    costs['max_rss_kib_by_pid']={str(pid):max(s['rss_kib'] for s in processes if s['pid']==pid) for pid in run['owned_pids']}
    result={'passed':all(checks.values()),'checks':checks,'observations':{'resize_dimensions':sorted(dimensions),'display_dimensions':[sw-32,sh-186],'resize_aspect_relative_error':ratio_error,'stable_paused_pairs':len(stable),'last_simulation_seconds':states[-1]['simulation_seconds']},'costs':costs,
            'visual_inspection':'CUA screenshots inspected: correct red/blue colors, changed independent camera view, selected entity footer, native window zoom/resolution changes and simulation state feedback. Run01 retained known aspect failure.',
            'limits':['No measured GPU residency/upload/presentation timing; live_images is a source-level slot count','Exceptional UI termination cleanup is unproven; helper watchdog bounds its lifetime to300seconds','Native window zoom used for resize; attempted edge drags did not change bounds']}
    (output/'analysis.json').write_text(json.dumps(result,indent=2)+'\n'); summary[label]=result
(ROOT/'evidence/owned-ui-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
print(json.dumps({k:{'passed':v['passed'],'failed':[c for c,ok in v['checks'].items() if not ok],'costs':v['costs']} for k,v in summary.items()},indent=2))
assert not summary['owned-ui-01']['passed']
assert summary['owned-ui-02']['passed'] and summary['owned-ui-03']['passed']
