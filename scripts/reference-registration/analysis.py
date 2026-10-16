"""Independent Newtonian oracle over immutable original reference evidence."""
import json
import math
from pathlib import PurePosixPath
import statistics
import tarfile
from contract import ARCHIVE_SHA, CAPTURE_REVISION, diagnostic, digest, need, decode, canonical, fields, integer, number


def read_archive(path):
    need(digest(path.read_bytes()) == ARCHIVE_SHA, 'archive differs from pinned complete original ledger')
    files = {}
    with tarfile.open(path, 'r:gz') as archive:
        for member in archive:
            name = PurePosixPath(member.name)
            need(not name.is_absolute() and '..' not in name.parts, 'unsafe archive path')
            if member.isdir():
                continue
            need(member.isfile() and member.name not in files, 'unsupported or duplicate archive member')
            files[member.name] = archive.extractfile(member).read()
    inventory = decode(files['archive-files.json'])
    need(set(files) == set(inventory) | {'archive-files.json'}, 'incomplete original member inventory')
    for name, expected in inventory.items():
        need(digest(files[name]) == expected, 'original member hash differs: ' + name)
    return files


def inspect(files, prefix, body):
    def value(name):
        return decode(files[prefix + '/' + name])
    manifest = value('manifest.json'); index = value('index.json')
    need(index['schema_version'] == 1 and len(index['manifests']) == 1, 'single-trial index required')
    reference = index['manifests'][0]; content = files[prefix + '/manifest.json']
    need(reference['path'] == 'manifest.json' and reference['sha256'] == digest(content) and reference['bytes'] == len(content), 'manifest index differs')
    paths = [entry['path'] for entry in manifest['artifacts']]
    actual = {name[len(prefix)+1:] for name in files if name.startswith(prefix + '/')} - {'manifest.json','index.json'}
    need(len(paths) == len(set(paths)) and set(paths) == actual, 'artifact inventory missing or duplicated')
    for entry in manifest['artifacts']:
        path = PurePosixPath(entry['path'])
        need(not path.is_absolute() and '..' not in path.parts, 'unsafe artifact path')
        integer(entry['bytes'], 'artifact bytes')
        content = files[prefix + '/' + entry['path']]
        need(len(content) == entry['bytes'] and digest(content) == entry['sha256'], 'artifact changed: ' + entry['path'])
    need(manifest['analysis']['sha256'] == digest(files[prefix + '/source/check.py']) == body['source']['capture_analyzer_sha256'], 'capture analyzer identity differs')
    for name, expected in body['profile']['assets'].items():
        need(digest(files[prefix + '/' + name]) == expected, 'captured profile input differs: ' + name)
    need(manifest['reference']['value']['profile_sha256'] == digest(files[prefix + '/profile.json']), 'manifest profile identity differs')
    need(manifest['reference']['value']['lock_sha256'] == digest(files[prefix + '/packages.lock.tsv']) == body['source']['package_lock_sha256'], 'package lock identity differs')
    need(digest(canonical(value('loaded-libraries.json'))) == body['source']['loaded_library_set_sha256'], 'loaded engine/plugin/dependency identities differ')
    state = value('source-state.json'); need(state['revision'] == body['source']['capture_revision'] and state['dirty_status'] == '', 'capture source is not frozen clean implementation')
    need(manifest['candidate']['revision'] == state['revision'] == manifest['analysis']['revision'], 'capture source revision differs')
    request = value('capture-request.json')
    need(request['trial_id'] == prefix == manifest['trial_id'] == manifest['evidence_id'], 'trial identity inconsistent')
    integer(request['seed'], 'trial seed', maximum=4294967295)
    need(manifest['execution']['seed'] == {'applicability':'required','value':request['seed']}, 'recorded seed differs')
    need(request['image'] == 'sha256:' + body['source']['image_sha256'], 'reference image differs')
    need(value('container-result.json')['status'] == 'completed' and integer(request['abort_after_steps'], 'abort_after_steps') == 0, 'trial did not complete')
    for process in value('container-exits.json'):
        need(type(process['status']) is int and process['status'] == 0, 'failed native process')
    effective = value('effective.json')
    number(effective['mass_kg'], 'effective mass'); number(effective['max_step_size_s'], 'effective step')
    integer(effective['max_contacts'], 'effective max contacts', 1)
    for component in effective['gravity_world_m_s2']:
        number(component, 'effective gravity')
    for key, expected in {'physics_engine':'gz-physics-dartsim-plugin','max_step_size_s':.001,'solver':'dantzig','collision_detector':'bullet','max_contacts':20,'gravity_world_m_s2':[0,0,-9.8],'mass_kg':1}.items():
        need(effective[key] == expected, 'effective native construction differs: ' + key)
    rows = [decode(line) for line in files[prefix + '/raw.jsonl'].splitlines()]
    need(len(rows) == 1200, 'missing observations; absent is not zero error')
    for i, row in enumerate(rows, 1):
        for key in ['iteration','sim_ns','dt_ns','entity','wall_monotonic_ns','schema_version']:
            integer(row[key], 'observation.' + key, 1)
        need(row['schema_version'] == 1 and row['iteration'] == i and row['sim_ns'] == i * 1000000 and row['dt_ns'] == 1000000, 'duplicate or missing sample identity')
        need(row['frame'] == 'world' and row['length_unit'] == 'm' and row['time_unit'] == 'ns' and row['velocity_unit'] == 'm/s' and row['contact_depth_unit'] == 'm' and row['contact_force_unit'] == 'N', 'observation units/frame differ')
        need(row['entity'] == effective['link_entity'], 'observation entity differs')
        for key, count in [('position',3),('linear_velocity',3),('quaternion_wxyz',4)]:
            need(type(row[key]) is list and len(row[key]) == count, 'measurement dimensions differ')
            for value_ in row[key]:
                number(value_, 'observation.' + key)
        need(type(row['contacts']) is list, 'missing contact observation')
        for contact in row['contacts']:
            fields(contact, ['collision1','collision1_id','collision2','collision2_id','points'], 'contact')
            need(contact['collision1'] == 'freefall_cube::body::collision' and contact['collision2'] == 'ground::body::collision', 'unexpected contact pair')
            for key in ['collision1_id','collision2_id']:
                integer(contact[key], 'contact.' + key, 1)
            need(type(contact['points']) is list and contact['points'], 'contact has no measured points')
            for point in contact['points']:
                fields(point, ['depth','force_raw','normal_raw','position'], 'contact point')
                number(point['depth'], 'contact.depth', 0)
                for key in ['force_raw','normal_raw','position']:
                    need(type(point[key]) is list and len(point[key]) == 3, 'contact vector dimension differs')
                    for component in point[key]:
                        number(component, 'contact.' + key)
        if i > 1:
            need(row['wall_monotonic_ns'] > rows[i-2]['wall_monotonic_ns'], 'wall clock regressed')
    observation = body['observation']; profile = value('profile.json')
    need([rows[0]['sim_ns']/1e9,rows[-1]['sim_ns']/1e9] == [observation['measurement_start_s'],observation['measurement_end_s']] == profile['sampling']['measurement_sim_s'], 'measurement window differs from observed data')
    need(number(request['settling_sim_s'], 'settling', 0) == observation['settling_s'] == profile['sampling']['settling_s'], 'settling window differs')
    need(integer(request['planned_iterations'], 'planned iterations', 1) == len(rows) and number(request['planned_sim_s'], 'planned duration', 0) == rows[-1]['sim_ns']/1e9, 'planned simulation window incomplete')
    contact = next((r['sim_ns'] / 1e9 for r in rows if r['contacts']), None)
    need(contact is not None, 'ground contact absent')
    selected = [r for r in rows if r['sim_ns'] / 1e9 < min(contact, math.sqrt(3.6 / 9.8))]
    need(selected, 'no precontact samples; absent is not zero error')
    errors = [r['position'][2] - (2 - 4.9 * (r['sim_ns'] / 1e9) ** 2) for r in selected]
    return {'samples': len(rows), 'precontact_samples': len(selected), 'seed': request['seed'], 'settling_s': request['settling_sim_s'], 'measured_duration_s': rows[-1]['sim_ns']/1e9 - observation['settling_s'], 'measurement_sim_s': [rows[0]['sim_ns'] / 1e9, rows[-1]['sim_ns'] / 1e9], 'metrics': {'mean_z_error': statistics.mean(errors), 'rms_z_error': math.sqrt(statistics.mean(e * e for e in errors)), 'max_abs_z_error': max(map(abs, errors))}}


def analyze(files, body, diagnostics):
    need(digest(files['index.json']) == body['source']['ledger_index_sha256'], 'complete original ledger index differs')
    index = decode(files['index.json']); trials = []; analyzed = []
    need(index['schema_version'] == 1, 'unsupported original evidence schema')
    ids = set()
    for entry in index['manifests']:
        content = files[entry['path']]
        need(digest(content) == entry['sha256'] and len(content) == entry['bytes'], 'original manifest hash differs')
        manifest = decode(content); prefix = entry['path'].split('/')[0]
        need(manifest['trial_id'] not in ids, 'duplicate trial identity'); ids.add(manifest['trial_id'])
        result = decode(files[prefix + '/container-result.json'])
        record = {'id': prefix, 'original_result': manifest['result'], 'original_reason': manifest['result_reason'], 'original_manifest_sha256': entry['sha256'], 'capture_revision': manifest['candidate']['revision'], 'analysis': None, 'exclusion': None}
        if result['status'] != 'completed':
            record['exclusion'] = body['exclusions']['aborted' if result['status'] == 'aborted' else 'failed']
        elif manifest['result'] == 'fail':
            record['exclusion'] = body['exclusions']['failed']
        elif manifest['candidate']['revision'] != CAPTURE_REVISION:
            record['exclusion'] = body['exclusions']['exploratory']
        else:
            record['analysis'] = inspect(files, prefix, body); analyzed.append(record)
        trials.append(record)
    need(len(trials) == 8, 'full original failure ledger required')
    allowed = set(body['trial_plan']['independent_seeds']) | {body['trial_plan']['repeat_seed']}
    need(all(t['analysis']['seed'] in allowed for t in analyzed), 'unregistered observed seed in completed original trial')
    repeats = sum(t['analysis']['seed'] == body['trial_plan']['repeat_seed'] for t in analyzed)
    independent = [t for t in analyzed if t['analysis']['seed'] in body['trial_plan']['independent_seeds']]
    need(len({t['analysis']['seed'] for t in independent}) == len(independent), 'duplicate independent calibration seed')
    if len(independent) < body['calibration_contract']['independent_trials_min']:
        diagnostics.append(diagnostic('pilot_independent_count', 'At least ten independently seeded complete trials per configuration/condition are required.'))
    if repeats < max(body['calibration_contract']['fixed_seed_repeats_min'],body['trial_plan']['repeat_count']):
        diagnostics.append(diagnostic('pilot_repeat_count', 'At least three complete fixed-seed repeats are required.'))
    if any(t['analysis']['measured_duration_s'] < body['calibration_contract']['measured_duration_s_min'] for t in analyzed):
        diagnostics.append(diagnostic('pilot_duration', 'Original 1.2-second observations are not a 60-second measured pilot after settling.'))
    need(analyzed, 'no complete trials for the frozen capture implementation')
    metrics = {m['id']: {'count': len(analyzed), 'sample_unit': 'whole-trial-fixed-seed-repeat', 'estimate': statistics.mean(t['analysis']['metrics'][m['id']] for t in analyzed), 'uncertainty': None, 'outcome': 'blocked', 'trial_estimates': {t['id']: t['analysis']['metrics'][m['id']] for t in analyzed}} for m in body['metrics']}
    return {'schema_version': 1, 'kind': 'rosm.reference-analysis', 'integrity': 'valid', 'complete_ledger_verified': True, 'construction': 'valid_for_selected_original_trials', 'analysis': 'descriptive', 'calibration': 'incomplete', 'scientific_claim': 'blocked', 'analyzed_trial_ids': [t['id'] for t in analyzed], 'trials': trials, 'pilot': {'independent_seed_trials': len(independent), 'fixed_seed_repeats': repeats}, 'metrics': metrics, 'diagnostics': diagnostics}
