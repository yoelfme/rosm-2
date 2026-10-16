#!/usr/bin/env python3
"""Public registration/evidence CLI contract; immutable real issue39 source data."""
import json
import hashlib
import copy
import tarfile
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ARCHIVE = REPO / 'docs/validation/reference-trial-2026-10-15/attempts.tar.gz'

class RegistrationCLI(unittest.TestCase):
    def invoke(self, *args):
        return subprocess.run([sys.executable, str(HERE / 'cli.py'), *map(str, args)], text=True, capture_output=True)

    def test_full_original_ledger_yields_descriptive_analysis_and_blocks_calibration(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); registration = root / 'registration.json'
            result = self.invoke('template', '--output', registration)
            self.assertEqual(result.returncode, 0, result.stderr)
            result = self.invoke('analyze', '--registration', registration, '--archive', ARCHIVE, '--output', root / 'result')
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            report = json.loads((root / 'result/report.json').read_text())
            self.assertEqual(report['integrity'], 'valid')
            self.assertEqual(report['analysis'], 'descriptive')
            self.assertEqual(report['calibration'], 'incomplete')
            self.assertEqual(report['scientific_claim'], 'blocked')
            self.assertEqual(len(report['trials']), 8)
            self.assertEqual(report['analyzed_trial_ids'], ['issue39-final-001', 'issue39-final-002'])
            for trial in report['trials']:
                if trial['id'] in report['analyzed_trial_ids']:
                    self.assertEqual(trial['analysis']['samples'], 1200)
                    self.assertEqual(trial['analysis']['precontact_samples'], 606)
                    self.assertAlmostEqual(trial['analysis']['metrics']['rms_z_error'], .0017165055058623285, places=15)
            self.assertEqual(report['pilot']['independent_seed_trials'], 0)
            self.assertEqual(report['pilot']['fixed_seed_repeats'], 2)
            self.assertIn('pilot_duration', {d['code'] for d in report['diagnostics']})
            self.assertIn('approval_unverified', {d['code'] for d in report['diagnostics']})

    def test_typed_registration_rejects_resealed_invalid_contracts(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); path = root / 'draft.json'
            self.assertEqual(self.invoke('template', '--output', path).returncode, 0)
            original = json.loads(path.read_text())
            for label, mutate in [
                ('bool step', lambda b: b['observation'].update(step_ns=True)),
                ('string duration', lambda b: b['observation'].update(measurement_end_s='1.2')),
                ('unrepresentable duration', lambda b: b['observation'].update(measurement_end_s=10**400)),
                ('wrong units', lambda b: b['observation'].update(length_unit='cm')),
                ('wrong frame', lambda b: b['observation'].update(frame='base')),
                ('zero window', lambda b: b['observation'].update(measurement_end_s=.001)),
                ('row resampling', lambda b: b['observation'].update(sample_unit='physics-step')),
                ('duplicate metric', lambda b: b['metrics'].append(copy.deepcopy(b['metrics'][0]))),
                ('unsupported formula', lambda b: b['metrics'][0].update(formula='mean(abs(z))')),
                ('missing field', lambda b: b['metrics'][0].pop('margin')),
                ('unknown field', lambda b: b.update(approved=True)),
                ('weaker pilot', lambda b: b['calibration_contract'].update(independent_trials_min=2)),
                ('wrong alpha', lambda b: b['calibration_contract'].update(alpha=.1)),
                ('seed overlap', lambda b: b['trial_plan'].update(independent_seeds=[1],held_out_seeds=[1])),
                ('duplicate seeds', lambda b: b['trial_plan'].update(independent_seeds=[1,1])),
                ('exposed validation', lambda b: b['trial_plan'].update(held_out_seeds=[39])),
                ('candidate threshold', lambda b: b.update(purpose='candidate-derived')),
            ]:
                with self.subTest(label=label):
                    data = copy.deepcopy(original); mutate(data['body'])
                    data['registration_id'] = hashlib.sha256(json.dumps(data['body'],sort_keys=True,separators=(',',':'),allow_nan=False).encode()).hexdigest()
                    path.write_text(json.dumps(data)); result = self.invoke('validate', path)
                    self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                    self.assertEqual(json.loads(result.stdout)['analysis'], 'invalid')
            for raw in ['NaN','Infinity','-Infinity']:
                path.write_text(json.dumps(original).replace('"measurement_end_s": 1.2','"measurement_end_s": '+raw))
                self.assertEqual(self.invoke('validate',path).returncode,1)

    def test_generic_draft_verifies_assets_and_blocks_unsupported_analysis(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); path = root/'draft.json'
            self.assertEqual(self.invoke('template','--output',path).returncode,0)
            data = json.loads(path.read_text()); body = data['body']
            (root/'construction.json').write_text('{"fixture":"synthetic-J1"}')
            body['purpose'] = 'synthetic'
            body['profile'] = {'id':'synthetic-construction-package','configuration':'J1','condition':'construction','assets':{'construction.json':hashlib.sha256((root/'construction.json').read_bytes()).hexdigest()}}
            body['metrics'] = [body['metrics'][0]]
            body['metrics'][0].update(id='joint_period',formula='period from future peak detector',unit='s')
            body['multiplicity']['family'] = ['joint_period']
            def run():
                data['registration_id'] = hashlib.sha256(json.dumps(body,sort_keys=True,separators=(',',':')).encode()).hexdigest()
                path.write_text(json.dumps(data))
                return self.invoke('validate-draft',path,'--profile-root',root,'--analyzer-root',HERE)
            result = run(); self.assertEqual(result.returncode,2,result.stdout+result.stderr)
            report = json.loads(result.stdout)
            self.assertEqual(report['profile_assets'],'hash-verified')
            self.assertEqual(report['scientific_claim'],'blocked')
            self.assertIn('unsupported_metric_method',{d['code'] for d in report['diagnostics']})
            self.assertIsNone(report['power']['metrics']['joint_period']['conditional_power'])
            self.assertEqual(self.invoke('validate',path).returncode,1)
            original_id = data['registration_id']
            body['metrics'][0]['margin'] = .01
            self.assertEqual(run().returncode,2)
            self.assertNotEqual(data['registration_id'],original_id)
            (root/'construction.json').write_text('{"changed":true}')
            result = run();self.assertEqual(result.returncode,1,result.stdout+result.stderr)
            self.assertIn('asset hash differs',json.loads(result.stdout)['error'])

    def test_registration_identity_and_observed_seed_assignment_are_enforced(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); path = root/'draft.json'
            self.assertEqual(self.invoke('template','--output',path).returncode,0)
            data = json.loads(path.read_text()); data['body']['trial_plan']['repeat_seed'] = 40
            path.write_text(json.dumps(data))
            self.assertEqual(self.invoke('validate',path).returncode,1)
            data['registration_id'] = hashlib.sha256(json.dumps(data['body'],sort_keys=True,separators=(',',':')).encode()).hexdigest()
            path.write_text(json.dumps(data))
            result = self.invoke('analyze','--registration',path,'--archive',ARCHIVE,'--output',root/'result')
            self.assertEqual(result.returncode,1,result.stdout+result.stderr)
            self.assertIn('unregistered observed seed',json.loads(result.stdout)['error'])

    def test_power_is_computed_and_zero_margin_is_not_missing_or_approved(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'registration.json'
            self.assertEqual(self.invoke('template','--output',path).returncode,0)
            data = json.loads(path.read_text()); body = data['body']; body['purpose'] = 'synthetic'
            body['metrics'] = [body['metrics'][0]]; body['multiplicity']['family'] = ['mean_z_error']
            metric = body['metrics'][0]
            metric['engineering_limit'] = {'max_abs':.5,'requirement':'Synthetic worked normal example','rationale':'Not a real application limit','origin':'application'}
            metric['margin'] = .3604817611491527
            metric['anticipated_effect'] = {'value':0,'justification':'Synthetic centered-normal worked example only'}
            metric['design'] = {'method':'normal-known-sigma-tost','trial_count':100,'sigma':1,'variance_justification':'Synthetic known-sigma example','assumptions':'Independent normal whole-trial differences with known sigma','assumption_assessment':None,'sensitivity':[{'effect':.1,'sigma':1,'justification':'Nonzero effect sensitivity'},{'effect':0,'sigma':1.2,'justification':'Variance sensitivity'}]}
            def check():
                data['registration_id'] = hashlib.sha256(json.dumps(body,sort_keys=True,separators=(',',':'),allow_nan=False).encode()).hexdigest()
                for claim in data['approval_claims']:claim['registration_id'] = data['registration_id']
                path.write_text(json.dumps(data)); result = self.invoke('validate',path)
                return result,json.loads(result.stdout)
            result,report = check();self.assertEqual(result.returncode,2,report)
            # Worked Gaussian interval: n100, sigma1, alpha.05, margin.360481761 => central95% probability.
            self.assertAlmostEqual(report['power']['metrics']['mean_z_error']['conditional_power'],.95,places=12)
            self.assertEqual(len(report['power']['metrics']['mean_z_error']['sensitivity']),2)
            self.assertEqual(report['scientific_claim'],'blocked')
            metric['design']['trial_count'] = 10
            result,report = check();self.assertEqual(result.returncode,2,report)
            self.assertIn('power_below_target',{d['code'] for d in report['diagnostics']})
            metric['margin'] = 0
            result,report = check();self.assertEqual(result.returncode,2,report)
            self.assertIn('zero_margin_empty_interior',{d['code'] for d in report['diagnostics']})
            self.assertNotIn('margin_missing',{d['code'] for d in report['diagnostics']})
            metric['margin'] = None
            result,report = check();self.assertIn('margin_missing',{d['code'] for d in report['diagnostics']})
            metric['margin'] = .36; metric['design']['method'] = 'trust-declared-99-percent'
            result,report = check();self.assertEqual(result.returncode,1,report)
            metric['design']['method'] = 'normal-known-sigma-tost'
            data['approval_claims'] = [{'role':role,'reviewer':role+'-synthetic-person','decision':'claimed-approval','registration_id':'','evidence_url':'https://example.invalid/synthetic','synthetic':True} for role in ['owner','calibration-author','independent-reviewer']]
            result,report = check();self.assertEqual(result.returncode,2,report)
            self.assertEqual(report['approval_verification'],'unverified')
            self.assertEqual(report['scientific_claim'],'blocked')
            self.assertIn('synthetic_only',{d['code'] for d in report['diagnostics']})

    def test_resealed_trial_semantics_and_full_ledger_omission_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); reg = root / 'registration.json'
            self.assertEqual(self.invoke('template','--output',reg).returncode,0)
            pristine = root / 'original' / 'issue39-final-001'; pristine.mkdir(parents=True)
            with tarfile.open(ARCHIVE) as archive:
                for member in archive:
                    if member.isfile() and member.name.startswith('issue39-final-001/'):
                        path = root / 'original' / member.name; path.parent.mkdir(parents=True,exist_ok=True); path.write_bytes(archive.extractfile(member).read())
            valid = self.invoke('inspect-trial',pristine,'--registration',reg)
            self.assertEqual(valid.returncode,2,valid.stdout+valid.stderr)
            self.assertFalse(json.loads(valid.stdout)['complete_ledger_verified'])
            for mutation in ['units','frame','duplicate_sample','zero_samples','bool_coordinate','nonfinite_coordinate','contact_without_points','wrong_window','analyzer_hash','profile_hash','missing_artifact','duplicate_artifact']:
                with self.subTest(mutation=mutation):
                    trial=root/'copies'/mutation/'issue39-final-001';shutil.copytree(pristine,trial)
                    data=json.loads(reg.read_text())
                    if mutation in ['units','frame','duplicate_sample','zero_samples','bool_coordinate','nonfinite_coordinate','contact_without_points']:
                        rows=[json.loads(line) for line in (trial/'raw.jsonl').read_text().splitlines()]
                        if mutation=='units':rows[40]['length_unit']='cm'
                        elif mutation=='frame':rows[40]['frame']='base'
                        elif mutation=='duplicate_sample':rows[40]=rows[39]
                        elif mutation=='zero_samples':rows=[]
                        elif mutation=='bool_coordinate':rows[40]['position'][2]=True
                        elif mutation=='contact_without_points':rows[606]['contacts'][0]['points']=[]
                        else:rows[40]['position'][2]=float('nan')
                        (trial/'raw.jsonl').write_text(''.join(json.dumps(row)+'\n' for row in rows))
                    if mutation=='wrong_window':
                        data['body']['observation']['measurement_end_s']=2
                        data['registration_id']=hashlib.sha256(json.dumps(data['body'],sort_keys=True,separators=(',',':')).encode()).hexdigest()
                    manifest=json.loads((trial/'manifest.json').read_text())
                    for artifact in manifest['artifacts']:
                        content=(trial/artifact['path']).read_bytes();artifact.update(bytes=len(content),sha256=hashlib.sha256(content).hexdigest())
                    if mutation=='analyzer_hash':manifest['analysis']['sha256']='0'*64
                    if mutation=='profile_hash':manifest['reference']['value']['profile_sha256']='0'*64
                    if mutation=='missing_artifact':manifest['artifacts']=[x for x in manifest['artifacts'] if x['path']!='raw.jsonl']
                    if mutation=='duplicate_artifact':manifest['artifacts'].append(manifest['artifacts'][0])
                    (trial/'manifest.json').write_text(json.dumps(manifest))
                    index=json.loads((trial/'index.json').read_text());content=(trial/'manifest.json').read_bytes();index['manifests'][0].update(bytes=len(content),sha256=hashlib.sha256(content).hexdigest());(trial/'index.json').write_text(json.dumps(index))
                    path=root/(mutation+'.json');path.write_text(json.dumps(data))
                    result=self.invoke('inspect-trial',trial,'--registration',path)
                    self.assertEqual(result.returncode,1,result.stdout+result.stderr)
            omitted=root/'omitted.tar.gz'
            with tarfile.open(ARCHIVE) as original,tarfile.open(omitted,'w:gz') as output:
                for member in original:
                    if not member.name.startswith('issue39-final-aborted'):
                        output.addfile(member,original.extractfile(member) if member.isfile() else None)
            result=self.invoke('analyze','--registration',reg,'--archive',omitted,'--output',root/'omitted-result')
            self.assertEqual(result.returncode,1,result.stdout+result.stderr)
            self.assertIn('pinned complete original ledger',json.loads(result.stdout)['error'])

    def test_multiplicity_uses_registered_family_and_joint_power_bound(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/'synthetic.json'
            self.assertEqual(self.invoke('template','--output',path).returncode,0)
            data = json.loads(path.read_text()); body = data['body']; body['purpose'] = 'synthetic'
            for metric in body['metrics']:
                metric.update(margin=.4088009218725037,anticipated_effect={'value':0,'justification':'Synthetic normal example'})
                metric['design'] = {'method':'normal-known-sigma-tost','trial_count':100,'sigma':1,'variance_justification':'Known only in synthetic example','assumptions':'Independent normal trial differences','assumption_assessment':None,'sensitivity':[]}
            data['registration_id'] = hashlib.sha256(json.dumps(body,sort_keys=True,separators=(',',':')).encode()).hexdigest()
            path.write_text(json.dumps(data)); result=self.invoke('validate',path)
            self.assertEqual(result.returncode,2,result.stdout+result.stderr)
            report=json.loads(result.stdout)
            for value in report['power']['metrics'].values():
                self.assertEqual(value['alpha_for_planning'],.05/3)
                self.assertAlmostEqual(value['conditional_power'],.95,places=12)
            self.assertAlmostEqual(report['power']['joint_power_lower_bound'],.85,places=12)
            self.assertIn('joint_power_below_target',{d['code'] for d in report['diagnostics']})
            self.assertIn('assumptions_unassessed',{d['code'] for d in report['diagnostics']})
            self.assertEqual(report['scientific_claim'],'blocked')

    def test_derived_result_preserves_originals_and_cannot_be_overwritten(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);registration=root/'registration.json';output=root/'derived'
            self.assertEqual(self.invoke('template','--output',registration).returncode,0)
            result=self.invoke('analyze','--registration',registration,'--archive',ARCHIVE,'--output',output)
            self.assertEqual(result.returncode,2,result.stdout+result.stderr)
            manifest=json.loads((output/'manifest.json').read_text())
            self.assertEqual(manifest['stage'],'feasibility');self.assertEqual(manifest['review']['decision'],'pending')
            self.assertEqual(manifest['registration']['applicability'],'not_applicable')
            self.assertEqual((output/'original-reference.tar.gz').read_bytes(),ARCHIVE.read_bytes())
            before={p.relative_to(output).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in output.rglob('*') if p.is_file()}
            result=self.invoke('analyze','--registration',registration,'--archive',ARCHIVE,'--output',output)
            self.assertEqual(result.returncode,1)
            after={p.relative_to(output).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in output.rglob('*') if p.is_file()}
            self.assertEqual(before,after)
            result=self.invoke('verify-result',output)
            self.assertEqual(result.returncode,2,result.stdout+result.stderr)
            self.assertEqual(json.loads(result.stdout)['integrity'],'valid')
            (output/'report.json').write_text('{}')
            result=self.invoke('verify-result',output)
            self.assertEqual(result.returncode,1,result.stdout+result.stderr)

if __name__ == '__main__':
    unittest.main()
