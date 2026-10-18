"""Post-settling whole-trial descriptors of an integrity-checked native motion run."""
import gzip
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys


def analyze(root, repo, make_plan, need, digest):
    sys.path.insert(0, str(repo/'scripts'))
    from reference_common.integrity import verify_capture
    verify_capture(root)
    request = json.loads((root/'request.json').read_text())
    plan_path = root/'pilot-plan.json'; plan = json.loads(plan_path.read_text())
    need(plan == make_plan(), 'captured plan differs from provisional frozen design')
    pilot = request['pilot']; need(digest(plan_path) == pilot['plan_sha256'], 'pilot plan binding differs')
    matches = [(c,t) for c in plan['conditions'] for t in c['trials'] if t['id'] == pilot['trial_id']]
    need(len(matches) == 1, 'trial not in plan')
    condition, trial = matches[0]; family = condition['family']
    need(condition['executable'] and request['case'] == condition['condition'] and request['variant'] == condition['variant'], 'condition identity differs')
    need(request['seed'] == trial['seed'] and pilot['role'] == trial['role'], 'seed or role differs')
    need(pilot['version'] == 2 and pilot['settling_s'] == 20 and pilot['measurement_s'] == 60 and request['warmup_sim_s'] == 20, 'measurement plan differs')
    need(request['planned_iterations'] == request['iterations'] == 80000 and not request['aborted'], 'incomplete pilot request')
    need(json.loads((root/'attempt.json').read_text())['launcher_exit'] == 0, 'failed original attempt')
    for destination, name in [('world.sdf', condition['variant']+'-motion.sdf'), ('profile.json',condition['variant']+'.json'), ('engine-contract.json','engine-contract.json')]:
        need(digest(root/destination) == plan['assets_sha256']['fixtures/reference/'+family+'/'+name], 'frozen pilot asset differs')
    command = [sys.executable, str(repo/'scripts'/(family+'-reference')/'check.py'), str(root)]
    check = subprocess.run(command, capture_output=True, text=True)
    need(check.returncode == 0, 'independent family check failed: '+check.stdout+check.stderr)
    metrics = {}; samples = {}; first = last = None; count = 0
    with gzip.open(root/'truth.jsonl.gz', 'rt') as stream:
        for line in stream:
            row = json.loads(line)
            if not 20000000000 < row['sim_ns'] <= 80000000000:
                continue
            count += 1; first = row['sim_ns'] if first is None else first; last = row['sim_ns']
            need(row['sim_ns'] == 20000000000+count*1000000, 'missing post-settling observation')
            if family == 'mechanism':
                for joint in ('joint1','joint2','slide'):
                    velocity = row['joints'][joint]['velocity'][0]
                    requested = row['command']['direction']*(.05 if joint == 'slide' else .5)
                    samples.setdefault(joint+'.velocity_tracking_error_'+('m_s' if joint == 'slide' else 'rad_s'), []).append(velocity-requested)
            else:
                body = row['links']['chassis']
                w,x,y,z = body['quaternion_wxyz']; vx,vy,vz = body['linear_velocity_m_s']
                forward = (1-2*y*y-2*z*z)*vx+(2*x*y+2*z*w)*vy+(2*x*z-2*y*w)*vz
                samples.setdefault('chassis.forward_tracking_error_m_s', []).append(forward-row['command']['linear_m_s'])
                samples.setdefault('chassis.world_yaw_tracking_error_rad_s', []).append(body['angular_velocity_rad_s'][2]-row['command']['angular_rad_s'])
    need(count == 60000, 'incomplete measured window')
    for name, values in samples.items():
        need(all(type(x) in (int,float) and math.isfinite(x) for x in values), 'invalid native metric observation')
        metrics[name+'.mean'] = math.fsum(values)/len(values)
        metrics[name+'.rms'] = math.sqrt(math.fsum(x*x for x in values)/len(values))
    state = json.loads((root/'source-state.json').read_text())
    result_trial = {'id': trial['id'], 'condition': condition['id'], 'seed': trial['seed'], 'role': trial['role'],
        'settling_s': 20, 'measurement_s': 60, 'metrics': metrics, 'capture_revision': state['revision'],
        'capture_dirty_status': state['dirty_status'], 'capture_index_sha256': digest(root/'index.json'),
        'plan_sha256': digest(plan_path)}
    return {'schema_version': 1, 'purpose': 'reference-only', 'scientific_claim': 'blocked',
        'trial': result_trial, 'measured_samples': count, 'observed_window_ns': [first,last],
        'metric_formula': 'Arithmetic mean and sqrt(mean(square)) of observed velocity minus declared request over complete post-settling trial; no fitted time shift.',
        'metric_limits': 'Request tracking includes controller response, joint constraints and asynchronous command dispatch. It is not reference-versus-candidate equivalence and not the complete calibration family.',
        'checker_command': command, 'checker_result': json.loads(check.stdout),
        'analyzer_sources': {p.name: digest(p) for p in Path(__file__).parent.glob('*.py')}}
