#!/usr/bin/env python3
"""Reference-only pilot preparation; every scientific claim remains blocked."""
import argparse
import hashlib
import json
import math
import statistics
from pathlib import Path
import sys
sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def save(path, value):
    with path.open('x') as stream:
        json.dump(value, stream, indent=2, allow_nan=False)
        stream.write('\n')


def make_plan(version=2):
    need(version in (2,3), 'unsupported plan version')
    remaining = json.loads((ROOT/'docs/validation/construction-freeze-2026-10-16/remaining-calibration.json').read_text())
    conditions = []
    prior_seeds = set()
    if version == 3:
        for prior in make_plan(2)['conditions']:
            prior_seeds.update(t['seed'] for t in prior['trials'])
            prior_seeds.update(int.from_bytes(hashlib.sha256(('phase2-pilot-v1/'+prior['id']+'/'+str(i)).encode()).digest()[:4], 'big') for i in range(11))
    for variant, cases in remaining['conditions'].items():
        if variant == 'resource':
            continue
        family = {'W': 'wheeled', 'J': 'mechanism', 'P': 'perception'}[variant[0]]
        for case in cases:
            key = variant+'-'+case
            # Deterministic, declared proposal; no held-out seeds are exposed here.
            seeds = [int.from_bytes(hashlib.sha256(('phase2-pilot-v'+str(version)+'/'+key+'/'+str(i)).encode()).digest()[:4], 'big') % (2**31) for i in range(11)]
            known = {39,40,41,43,101,102,110,111,201,202,210,211,411,412,413,4101,4102,4103,4104,4105,4111,4112,4113,4114,4115,4201,4202,4211,4212,4221,2711151842}
            known |= prior_seeds
            need(not set(seeds) & known and len(set(seeds)) == 11, 'seed proposal collides with exposed seeds')
            trials = [{'id': key+'-independent-'+str(i+1).zfill(2), 'seed': seed, 'role': 'independent'} for i, seed in enumerate(seeds[:10])]
            trials += [{'id': key+'-repeat-'+str(i+1).zfill(2), 'seed': seeds[10], 'role': 'fixed-seed-repeat'} for i in range(3)]
            periodic = case == 'motion' and family in ('wheeled', 'mechanism')
            executable = periodic or version == 3
            conditions.append({'id': key, 'variant': variant, 'family': family, 'condition': case,
                'executable': executable, 'settling_s': 20 if periodic else 0 if version == 3 else None,
                'measurement_s': 60, 'alignment': 'absolute simulation time; (20,80] for periodic motion, (0,60] for transient version3; no fitted shift' if version == 3 else 'absolute simulation time; (20,80] seconds for periodic motion; no fitted shift',
                'design_status': 'provisional reference-only; not human approved',
                'design_reason': 'One full W command cycle / two full J command cycles before three/six measured cycles.' if periodic else 'Zero settling preserves initial one-shot event; all 60 s retained; early event and late rest are separate within-trial descriptors.' if version == 3 else 'Event start/reset and settling must be specified without excluding the one-shot contact, freefall, pendulum or occluder event.',
                'held_out_seeds': None, 'trials': trials})
    assets = {str(p.relative_to(ROOT)): digest(p) for family in ('wheeled','mechanism','perception') for p in sorted((ROOT/'fixtures/reference'/family).rglob('*')) if p.is_file()}
    pins = json.loads((ROOT/'scripts/reference-construction/accepted-assets.json').read_text())['files']
    for name, value in assets.items():
        need(value == pins[name.removeprefix('fixtures/reference/')], 'frozen construction asset changed: '+name)
    return {'schema_version': 1, 'kind': 'rosm.reference-pilot-plan-v'+str(version), 'scientific_claim': 'blocked',
        'approvals': [], 'engineering_limits': None, 'margins': None, 'anticipated_effects': None,
        'power_design': None, 'multiplicity_proposal': 'Holm within each full profile metric family; no evaluated equivalence',
        'previously_exposed_seeds': sorted(known), 'seed_api_limit': 'Pinned gz sim Ruby bridge requires nonnegative signed int32; v1 failure retained.',
        'minimum_independent': 10, 'minimum_fixed_repeats': 3, 'sample_unit': 'whole-trial',
        'assets_sha256': assets, 'conditions': conditions}


def need(condition, message):
    if not condition:
        raise ValueError(message)


def number(value):
    need(type(value) in (int, float) and math.isfinite(value), 'finite numeric observation required')
    return value


def summarize(data):
    need(data['purpose'] in ('synthetic', 'reference-only'), 'unsupported purpose')
    grouped = {}; ids = set()
    for trial in data['trials']:
        need(trial['id'] not in ids, 'duplicate trial id'); ids.add(trial['id'])
        need(type(trial['seed']) is int and 0 <= trial['seed'] < 2**32, 'uint32 seed required')
        need(trial['role'] in ('independent', 'fixed-seed-repeat', 'construction'), 'unsupported trial role')
        need(number(trial['settling_s']) >= 0 and number(trial['measurement_s']) > 0, 'invalid window')
        need(bool(trial['metrics']), 'missing metrics')
        for value in trial['metrics'].values():
            number(value)
        grouped.setdefault(trial['condition'], []).append(trial)
    groups = {}
    for condition, trials in grouped.items():
        summary = {}; independent = []; repeats = []
        need(len({t.get('protocol_sha256') for t in trials}) == 1, 'capture protocol differs within condition')
        need(len({(t['settling_s'], t['measurement_s']) for t in trials}) == 1, 'measurement windows differ within condition')
        for role in ('independent', 'fixed-seed-repeat', 'construction'):
            selected = [t for t in trials if t['role'] == role]
            if role == 'independent':
                independent = selected
                need(len({t['seed'] for t in selected}) == len(selected), 'duplicate independent seed')
            if role == 'fixed-seed-repeat':
                repeats = selected
                need(len({t['seed'] for t in selected}) <= 1, 'fixed repeats have different seeds')
            metrics = {}
            if selected:
                names = set(selected[0]['metrics'])
                need(all(set(t['metrics']) == names for t in selected), 'metric family changed between trials')
                need(len({(t['settling_s'], t['measurement_s']) for t in selected}) == 1, 'measurement windows differ')
                for name in sorted(names):
                    values = [t['metrics'][name] for t in selected]
                    metrics[name] = {'count': len(values), 'mean': statistics.mean(values),
                        'sample_sd': statistics.stdev(values) if len(values) > 1 else None,
                        'min': min(values), 'max': max(values), 'confidence_interval': None,
                        'uncertainty_note': 'Between-whole-trial descriptive dispersion only; no validated sampling model or equivalence bounds.'}
            summary[role] = {'trial_ids': [t['id'] for t in selected], 'metrics': metrics}
        need(not ({t['seed'] for t in independent} & {t['seed'] for t in repeats}), 'independent and repeat seeds overlap')
        summary['pilot_minima_met'] = len(independent) >= 10 and len(repeats) >= 3 and all(t['measurement_s'] >= 60 for t in independent+repeats)
        groups[condition] = summary
    return {'schema_version': 1, 'purpose': data['purpose'], 'scientific_claim': 'blocked',
        'provenance': 'Describes supplied trial estimates; this command alone does not authenticate capture or approvals.',
        'sample_unit': 'whole-trial', 'groups': groups, 'source_trials': data['trials']}


def capture(plan_path, trial_id, output, dry_run):
    plan = json.loads(plan_path.read_text())
    version = 3 if plan.get('kind') == 'rosm.reference-pilot-plan-v3' else 2
    need(plan == make_plan(version), 'plan differs from versioned provisional design')
    matches = [(c,t) for c in plan['conditions'] for t in c['trials'] if t['id'] == trial_id]
    need(len(matches) == 1, 'unknown trial')
    condition, trial = matches[0]
    need(condition['executable'], 'condition needs reviewed event/settling protocol before capture')
    family = condition['family']; variant = condition['variant']; case = condition['condition']
    settling = condition['settling_s']; iterations = (settling+60)*1000
    request = {'variant': variant, 'condition' if family == 'perception' else 'case': case, 'seed': trial['seed'], 'planned_iterations': iterations,
        'iterations': iterations, 'aborted': False, 'warmup_sim_s': settling, 'transport_warmup_paused_wall_s': 2,
        'pilot': {'version': version, 'trial_id': trial_id, 'role': trial['role'], 'plan_sha256': digest(plan_path),
                  'settling_s': settling, 'measurement_s': 60, 'window': '('+str(settling)+','+str(settling+60)+'] simulation seconds',
                  'design_status': 'provisional; no scientific approval'}}
    if version == 3:
        request['engine_wall_timeout_s'] = 1800
    if dry_run:
        print(json.dumps({'request': request, 'scientific_claim': 'blocked'})); return 0
    sys.path.insert(0, str(ROOT/'scripts'))
    from reference_common.capture import run_attempt
    assets = ROOT/'fixtures/reference'/family
    return run_attempt(family_dir=ROOT/'scripts'/(family+'-reference'), output=output,
        assets={'world.sdf': assets/(variant+'-'+case+'.sdf'), 'profile.json': assets/(variant+('-'+case if family == 'perception' else '')+'.json'),
                'engine-contract.json': assets/'engine-contract.json', 'pilot-plan.json': plan_path,
                'pilot-driver.py': Path(__file__).resolve()}, request=request,
        task='issue54', kind='reference-pilot-provisional-v'+str(version), timeout_s=1920 if version == 3 else 600)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    plan = commands.add_parser('plan'); plan.add_argument('--output', type=Path, required=True); plan.add_argument('--version', type=int, choices=(2,3), default=2)
    summary = commands.add_parser('summarize'); summary.add_argument('--input', type=Path, required=True); summary.add_argument('--output', type=Path, required=True)
    run = commands.add_parser('capture'); run.add_argument('--plan', type=Path, required=True); run.add_argument('--trial', required=True); run.add_argument('--output', type=Path, required=True); run.add_argument('--dry-run', action='store_true')
    frozen = commands.add_parser('import-construction'); frozen.add_argument('--archive', type=Path, required=True); frozen.add_argument('--output', type=Path, required=True)
    pilot = commands.add_parser('import-pilot'); pilot.add_argument('--capture', type=Path, required=True); pilot.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    try:
        if args.command == 'plan':
            save(args.output, make_plan(args.version))
        elif args.command == 'import-pilot':
            from pilot import analyze
            save(args.output, analyze(args.capture, ROOT, make_plan, need, digest))
        elif args.command == 'import-construction':
            from construction import import_archive
            data = import_archive(args.archive); data['summary'] = summarize(data)
            save(args.output, data)
        elif args.command == 'capture':
            return capture(args.plan, args.trial, args.output, args.dry_run)
        elif args.command == 'summarize':
            save(args.output, summarize(json.loads(args.input.read_text())))
    except (ValueError, OSError, KeyError) as error:
        print(json.dumps({'error': str(error), 'scientific_claim': 'blocked'}), file=sys.stderr)
        return 1
    return 0

if __name__ == '__main__':
    sys.exit(main())
