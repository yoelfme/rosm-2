#!/usr/bin/env python3
"""Verify fail-closed behavior through the evaluator CLI, not internal fields."""
import copy, hashlib, json, subprocess, sys, tempfile
from pathlib import Path
binary=Path(sys.argv[1]).resolve()

def artifact(root,name):
    data=(root/name).read_bytes()
    return {'path':name,'sha256':hashlib.sha256(data).hexdigest(),'bytes':len(data),'media_type':'application/json'}

def manifest(root):
    digest=artifact(root,'raw.json')['sha256']
    na={'applicability':'not_applicable','reason':'bounded local infrastructure proof'}
    return {'schema_version':1,'evidence_id':'infra-attempt-1','gate_id':'G7','case_id':'INFRA-owner-loss','trial_id':'trial-1','stage':'feasibility',
        'claim_scope':'process protocol fixture only','adaptation':'not_yet_assessed','adaptation_details':[],
        'result':'pass','result_reason':'fixture completed','candidate':{'revision':'candidate-test-revision','artifact_sha256':digest,'lock_sha256':digest},
        'reference':na,'registration':na,'peer':na,'host':{'os':'test host','arch':'arm64','cpu':'test CPU','memory_bytes':1000},
        'execution':{'started_at':'2026-10-16T00:00:00Z','finished_at':'2026-10-16T00:00:01Z','clock':'monotonic','seed':na,
          'commands_artifact':'raw.json','environment_artifact':'raw.json','process_inventory_artifact':'raw.json','exit_statuses_artifact':'raw.json',
          'planned_duration_s':1,'observed_duration_s':1,'exclusions':[]},
        'metrics':[{'id':'processes-remaining','unit':'processes','sample_unit':'independent-trial','count':1,'estimate':0,'uncertainty':na,'registered_threshold':na,'outcome':'pass'}],
        'artifacts':[artifact(root,'raw.json')],'analysis':{'revision':'analyzer-test-revision','sha256':digest,'command':'test fixture'},
        'review':{'reviewer':'','decision':'pending','comment_url':''}}

def check(name,mutate=lambda root,m,i:None,expected='blocked',needle=None):
    with tempfile.TemporaryDirectory(prefix='rosm-evidence-') as tmp:
        root=Path(tmp);(root/'raw.json').write_text('{"observed":true}\n')
        m=manifest(root);i={'schema_version':1,'required_cases':['INFRA-owner-loss'],'manifests':[]}
        mutate(root,m,i)
        (root/'manifest.json').write_text(json.dumps(m))
        i['manifests'].insert(0,artifact(root,'manifest.json'))
        (root/'index.json').write_text(json.dumps(i))
        result=subprocess.run([str(binary),'evaluate',str(root/'index.json')],capture_output=True,text=True)
        report=json.loads(result.stdout)
        assert result.returncode!=0 and report['gate_result']=='blocked',(name,report)
        assert report['integrity']==expected,(name,report)
        if needle: assert needle in str(report).lower(),(name,report)
        print(f'PASS {name}')

check('valid artifact integrity never becomes a gate pass',expected='valid')
check('missing artifact',lambda r,m,i:(r/'raw.json').unlink())
check('corrupt artifact',lambda r,m,i:(r/'raw.json').write_text('corrupt'))
check('unsupported manifest schema',lambda r,m,i:m.update(schema_version=99))
check('unsupported index schema',lambda r,m,i:i.update(schema_version=99))
check('missing required execution fields',lambda r,m,i:m['execution'].pop('exit_statuses_artifact'))
check('explicit null is not a zero error',lambda r,m,i:m['metrics'][0].update(estimate=None))
check('zero samples do not pass',lambda r,m,i:m['metrics'][0].update(count=0))
check('unknown result is rejected',lambda r,m,i:m.update(result='ok'))
check('missing required case',lambda r,m,i:i.update(required_cases=['missing-case']))
check('duplicate evidence ID',lambda r,m,i:((r/'duplicate.json').write_text(json.dumps(m)),i['manifests'].append(artifact(r,'duplicate.json'))))
check('duplicate artifact',lambda r,m,i:m['artifacts'].append(m['artifacts'][0]))
check('parent traversal rejected',lambda r,m,i:m['artifacts'][0].update(path='../raw.json'))
check('absolute path rejected',lambda r,m,i:m['artifacts'][0].update(path=str(r/'raw.json')))
check('symlink escape rejected',lambda r,m,i:((r/'escape').symlink_to('/etc/hosts'),m['artifacts'][0].update(path='escape')))
check('unindexed command record',lambda r,m,i:m['execution'].update(commands_artifact='unindexed.json'))
check('blank non-applicability reason',lambda r,m,i:m['reference'].update(reason=''))
check('G3 cannot omit independent peer',lambda r,m,i:m.update(gate_id='G3'))
check('G4 cannot omit reference/registration',lambda r,m,i:m.update(gate_id='G4',stage='validation'))
for status in ['partial','fail','blocked','inconclusive','not_tested']:
    check(f'{status} retained and blocks gate',lambda r,m,i,status=status:m.update(result=status),expected='valid',needle=status.replace('_','').lower() if status=='not_tested' else status)
