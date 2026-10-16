"""Versioned registration contract. Hash identity is not human authentication."""
import hashlib
import json
import math
import re
from statistics import NormalDist
from urllib.parse import urlparse
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ARCHIVE_SHA = '9ab78192fe138b006f4d1ff8adc859cd403ca20ef7ba62a8dfe1b35bb121f21f'
CAPTURE_REVISION = '0937bc15a6b25e7e3bd30c096fab70c0f0d77af9'
FORMULAS = {
    'mean_z_error': 'mean(z_observed - (2 - 4.9*t*t)); t < min(first_contact, sqrt(3.6/9.8))',
    'rms_z_error': 'sqrt(mean((z_observed - (2 - 4.9*t*t))**2)); t < min(first_contact, sqrt(3.6/9.8))',
    'max_abs_z_error': 'max(abs(z_observed - (2 - 4.9*t*t))); t < min(first_contact, sqrt(3.6/9.8))',
}

def digest(data):
    return hashlib.sha256(data).hexdigest()

def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()

def identity(body):
    return digest(canonical(body))

def pairs(items):
    result = {}
    for key, value in items:
        need(key not in result, 'duplicate JSON key: ' + key)
        result[key] = value
    return result

def decode(text):
    def invalid(value):
        raise ValueError('nonfinite JSON constant: ' + value)
    return json.loads(text, object_pairs_hook=pairs, parse_constant=invalid)

def load(path):
    return decode(Path(path).read_text())

def fields(value, keys, path):
    need(type(value) is dict and set(value) == set(keys), 'missing or unknown fields at ' + path)

def number(value, path, minimum=None):
    try:
        finite = type(value) in (int, float) and math.isfinite(value)
    except OverflowError:
        finite = False
    need(finite, 'finite typed number required at ' + path)
    need(minimum is None or value >= minimum, 'number below minimum at ' + path)
    return value

def integer(value, path, minimum=0, maximum=None):
    need(type(value) is int and value >= minimum and (maximum is None or value <= maximum), 'integer out of range at ' + path)
    return value

def text(value, path):
    need(type(value) is str and bool(value.strip()), 'nonempty text required at ' + path)

def sha(value, path):
    need(type(value) is str and re.fullmatch('[0-9a-f]{64}', value) is not None, 'SHA256 required at ' + path)

def seeds(value, path):
    need(type(value) is list, 'seed list required at ' + path)
    for seed in value:
        integer(seed, path, maximum=4294967295)
    need(len(set(value)) == len(value), 'duplicate seeds at ' + path)
    return set(value)

def save(path, value):
    with Path(path).open('x') as stream:
        stream.write(json.dumps(value, indent=2, allow_nan=False) + '\n')

def need(condition, message):
    if not condition:
        raise ValueError(message)

def analyzer_sources():
    return {name: digest((HERE / name).read_bytes()) for name in ['cli.py', 'contract.py', 'analysis.py']}

def source_profile():
    folder = REPO / 'fixtures/reference/freefall'
    return {name: digest((folder / name).read_bytes()) for name in ['profile.json', 'world.sdf', 'oracle.json', 'engine-contract.json']}

def asset_map(value, label):
    need(type(value) is dict and value, 'nonempty asset hash map required at ' + label)
    for name, expected in value.items():
        text(name, label + ' path'); path = Path(name)
        need(not path.is_absolute() and '..' not in path.parts and path.as_posix() == name, 'unsafe or noncanonical asset path')
        sha(expected, label + '.' + name)

def verify_assets(mapping, root):
    for name, expected in mapping.items():
        path = root / name
        need(path.resolve().is_relative_to(root.resolve()) and not path.is_symlink(), 'unsafe asset path')
        need(digest(path.read_bytes()) == expected, 'asset hash differs: ' + name)

def diagnostic(code, message, path='registration'):
    return {'code': code, 'path': path, 'message': message}

def template():
    body = {
        'purpose': 'reference-only', 'supersedes': None,
        'source': {'archive_sha256': ARCHIVE_SHA, 'capture_revision': CAPTURE_REVISION, 'ledger_index_sha256': '839a459bdf04f2789655d672254d37feab7aebcec2ee7a0828145dc6123e0776', 'capture_analyzer_sha256': 'bcf295b51469b35f0aa85455c6920413de9c2996d8ddfe5d7da8e710b2a3b3fb', 'package_lock_sha256': 'b63a7373c69e8d6d531f511e445b2af1075a5911054e8963e77bfcf10b0fae47', 'loaded_library_set_sha256': '715538845576f2c0525e5cd2ba3b95d7975e9143d55d1eecf97e3a375e9e1ca5', 'image_sha256': 'c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3'},
        'profile': {'id': 'S2-independent-freefall-v1', 'configuration': 'cube-0.4m-1kg', 'condition': 'gravity-freefall', 'assets': source_profile()},
        'analyzer': {'id': 'freefall-registration-v1', 'sources': analyzer_sources()},
        'observation': {'frame': 'world', 'length_unit': 'm', 'time_unit': 's', 'sample_unit': 'whole-trial', 'step_ns': 1000000, 'settling_s': 0, 'measurement_start_s': .001, 'measurement_end_s': 1.2, 'alignment': 'absolute-simulation-time-no-fit', 'precision': 'native-double-json-17-significant-digits'},
        'trial_plan': {'independent_seeds': [], 'repeat_seed': 39, 'repeat_count': 3, 'held_out_seeds': [], 'previously_exposed_seeds': [39]},
        'calibration_contract': {'independent_trials_min': 10, 'fixed_seed_repeats_min': 3, 'measured_duration_s_min': 60, 'sample_unit': 'whole-trial', 'alpha': .05, 'power_min': .9},
        'multiplicity': {'method': 'holm', 'family': list(FORMULAS), 'power_planning': 'bonferroni-worst-case'},
        'exclusions': {'failed': 'retain; no metric estimate from failed execution or original failed comparison', 'aborted': 'retain; incomplete planned window', 'exploratory': 'retain; capture source differs from frozen clean implementation'},
        'metrics': [{'id': key, 'formula': formula, 'unit': 'm', 'frame': 'world', 'sample_unit': 'whole-trial', 'engineering_limit': None, 'margin': None, 'anticipated_effect': None, 'design': None} for key, formula in FORMULAS.items()],
    }
    return {'schema_version': 1, 'kind': 'rosm.reference-registration', 'registration_id': identity(body), 'body': body, 'approval_claims': []}

def validate(registration, generic=False):
    fields(registration, ['schema_version','kind','registration_id','body','approval_claims'], 'registration')
    integer(registration['schema_version'], 'schema_version', 1, 1)
    need(registration['kind'] == 'rosm.reference-registration', 'unsupported registration kind')
    body = registration['body']; baseline = template()['body']
    fields(body, baseline, 'body'); sha(registration['registration_id'], 'registration_id')
    need(registration['registration_id'] == identity(body), 'registration identity changed')
    need(body['purpose'] in ['reference-only','synthetic'], 'candidate-derived or unsupported provenance')
    if body['supersedes'] is not None:
        sha(body['supersedes'], 'supersedes')
    fields(body['source'], baseline['source'], 'source')
    for key, value in body['source'].items():
        if key == 'capture_revision':
            need(type(value) is str and re.fullmatch('[0-9a-f]{40}', value) is not None, 'Git source revision required')
        else:
            sha(value, 'source.' + key)
    fields(body['profile'], baseline['profile'], 'profile')
    for key in ['id','configuration','condition']:
        text(body['profile'][key], 'profile.' + key)
    asset_map(body['profile']['assets'], 'profile.assets')
    fields(body['analyzer'], baseline['analyzer'], 'analyzer')
    text(body['analyzer']['id'], 'analyzer.id'); asset_map(body['analyzer']['sources'], 'analyzer.sources')
    if not generic:
        need(body['source'] == baseline['source'], 'source identity differs from pinned original ledger')
        need(body['profile'] == baseline['profile'], 'profile identity or assets differ')
        need(body['analyzer'] == baseline['analyzer'], 'analyzer source identity differs')
    observation = body['observation']; fields(observation, baseline['observation'], 'observation')
    for key in ['frame','length_unit','time_unit','sample_unit','alignment','precision']:
        text(observation[key], 'observation.' + key)
        if not generic:
            need(observation[key] == baseline['observation'][key], 'unsupported observation ' + key)
    need(observation['sample_unit'] == 'whole-trial' and observation['time_unit'] == 's', 'whole-trial sampling and seconds for declared windows required')
    integer(observation['step_ns'], 'step_ns', 1)
    need(generic or observation['step_ns'] == 1000000, 'unsupported observation step')
    for key in ['settling_s','measurement_start_s','measurement_end_s']:
        number(observation[key], key, 0)
    need(observation['measurement_end_s'] > observation['measurement_start_s'] >= observation['settling_s'], 'incoherent settling/measurement window')
    plan = body['trial_plan']; fields(plan, baseline['trial_plan'], 'trial_plan')
    independent = seeds(plan['independent_seeds'], 'independent_seeds')
    held = seeds(plan['held_out_seeds'], 'held_out_seeds')
    exposed = seeds(plan['previously_exposed_seeds'], 'previously_exposed_seeds')
    repeat = integer(plan['repeat_seed'], 'repeat_seed', maximum=4294967295)
    integer(plan['repeat_count'], 'repeat_count', 3)
    need(not independent & held and repeat not in independent | held and not exposed & held, 'calibration, repeat or exposed seeds overlap held-out data')
    need(generic or 39 in exposed, 'original exposed seed must remain recorded')
    policy = body['calibration_contract']; fields(policy, baseline['calibration_contract'], 'calibration_contract')
    integer(policy['independent_trials_min'], 'independent_trials_min', 10)
    integer(policy['fixed_seed_repeats_min'], 'fixed_seed_repeats_min', 3)
    number(policy['measured_duration_s_min'], 'measured_duration_s_min', 60)
    need(policy['sample_unit'] == 'whole-trial', 'whole-trial sampling/resampling required')
    need(number(policy['alpha'], 'alpha') == .05, 'alpha must be 0.05')
    need(.9 <= number(policy['power_min'], 'power_min') < 1, 'power target must be at least 90 percent and below one')
    fields(body['exclusions'], baseline['exclusions'], 'exclusions')
    need(body['exclusions'] == baseline['exclusions'], 'unsupported exclusion rule; original failed/aborted/exploratory records must remain')
    metrics = body['metrics']; need(type(metrics) is list and metrics, 'nonempty metric family required')
    ids = []; diagnostics = [diagnostic('approval_unverified', 'This CLI verifies no human identity or approval; approval claims cannot authorize scientific publication.')]
    if len(independent) < policy['independent_trials_min']:
        diagnostics.append(diagnostic('independent_plan_incomplete', 'The seed plan does not cover the minimum independent pilot count.'))
    if not held:
        diagnostics.append(diagnostic('held_out_plan_missing', 'No held-out validation seeds registered.'))
    if generic:
        diagnostics.append(diagnostic('draft_only', 'Generic draft validation checks declared structure and supplied files; no raw-data importer, source ledger verification or scientific approval is implied.'))
    for metric in metrics:
        fields(metric, baseline['metrics'][0], 'metric'); key = metric['id']
        text(key, 'metric.id'); need(key not in ids, 'duplicate metric identity'); ids.append(key)
        text(metric['formula'], 'metric.formula'); text(metric['unit'], 'metric.unit')
        supported = key in FORMULAS and metric['formula'] == FORMULAS[key]
        if not supported:
            need(generic, 'unsupported metric formula')
            diagnostics.append(diagnostic('unsupported_metric_method', 'Formula is retained as a proposal; this analyzer cannot compute or approve this metric.', key))
        need(metric['frame'] == observation['frame'] and metric['sample_unit'] == 'whole-trial', 'metric units/frame/sample unit differ')
        need(generic or metric['unit'] == 'm', 'metric units/frame/sample unit differ')
        if supported:
            need(metric['unit'] == 'm' and metric['frame'] == 'world', 'supported freefall metric requires world frame and meters')
        limit = metric['engineering_limit']
        if limit is None:
            diagnostics.append(diagnostic('engineering_limit_missing', 'Application-derived limit and owner acceptance absent.', key))
        else:
            fields(limit, ['max_abs','requirement','rationale','origin'], 'engineering_limit')
            number(limit['max_abs'], 'engineering_limit.max_abs', 0)
            text(limit['requirement'], 'requirement'); text(limit['rationale'], 'rationale')
            need(limit['origin'] == 'application', 'engineering limit must be application-derived')
        margin = metric['margin']
        if margin is None:
            diagnostics.append(diagnostic('margin_missing', 'No proposed numerical margin registered.', key))
        else:
            number(margin, 'margin', 0)
            need(limit is None or margin <= limit['max_abs'], 'margin looser than engineering limit')
            if margin == 0:
                diagnostics.append(diagnostic('zero_margin_empty_interior', 'Explicit zero margin is present; no anticipated effect can lie strictly inside it.', key))
        effect = metric['anticipated_effect']
        if effect is None:
            diagnostics.append(diagnostic('effect_missing', 'Justified anticipated true discrepancy absent.', key))
        else:
            fields(effect, ['value','justification'], 'anticipated_effect'); number(effect['value'], 'anticipated_effect.value'); text(effect['justification'], 'effect justification')
            need(margin is None or margin == 0 or abs(effect['value']) < margin, 'anticipated effect must lie strictly inside margin')
        design = metric['design']
        if design is None:
            diagnostics.append(diagnostic('power_design_missing', 'No supported power design and variance assumptions supplied.', key))
        else:
            fields(design, ['method','trial_count','sigma','variance_justification','assumptions','assumption_assessment','sensitivity'], 'design')
            text(design['method'], 'design.method')
            if design['method'] != 'normal-known-sigma-tost':
                need(generic, 'unsupported design method')
                diagnostics.append(diagnostic('unsupported_power_method', 'The proposed power method is not implemented; no power result is accepted.', key))
            integer(design['trial_count'], 'design.trial_count', 2, 1000000000)
            need(number(design['sigma'], 'design.sigma', 0) > 0, 'sigma must be positive; zero estimated repeatability is not known variance')
            text(design['variance_justification'], 'variance justification'); text(design['assumptions'], 'distribution assumptions')
            if design['assumption_assessment'] is None:
                diagnostics.append(diagnostic('assumptions_unassessed', 'Normality, independence and known variance have not been assessed.', key))
            else:
                text(design['assumption_assessment'], 'assumption assessment')
            need(type(design['sensitivity']) is list, 'sensitivity list required')
            for scenario in design['sensitivity']:
                fields(scenario, ['effect','sigma','justification'], 'sensitivity')
                number(scenario['effect'], 'sensitivity.effect'); need(number(scenario['sigma'], 'sensitivity.sigma', 0) > 0, 'sensitivity sigma must be positive'); text(scenario['justification'], 'sensitivity justification')
            if not any(x['effect'] != 0 for x in design['sensitivity']) or not any(x['sigma'] != design['sigma'] for x in design['sensitivity']):
                diagnostics.append(diagnostic('sensitivity_missing', 'Nonzero effects and variance uncertainty must both be examined.', key))
            if len(held) < design['trial_count']:
                diagnostics.append(diagnostic('held_out_plan_incomplete', 'Held-out seed list does not cover the design trial count.', key))
    multiplicity = body['multiplicity']; fields(multiplicity, baseline['multiplicity'], 'multiplicity')
    need(multiplicity['method'] == 'holm' and multiplicity['power_planning'] == 'bonferroni-worst-case', 'unsupported multiplicity method')
    need(type(multiplicity['family']) is list and len(multiplicity['family']) == len(set(multiplicity['family'])) and set(multiplicity['family']) == set(ids), 'multiplicity family differs from registered metrics')
    need(type(registration['approval_claims']) is list, 'approval claims must be a list')
    claims = {}
    for claim in registration['approval_claims']:
        fields(claim, ['role','reviewer','decision','registration_id','evidence_url','synthetic'], 'approval claim')
        role = claim['role']; need(role in ['owner','calibration-author','independent-reviewer'] and role not in claims, 'unknown or duplicate approval role')
        text(claim['reviewer'], 'reviewer'); need(claim['decision'] == 'claimed-approval', 'approval is only an unverified claim')
        need(claim['registration_id'] == registration['registration_id'], 'approval claim binds a different registration')
        text(claim['evidence_url'], 'approval evidence URL')
        url = urlparse(claim['evidence_url']); need(url.scheme == 'https' and bool(url.netloc), 'approval evidence URL required')
        need(type(claim['synthetic']) is bool, 'synthetic approval marker must be boolean')
        need(not claim['synthetic'] or body['purpose'] == 'synthetic', 'synthetic approval requires synthetic registration')
        claims[role] = claim['reviewer']
    if 'independent-reviewer' in claims:
        need(claims['independent-reviewer'] not in [claims.get('owner'),claims.get('calibration-author')], 'independent reviewer must be another person')
    for role in ['owner','calibration-author','independent-reviewer']:
        diagnostics.append(diagnostic(role + '_approval_missing' if role not in claims else role + '_approval_unverified', 'Required human role has no independently verified approval: ' + role))
    if body['purpose'] == 'synthetic':
        diagnostics.append(diagnostic('synthetic_only', 'Synthetic fixture cannot be published as real scientific evidence.'))
    power = power_planning(body)
    for key, value in power['metrics'].items():
        if value['conditional_power'] is not None and value['conditional_power'] < policy['power_min']:
            diagnostics.append(diagnostic('power_below_target', 'Computed conditional equivalence power is below the registered target.', key))
    if power['joint_power_lower_bound'] is not None and power['joint_power_lower_bound'] < policy['power_min']:
        diagnostics.append(diagnostic('joint_power_below_target', 'Conservative whole-family power bound is below target.'))
    return body, diagnostics, power

def normal_power(margin, effect, sigma, count, alpha):
    """P(-margin+z*SE < mean < margin-z*SE), mean~N(effect, SE^2)."""
    if margin == 0:
        return 0.0
    normal = NormalDist(); se = sigma / math.sqrt(count); z = normal.inv_cdf(1 - alpha)
    need(math.isfinite(se) and se > 0, 'power design standard error outside supported numeric range')
    lower, upper = -margin + z * se, margin - z * se
    return max(0.0, normal.cdf((upper - effect) / se) - normal.cdf((lower - effect) / se)) if upper > lower else 0.0


def power_planning(body):
    family_size = len(body['metrics']); alpha = body['calibration_contract']['alpha'] / family_size
    metrics = {}
    for metric in body['metrics']:
        design, margin, effect = metric['design'], metric['margin'], metric['anticipated_effect']
        entry = {'conditional_power': None, 'sensitivity': [], 'method': None, 'alpha_for_planning': alpha, 'margin_status': 'missing' if margin is None else 'explicit-zero' if margin == 0 else 'proposed-unapproved'}
        supported = metric['id'] in FORMULAS and metric['formula'] == FORMULAS[metric['id']]
        if supported and design is not None and design['method'] == 'normal-known-sigma-tost' and margin is not None and effect is not None:
            entry.update(method=design['method'], conditional_power=normal_power(margin, effect['value'], design['sigma'], design['trial_count'], alpha), trial_count=design['trial_count'], sigma=design['sigma'], anticipated_effect=effect['value'])
            for scenario in design['sensitivity']:
                entry['sensitivity'].append({**scenario, 'conditional_power': normal_power(margin, scenario['effect'], scenario['sigma'], design['trial_count'], alpha)})
        metrics[metric['id']] = entry
    values = [v['conditional_power'] for v in metrics.values()]
    return {'metrics': metrics, 'joint_power_lower_bound': max(0, 1 - sum(1 - p for p in values)) if all(p is not None for p in values) else None, 'multiplicity': 'Holm registered; planning uses conservative alpha/family-size thresholds and union bound for all-metric power', 'assumptions': 'Conditional planning only: independent normal whole-trial differences with specified known sigma. Not an empirical uncertainty estimate or proof of the variance assumptions; no scientific approval is inferred.'}
