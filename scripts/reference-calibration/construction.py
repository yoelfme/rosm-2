"""Import pinned independent construction-oracle output without executing archives."""
import hashlib
import json
import tarfile
from pathlib import PurePosixPath

ANALYSIS_SHA = 'c859b83c46da1bf876832c447c290931b6d03064511de7bc88ee58b2ccad7d82'


def import_archive(path):
    with path.open('rb') as stream:
        if hashlib.file_digest(stream, 'sha256').hexdigest() != ANALYSIS_SHA:
            raise ValueError('archive differs from immutable construction analysis')
    with tarfile.open(path, 'r:') as archive:
        names = set()
        for member in archive:
            pure = PurePosixPath(member.name)
            if (not member.isfile() or member.name in names or pure.is_absolute()
                    or '..' in pure.parts or pure.as_posix() != member.name):
                raise ValueError('unsafe or duplicate archive member')
            names.add(member.name)
        report = json.load(archive.extractfile('artifacts/construction-report.json'))
    trials = []
    for trial_id, record in report['representatives'].items():
        family = record['family']
        if family == 'resource':
            continue
        if record['checker_exit'] != 0:
            raise ValueError('selected construction checker failed')
        observed = json.loads(record['checker_stdout']); request = record['request']; metrics = {}
        if family == 'wheeled':
            for key in ('forward_speed_mean_m_s', 'stop_speed_mean_m_s', 'turn_yaw_rate_mean_rad_s'):
                metrics['motion.'+key] = observed['motion'][key]
            metrics['contact.maximum_depth_m'] = observed['contact']['maximum_depth_m']
            metrics['cloud.maximum_radius_discrepancy_m'] = observed['cloud_radius_discrepancy_max_m']
        elif family == 'mechanism':
            metrics['freefall.max_z_residual_m'] = observed['freefall']['max_z_residual_m']
            metrics['contact.maximum_depth_m'] = observed['contacts']['maximum_depth_m']
            for joint, values in observed['joints'].items():
                for key in ('minimum_position','maximum_position','maximum_abs_velocity','lower_limit_overshoot','upper_limit_overshoot'):
                    metrics[joint+'.'+key] = values[key]
        else:
            # Weight native pixel residual summaries within a complete trial only.
            # This is not a count of independent simulation observations.
            frames = [f['interior_depth_error_m'] for f in observed['frames'] if f['interior_depth_error_m']['n']]
            count = sum(f['n'] for f in frames)
            if not count:
                raise ValueError('missing depth geometry observations')
            metrics['depth.interior_mean_error_m'] = sum(f['n']*f['mean'] for f in frames)/count
            metrics['depth.interior_rms_error_m'] = (sum(f['n']*(f['stddev_population']**2+f['mean']**2) for f in frames)/count)**.5
            metrics['cloud.maximum_source_age_s'] = max(f['source_age_ns'] for f in observed['cloud_mapping'])/1e9
            metrics['cloud.maximum_conversion_error_m'] = max(f['maximum_conversion_difference_m'] for f in observed['cloud_mapping'])
        condition = request.get('case', request.get('condition'))
        trials.append({'id': trial_id, 'condition': request['variant']+'-'+condition,
            'seed': request['seed'], 'role': 'construction', 'settling_s': request['warmup_sim_s'],
            'measurement_s': request['iterations']/1000-request['warmup_sim_s'], 'metrics': metrics,
            'capture_revision': record['source_revision'], 'original_request': request,
            'source_manifest_sha256': record['source_manifest_sha256'],
            'metric_provenance': 'Pinned independent family checker, full original construction window; no temporal fit or pilot relabeling.',
            'original_checker_output_sha256': hashlib.sha256(record['checker_stdout'].encode()).hexdigest()})
    return {'schema_version': 1, 'purpose': 'reference-only', 'scientific_claim': 'blocked',
        'archive_sha256': ANALYSIS_SHA, 'analysis': 'descriptive re-import of immutable oracle output; not fresh capture',
        'original_attempts': report['attempt_ledger'], 'historical_ledgers': report['history'], 'trials': trials,
        'unimplemented_metrics': ['W complete trajectory equivalence, IMU noise, scan strata',
                                  'J periodic motion equivalence, event-specific transient calibration',
                                  'P noise distribution, color/occlusion equivalence and boundary strata'],
        'metric_limit': 'Named scalar descriptors are not the complete registered metric family.'}
