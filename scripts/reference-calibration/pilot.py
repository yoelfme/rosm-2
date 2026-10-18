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
    from reference_common.capture import IMAGE
    verify_capture(root)
    launcher=json.loads((root/'launcher.json').read_text())
    need(launcher['image'] == IMAGE and IMAGE in launcher['command'], 'reference image differs from pinned closure')
    request = json.loads((root/'request.json').read_text())
    plan_path = root/'pilot-plan.json'; plan = json.loads(plan_path.read_text())
    version = 3 if plan.get('kind') == 'rosm.reference-pilot-plan-v3' else 2
    need(plan == make_plan(version), 'captured plan differs from provisional frozen design')
    pilot = request['pilot']; need(digest(plan_path) == pilot['plan_sha256'], 'pilot plan binding differs')
    matches = [(c,t) for c in plan['conditions'] for t in c['trials'] if t['id'] == pilot['trial_id']]
    need(len(matches) == 1, 'trial not in plan')
    condition, trial = matches[0]; family = condition['family']
    need(condition['executable'] and request.get('case',request.get('condition')) == condition['condition'] and request['variant'] == condition['variant'], 'condition identity differs')
    need(request['seed'] == trial['seed'] and pilot['role'] == trial['role'], 'seed or role differs')
    settling=condition['settling_s']; start_ns=settling*1000000000; end_ns=(settling+60)*1000000000
    need(pilot['version'] == version and pilot['settling_s'] == settling and pilot['measurement_s'] == 60 and request['warmup_sim_s'] == settling, 'measurement plan differs')
    need(request['planned_iterations'] == request['iterations'] == (settling+60)*1000 and not request['aborted'], 'incomplete pilot request')
    need(json.loads((root/'attempt.json').read_text())['launcher_exit'] == 0, 'failed original attempt')
    for destination, name in [('world.sdf', condition['id']+'.sdf'), ('profile.json',condition['variant']+('-'+condition['condition'] if family == 'perception' else '')+'.json'), ('engine-contract.json','engine-contract.json')]:
        need(digest(root/destination) == plan['assets_sha256']['fixtures/reference/'+family+'/'+name], 'frozen pilot asset differs')
    command = [sys.executable, str(repo/'scripts'/(family+'-reference')/'check.py'), str(root)]
    check = subprocess.run(command, capture_output=True, text=True)
    need(check.returncode == 0, 'independent family check failed: '+check.stdout+check.stderr)
    observed=json.loads(check.stdout)
    metrics = {}; samples = {}; first = last = None; count = 0
    periods={'early': [], 'late': []}
    with gzip.open(root/'truth.jsonl.gz', 'rt') as stream:
        for line in stream:
            row = json.loads(line)
            if not start_ns < row['sim_ns'] <= end_ns:
                continue
            count += 1; first = row['sim_ns'] if first is None else first; last = row['sim_ns']
            need(row['sim_ns'] == start_ns+count*1000000, 'missing post-settling observation')
            if family == 'mechanism' and condition['condition'] == 'motion':
                for joint in ('joint1','joint2','slide'):
                    velocity = row['joints'][joint]['velocity'][0]
                    requested = row['command']['direction']*(.05 if joint == 'slide' else .5)
                    samples.setdefault(joint+'.velocity_tracking_error_'+('m_s' if joint == 'slide' else 'rad_s'), []).append(velocity-requested)
            elif family == 'wheeled':
                body = row['links']['chassis']
                w,x,y,z = body['quaternion_wxyz']; vx,vy,vz = body['linear_velocity_m_s']
                forward = (1-2*y*y-2*z*z)*vx+(2*x*y+2*z*w)*vy+(2*x*z-2*y*w)*vz
                samples.setdefault('chassis.forward_tracking_error_m_s', []).append(forward-row['command']['linear_m_s'])
                samples.setdefault('chassis.world_z_angular_velocity_tracking_error_rad_s', []).append(body['angular_velocity_rad_s'][2]-row['command']['angular_rad_s'])
            if family in ('wheeled','mechanism') and condition['condition'] != 'motion':
                depths=[p.get('depth_m') for c in row['contacts'] for p in c['points']]
                need(all(type(d) in (int,float) and math.isfinite(d) for d in depths), 'contact depth unavailable')
                periods['early' if row['sim_ns'] <= 14000000000 else 'late'].append(max(depths,default=0))
    need(count == 60000, 'incomplete measured window')
    for name, values in samples.items():
        need(all(type(x) in (int,float) and math.isfinite(x) for x in values), 'invalid native metric observation')
        metrics[name+'.mean'] = math.fsum(values)/len(values)
        metrics[name+'.rms'] = math.sqrt(math.fsum(x*x for x in values)/len(values))
    if family in ('wheeled','mechanism') and condition['condition'] != 'motion':
        for period, values in periods.items():
            need(bool(values), 'missing early event or late rest window')
            metrics['contact.'+period+'_maximum_depth_m']=max(values)
        if family=='mechanism':
            metrics['freefall.precontact_max_z_residual_m']=observed['freefall']['max_z_residual_m']
            metrics['freefall.first_contact_s']=observed['freefall']['first_observed_contact_s']
            metrics['freefall.final_z_m']=observed['freefall']['final_z_m']
            if observed['pendulum'] is not None:
                metrics['pendulum.maximum_ode_position_residual_rad']=observed['pendulum']['position_residual_abs_max_rad']
            for joint,values in observed['joints'].items():
                for key in ('minimum_position','maximum_position','lower_limit_overshoot','upper_limit_overshoot'):
                    metrics[joint+'.'+key]=values[key]
    if family=='perception':
        for period, predicate in [('early',lambda f:f['sim_ns']<=6000000000),('late',lambda f:f['sim_ns']>6000000000)]:
            frames=[f['interior_depth_error_m'] for f in observed['frames'] if predicate(f) and f['interior_depth_error_m']['n']]
            count_pixels=sum(f['n'] for f in frames);need(count_pixels>0,'missing perception event/rest observations')
            metrics['depth.'+period+'_mean_error_m']=sum(f['n']*f['mean'] for f in frames)/count_pixels
            metrics['depth.'+period+'_rms_error_m']=(sum(f['n']*(f['stddev_population']**2+f['mean']**2) for f in frames)/count_pixels)**.5
        metrics['cloud.maximum_source_age_s']=max(f['source_age_ns'] for f in observed['cloud_mapping'])/1e9
    state = json.loads((root/'source-state.json').read_text())
    protocol = {'image': launcher['image'], 'plan_sha256': digest(plan_path), 'assets': {p: digest(root/p) for p in ('world.sdf','profile.json','engine-contract.json')},
        'capture_sources': {p: digest(root/'source'/p) for p in ('observer.cc','container.py','CMakeLists.txt')},
        'common_sources': {p.name: digest(p) for p in (root/'source/reference_common').glob('*') if p.is_file()},
        'packages_sha256': digest(root/'packages.lock.tsv'), 'loaded_libraries': json.loads((root/'loaded-libraries.json').read_text())}
    result_trial = {'protocol_sha256': hashlib.sha256(json.dumps(protocol,sort_keys=True,separators=(',',':')).encode()).hexdigest(), 'id': trial['id'], 'condition': condition['id'], 'seed': trial['seed'], 'role': trial['role'],
        'settling_s': settling, 'measurement_s': 60, 'metrics': metrics, 'capture_revision': state['revision'],
        'capture_dirty_status': state['dirty_status'], 'capture_index_sha256': digest(root/'index.json'),
        'plan_sha256': digest(plan_path)}
    return {'schema_version': 1, 'purpose': 'reference-only', 'scientific_claim': 'blocked',
        'trial': result_trial, 'measured_samples': count, 'observed_window_ns': [first,last],
        'metric_formula': 'Periodic motion: arithmetic mean and sqrt(mean(square)) of observed velocity minus declared request over complete post-settling trial; no fitted time shift. Transients: independent family event descriptors plus early (0,14] and late (14,60] contact maxima; perception pixel-weighted residual moments in (0,6] and (6,60].',
        'metric_limits': 'Request tracking includes controller response, joint constraints and asynchronous command dispatch. It is not reference-versus-candidate equivalence and not the complete calibration family.',
        'capture_protocol': protocol, 'checker_command': command, 'checker_result': json.loads(check.stdout),
        'analyzer_sources': {p.name: digest(p) for p in Path(__file__).parent.glob('*.py')},
        'checker_sources': {str(p.relative_to(repo)): digest(p) for folder in (repo/'scripts'/(family+'-reference'),repo/'scripts/reference_common') for p in folder.glob('*.py')},
        'analysis_source_state': {'revision': subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip(),
            'dirty_status': subprocess.check_output(['git','status','--short'],cwd=repo,text=True)}}
