#!/usr/bin/env python3
"""Typed reference registration and bounded original-ledger analysis."""
import argparse
from pathlib import Path
import json
import sys
# Frozen analyzer execution must not add bytecode to its sealed source inventory.
sys.dont_write_bytecode = True
import datetime
import os
import platform
import shutil
import shlex
import subprocess
import time
import uuid
from contract import save, load, template, validate, asset_map, verify_assets, digest, need, identity, HERE, REPO, ARCHIVE_SHA
from analysis import read_archive, analyze, inspect


def artifact(root, path):
    data = path.read_bytes()
    return {'path':path.relative_to(root).as_posix(),'bytes':len(data),'sha256':digest(data),'media_type':'application/octet-stream'}


def write_result(output, archive, registration, report, started, wall_start):
    output.mkdir(parents=True, exist_ok=False)
    save(output / 'registration.json', registration); save(output / 'report.json', report)
    shutil.copyfile(archive, output / 'original-reference.tar.gz')
    (output / 'source').mkdir()
    for name in registration['body']['analyzer']['sources']:
        shutil.copyfile(HERE / name, output / 'source' / name)
    revision = subprocess.check_output(['git','rev-parse','HEAD'],cwd=REPO,text=True).strip()
    dirty = subprocess.check_output(['git','status','--short'],cwd=REPO,text=True)
    save(output / 'source-state.json', {'revision':revision,'dirty_status':dirty,'identity':'Exact executed analyzer source bytes are retained and bound by registration; Git state is recorded without relabeling.'})
    command = [sys.executable,*sys.argv]
    save(output / 'commands.json', {'argv':command,'source_archive_sha256':digest(archive.read_bytes())})
    save(output / 'environment.json', {'python':sys.version,'os':platform.platform(),'architecture':platform.machine(),'clock':'host Python monotonic; analysis wall time only, never pilot simulation duration'})
    save(output / 'processes.json', {'pid':os.getpid(),'parent_pid':os.getppid(),'role':'bounded reference analyzer, not simulator or native candidate'})
    save(output / 'exits.json', {'analysis_status':'completed_descriptive','cli_exit':2,'reason':'Scientific claim remains blocked'})
    lines = ['# Bounded reference analysis', '', 'Integrity: valid. Analysis: descriptive. Calibration: incomplete. Scientific claim: blocked.', '', '| Original trial | Original result | Derived use |', '|---|---|---|']
    for trial in report['trials']:
        lines.append('| ' + trial['id'] + ' | ' + trial['original_result'] + ' | ' + (trial['exclusion'] or 'one complete trial estimate') + ' |')
    lines += ['', 'Every failed, aborted and exploratory record remains in the unchanged original archive.', '', 'Diagnostics:', '']
    lines += ['- ' + d['code'] + ': ' + d['message'] for d in report['diagnostics']]
    (output / 'REPORT.md').write_text('\n'.join(lines) + '\n')
    try:
        memory = os.sysconf('SC_PHYS_PAGES') * os.sysconf('SC_PAGE_SIZE')
    except (ValueError, OSError):
        memory = int(subprocess.check_output(['/usr/sbin/sysctl','-n','hw.memsize'],text=True))
    missing = lambda reason: {'applicability':'not_applicable','reason':reason}
    manifest = {
        'schema_version':1,'evidence_id':'registration-analysis-' + uuid.uuid4().hex,'gate_id':'G4','case_id':'reference-registration-analysis','trial_id':'bounded-analysis-' + uuid.uuid4().hex,'stage':'feasibility',
        'claim_scope':'Typed registration and bounded reference analysis; candidate identifies analyzer only, not native simulation equivalence.', 'adaptation':'not_yet_assessed','adaptation_details':[], 'result':'blocked','result_reason':'Original ledger intact and descriptive analysis computed; pilot, engineering limits, scientific assumptions and human approvals remain incomplete or unverified.',
        'candidate':{'revision':revision,'artifact_sha256':registration['body']['analyzer']['sources']['analysis.py'],'lock_sha256':registration['body']['source']['package_lock_sha256']},
        'reference':{'applicability':'required','value':{'profile_id':registration['body']['profile']['id'],'profile_sha256':registration['body']['profile']['assets']['profile.json'],'lock_sha256':registration['body']['source']['package_lock_sha256']}},
        'registration':missing('Unapproved draft is retained as a typed artifact; no approved registration pointer is fabricated.'),'peer':missing('No separate LAN peer used by bounded reference analyzer.'),
        'host':{'os':platform.platform(),'arch':platform.machine(),'cpu':platform.processor() or platform.machine(),'memory_bytes':memory},
        'execution':{'started_at':started,'finished_at':datetime.datetime.now(datetime.timezone.utc).isoformat(),'clock':'Host monotonic processing duration; original simulation clock/windows are separately retained in report and source archive.','seed':missing('Analyzer has no random draw; all original trial seeds are retained.'),'commands_artifact':'commands.json','environment_artifact':'environment.json','process_inventory_artifact':'processes.json','exit_statuses_artifact':'exits.json','planned_duration_s':60,'observed_duration_s':time.monotonic()-wall_start,'exclusions':[t['id'] + ': ' + t['exclusion'] for t in report['trials'] if t['exclusion']]},
        'metrics':[{'id':key,'unit':'m','sample_unit':value['sample_unit'],'count':value['count'],'estimate':value['estimate'],'uncertainty':missing('Fixed-seed descriptive repeats do not establish independent-trial uncertainty.'),'registered_threshold':missing('Draft proposals are not approved scientific thresholds.'),'outcome':'blocked'} for key,value in report['metrics'].items()],
        'artifacts':[artifact(output,p) for p in sorted(output.rglob('*')) if p.is_file()],
        'analysis':{'revision':revision,'sha256':registration['body']['analyzer']['sources']['analysis.py'],'command':shlex.join(command)},'review':{'reviewer':'','decision':'pending','comment_url':''},
    }
    save(output / 'manifest.json', manifest)
    save(output / 'index.json', {'schema_version':1,'required_cases':['reference-registration-analysis'],'manifests':[artifact(output,output/'manifest.json')]})


def verify_result(root):
    index = load(root / 'index.json'); need(index['schema_version'] == 1 and len(index['manifests']) == 1, 'invalid derived index')
    def check(entry):
        relative = Path(entry['path']); path = root / relative
        need(not relative.is_absolute() and '..' not in relative.parts and not path.is_symlink() and path.resolve().is_relative_to(root.resolve()), 'unsafe derived artifact')
        data = path.read_bytes(); need(type(entry['bytes']) is int and len(data) == entry['bytes'] and digest(data) == entry['sha256'], 'derived artifact hash differs: ' + str(relative))
    check(index['manifests'][0]); need(index['manifests'][0]['path'] == 'manifest.json','unexpected derived manifest')
    manifest = load(root / 'manifest.json'); paths = [e['path'] for e in manifest['artifacts']]
    actual = {p.relative_to(root).as_posix() for p in root.rglob('*') if p.is_file()} - {'manifest.json','index.json'}
    need(len(paths) == len(set(paths)) and set(paths) == actual, 'derived inventory missing or duplicated')
    for entry in manifest['artifacts']:
        check(entry)
    need(digest((root/'original-reference.tar.gz').read_bytes()) == ARCHIVE_SHA, 'original ledger archive differs')
    registration = load(root/'registration.json'); need(identity(registration['body']) == registration['registration_id'], 'derived registration identity differs')
    sources = registration['body']['analyzer']['sources']; asset_map(sources, 'analyzer.sources')
    verify_assets(sources, root/'source')
    need(load(root/'report.json')['registration_id'] == registration['registration_id'], 'report uses a different registration')
    return {'integrity':'valid','scientific_claim':'blocked','scope':'Derived artifact integrity only; replay analysis separately and obtain actual scientific review.'}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    verify = commands.add_parser('verify-result'); verify.add_argument('result',type=Path)
    trial = commands.add_parser('inspect-trial'); trial.add_argument('trial', type=Path); trial.add_argument('--registration',type=Path,required=True)
    validation = commands.add_parser('validate'); validation.add_argument('registration', type=Path)
    generic = commands.add_parser('validate-draft'); generic.add_argument('registration', type=Path); generic.add_argument('--profile-root', type=Path, required=True); generic.add_argument('--analyzer-root', type=Path, required=True)
    draft = commands.add_parser('template'); draft.add_argument('--output', type=Path, required=True)
    run = commands.add_parser('analyze'); run.add_argument('--registration', type=Path, required=True); run.add_argument('--archive', type=Path, required=True); run.add_argument('--output', type=Path, required=True)
    args = parser.parse_args(); started = datetime.datetime.now(datetime.timezone.utc).isoformat(); wall_start = time.monotonic()
    try:
        if args.command == 'verify-result':
            print(json.dumps(verify_result(args.result),indent=2)); return 2
        if args.command == 'template':
            save(args.output, template()); return 0
        registration = load(args.registration); body, diagnostics, power = validate(registration, generic=args.command == 'validate-draft')
        if args.command in ['validate','validate-draft']:
            if args.command == 'validate-draft':
                verify_assets(body['profile']['assets'], args.profile_root)
                verify_assets(body['analyzer']['sources'], args.analyzer_root)
            print(json.dumps({'registration': 'valid', 'registration_id':registration['registration_id'], 'profile_assets':'hash-verified', 'analyzer_sources':'hash-verified', 'analysis': 'not_run', 'scientific_claim': 'blocked', 'approval_verification': 'unverified', 'power': power, 'diagnostics': diagnostics}, indent=2)); return 2
        if args.command == 'inspect-trial':
            prefix = args.trial.name
            files = {prefix + '/' + p.relative_to(args.trial).as_posix(): p.read_bytes() for p in args.trial.rglob('*') if p.is_file() and not p.is_symlink()}
            result = inspect(files, prefix, body)
            print(json.dumps({'integrity':'valid','construction':'valid','complete_ledger_verified':False,'analysis':result,'scientific_claim':'blocked','reason':'Single-trial preflight cannot prove complete failure ledger or human approval.'},indent=2)); return 2
        report = analyze(read_archive(args.archive), body, diagnostics)
        report['registration_id'] = registration['registration_id']; report['power'] = power; report['approval_verification'] = 'unverified'
        write_result(args.output,args.archive,registration,report,started,wall_start)
        print(json.dumps(report, indent=2, allow_nan=False)); return 2
    except (ValueError, KeyError, TypeError, OSError, OverflowError) as error:
        print(json.dumps({'integrity': 'invalid', 'analysis': 'invalid', 'scientific_claim': 'blocked', 'error': str(error)})); return 1

if __name__ == '__main__':
    sys.exit(main())
