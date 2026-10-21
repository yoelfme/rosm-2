#!/usr/bin/env python3
"""Contract fixtures exercised only through the public evidence CLI."""
import argparse, copy, hashlib, json, subprocess, tempfile
from pathlib import Path

def save(root, name, value):
    (root/name).write_text(json.dumps(value, indent=2)+'\n')
def artifact(root, name):
    data=(root/name).read_bytes()
    return dict(path=name, sha256=hashlib.sha256(data).hexdigest(), bytes=len(data), media_type='application/json')
def write_index(root, result='pass'):
    na=dict(applicability='not_applicable',reason='bounded deterministic supervision case')
    files=[p.name for p in root.iterdir() if p.is_file() and p.name not in ['manifest.json','index.json','report.json','report.txt']]
    digest=artifact(root,'case.json')['sha256']
    m=dict(schema_version=1,evidence_id='supervision-case-1',gate_id='G7',case_id='bounded-supervision',trial_id='trial-1',stage='feasibility',claim_scope='bounded process policy only',adaptation='not_yet_assessed',adaptation_details=[],result=result,result_reason='untrusted submitted result',candidate=dict(revision='contract-fixture',artifact_sha256=digest,lock_sha256=digest),reference=na,registration=na,peer=na,host=dict(os='fixture',arch='fixture',cpu='fixture',memory_bytes=1),execution=dict(started_at='2026-10-16T00:00:00Z',finished_at='2026-10-16T00:00:01Z',clock='CLOCK_MONOTONIC',seed=na,commands_artifact='observations.json',environment_artifact='case.json',process_inventory_artifact='observations.json',exit_statuses_artifact='observations.json',planned_duration_s=1,observed_duration_s=1,exclusions=[]),metrics=[],artifacts=[artifact(root,n) for n in sorted(files)],analysis=dict(revision='untrusted-input',sha256=digest,command='evaluate'),review=dict(reviewer='',decision='pending',comment_url=''),supervision_artifact='case.json')
    save(root,'manifest.json',m);save(root,'index.json',dict(schema_version=1,required_cases=['bounded-supervision'],manifests=[artifact(root,'manifest.json')]))

def fixture(root):
    identity=dict(context_id='fixture',context_generation=1,run=dict(id='run',generation=1))
    launcher=dict(pid=100,birth=1000,version=1);helper=dict(pid=101,birth=1001,version=1);external=dict(pid=200,birth=2000,version=1)
    case=dict(schema_version=1,ruleset='supervision-v1',journal_artifact='guardian.jsonl',worker_artifact='worker.jsonl',worker_capture=dict(applicability='not_applicable',reason='Original uncapped synthetic protocol transcript'),ownership_artifact='ownership.json',observations_artifact='observations.json',identity=identity,pending_requests=dict(applicability='required',value=['1']),external_processes=dict(applicability='required',value=[external]),stale_results=dict(applicability='not_applicable',reason='No stale response was injected in this minimal case.'))
    obs=dict(schema_version=1,clock='CLOCK_MONOTONIC',host_session='fixture-boot',started_ns=1,trigger_ns=100,finished_ns=1000,trigger='normal_stop',before=[dict(identity=x,state='live') for x in [launcher,helper,external]],after=[dict(identity=x,state='absent') for x in [launcher,helper]]+[dict(identity=external,state='live')])
    rows=[]
    def row(t,kind,value):rows.append(dict(monotonic_ns=t,elapsed_ns=t-10,kind=kind,value=value))
    def event(t,e):row(t,'event',dict(stamp=dict(identity=identity,origin='guardian',observed_ns=t-10,simulation_ns=None),event=e))
    row(10,'journal_clock',dict(pid=99,clock='CLOCK_MONOTONIC',origin_ns=10))
    row(20,'launcher_identity',launcher)
    row(30,'request',dict(request_id='1',identity=identity,operation='hold',arguments={},timeout_ms=30000))
    event(40,dict(type='acknowledged',request_id='1'))
    event(110,dict(type='invalidated',identity=identity,reason='stop'))
    event(120,dict(type='completed',request_id='1',outcome='failure',detail='stop'))
    row(130,'graceful_signal_intent',launcher)
    row(140,'signal_result',dict(expected=launcher,actual=launcher,signal=2,dispatched=True))
    row(150,'graceful_signal_returned',launcher)
    row(160,'shutdown_schedule',dict(start_ns=151,term_at_ns=5000000151,kill_at_ns=10000000151,nominal_kill_at_ns=10000000151,term_dispatched_ns=None,graceful_claimed=True,term_claimed=False,kill_claimed=False,complete=False))
    row(170,'process_inventory',[]);row(180,'process_inventory',[])
    row(190,'cleanup_complete',dict(elapsed_ns=39,unresolved_pids=[]))
    event(200,dict(type='stopped',reason='stop',successful=True))
    save(root,'case.json',case);save(root,'observations.json',obs);save(root,'ownership.json',dict(marker='fixture-token',launcher=launcher,known={'100':launcher,'101':helper}))
    (root/'guardian.jsonl').write_text(''.join(json.dumps(r)+'\n' for r in rows));(root/'worker.jsonl').write_text('')
    return case,obs,rows

def run(binary, root, expected):
    p=subprocess.run([str(binary),'evaluate',str(root/'index.json')],capture_output=True,text=True)
    report=json.loads(p.stdout);save(root,'report.json',report);(root/'report.txt').write_text(p.stderr)
    assert p.returncode!=0 and report['gate_result']=='blocked',report
    assert report['cases'][0]['outcome']==expected,(expected,report)
    return report

def main():
    p=argparse.ArgumentParser();p.add_argument('binary',type=Path);p.add_argument('--output',type=Path);a=p.parse_args()
    temporary=tempfile.TemporaryDirectory(prefix='rosm-supervision-eval-') if not a.output else None
    root=a.output or Path(temporary.name);root.mkdir(parents=True,exist_ok=True)
    case=root/'normal';case.mkdir();fixture(case);write_index(case,result='fail');r=run(a.binary.resolve(),case,'pass')
    assert r['analyzer']['sha256']!='' and 'guardian.jsonl' in str(r)
    print('PASS raw normal stop overrides submitted failure; aggregate stays blocked')
    def check(name, change, expected, after=lambda directory:None):
        directory=root/name;directory.mkdir();c,o,rows=fixture(directory);change(c,o,rows)
        save(directory,'case.json',c);save(directory,'observations.json',o)
        (directory/'guardian.jsonl').write_text(''.join(json.dumps(r)+'\n' for r in rows))
        after(directory);write_index(directory);report=run(a.binary.resolve(),directory,expected)
        assert report['integrity']=='valid',report
        print('PASS '+name)
    check('owned-survivor',lambda c,o,r:o['after'][1].update(state='live'),'fail')
    check('external-signalled',lambda c,o,r:r.insert(-1,dict(monotonic_ns=195,elapsed_ns=185,kind='signal_result',value=dict(expected=o['before'][2]['identity'],actual=o['before'][2]['identity'],signal=15,dispatched=True))),'fail')
    check('pending-success-after-invalidation',lambda c,o,r:next(x for x in r if x['kind']=='event' and x['value']['event']['type']=='completed')['value']['event'].update(outcome='success'),'fail')
    check('changed-five-second-deadline',lambda c,o,r:next(x for x in r if x['kind']=='shutdown_schedule')['value'].update(term_at_ns=6000000151),'fail')
    check('missing-owned-inventory',lambda c,o,r:None,'blocked',lambda d:save(d,'ownership.json',{**json.loads((d/'ownership.json').read_text()),'known':{'100':json.loads((d/'ownership.json').read_text())['launcher']}}))
    check('truncated-after-cleanup',lambda c,o,r:r.pop(),'blocked')
    check('pending-without-terminal-result',lambda c,o,r:r.remove(next(x for x in r if x['kind']=='event' and x['value']['event']['type']=='completed')),'fail')
    def stale_accepted(c,o,rows):
        event=next(x['value'] for x in rows if x['kind']=='event' and x['value']['event']['type']=='completed')
        event['event']['outcome']='success';event['stamp']=copy.deepcopy(event['stamp']);event['stamp']['identity']=copy.deepcopy(event['stamp']['identity']);event['stamp']['identity']['run']['generation']=0
    check('accepted-stale-generation',stale_accepted,'fail')
    check('external-exited',lambda c,o,r:o['after'][2].update(state='absent'),'fail')
    check('missing-invalidation',lambda c,o,r:r.remove(next(x for x in r if x['kind']=='event' and x['value']['event']['type']=='invalidated')),'blocked')
    check('missing-exit-inventory',lambda c,o,r:r.remove(next(x for x in r if x['kind']=='process_inventory')),'blocked')
    check('missing-clock',lambda c,o,r:r.pop(0),'blocked')
    check('ambiguous-clock-origin',lambda c,o,r:r[0]['value'].update(origin_ns=0),'blocked')
    check('different-clock',lambda c,o,r:o.update(clock='mach_absolute_time'),'blocked')
    check('missing-host-session',lambda c,o,r:o.update(host_session=''),'blocked')
    check('truncated-observation-interval',lambda c,o,r:o.update(finished_ns=195),'blocked')
    check('unsupported-case-schema',lambda c,o,r:c.update(schema_version=2),'blocked')
    check('unsupported-rules',lambda c,o,r:c.update(ruleset='adjust-to-observed-success'),'blocked')
    check('blank-applicability-reason',lambda c,o,r:c['stale_results'].update(reason=''),'blocked')
    check('missing-original-request',lambda c,o,r:r.remove(next(x for x in r if x['kind']=='request')),'blocked')
    check('ambiguous-birth',lambda c,o,r:o['after'][0]['identity'].update(birth=0),'blocked')
    check('broken-reference',lambda c,o,r:c.update(journal_artifact='unindexed.jsonl'),'blocked')
    check('truncated-journal',lambda c,o,r:None,'blocked',lambda d:(d/'guardian.jsonl').write_bytes((d/'guardian.jsonl').read_bytes()[:-1]))
    def deadline(c,o,rows):
        o['finished_ns']=10000001000
        for row in rows:
            if row['monotonic_ns']>=170:row['monotonic_ns']+=6000000000;row['elapsed_ns']+=6000000000
        next(row for row in rows if row['kind']=='process_inventory')['value']=[dict(identity=o['before'][0]['identity'],state='live')]
    check('live-owned-past-term-deadline',deadline,'fail')
    def escalation(c,o,rows,early=False):
        del rows[10:]
        term=5000000151;kill=10000000151
        o['finished_ns']=kill+1000
        def add(t,k,v):rows.append(dict(monotonic_ns=t,elapsed_ns=t-10,kind=k,value=v))
        pid=o['before'][0]['identity']
        add(term,'term_escalation',dict(deadline_ns=term,processes=[]))
        add(term,'signal_result',dict(expected=pid,actual=pid,signal=15,dispatched=True))
        add(term,'term_interval_started',dict(term_dispatched_ns=term,kill_at_ns=kill))
        when=kill-100 if early else kill+10
        add(when,'kill_escalation',dict(deadline_ns=kill,processes=[]))
        add(when,'signal_result',dict(expected=pid,actual=pid,signal=9,dispatched=True))
        add(when+1,'process_inventory',[]);add(when+2,'process_inventory',[])
        add(when+3,'cleanup_complete',dict(elapsed_ns=when+3-151,unresolved_pids=[]))
        add(when+4,'event',dict(stamp=dict(identity=c['identity'],origin='guardian',observed_ns=when+4-10,simulation_ns=None),event=dict(type='stopped',reason='escalated stop',successful=False)))
    check('kill-before-full-terminate-wait',lambda c,o,r:escalation(c,o,r,True),'fail')
    check('unapproved-escalation-lateness',escalation,'blocked')
    directory=root/'checksum-mismatch';directory.mkdir();fixture(directory);write_index(directory);(directory/'guardian.jsonl').write_text('changed')
    p=subprocess.run([str(a.binary.resolve()),'evaluate',str(directory/'index.json')],capture_output=True,text=True);report=json.loads(p.stdout);save(directory,'report.json',report)
    assert report['integrity']=='blocked' and report['gate_result']=='blocked' and not report['cases'],report
    print('PASS checksum-mismatch')
    check('live-final-journal-inventory',lambda c,o,r:[x for x in r if x['kind']=='process_inventory'][-1].update(value=[dict(identity=o['before'][0]['identity'],state='live')]),'fail')
    def capped(c,o,r):c['worker_capture']=dict(applicability='required',value='capture.json')
    check('dropped-protocol-capture',capped,'blocked',lambda d:save(d,'capture.json',dict(schema_version=1,stream='stdout',raw_file='worker.jsonl',source=dict(identity=json.loads((d/'case.json').read_text())['identity']),clock=dict(name='CLOCK_MONOTONIC'),bytes_seen=100,bytes_retained=0,bytes_dropped=100,records_dropped=1,eof=True,closed=True)))
    check('complete-bounded-protocol-capture',capped,'pass',lambda d:save(d,'capture.json',dict(schema_version=1,stream='stdout',raw_file='worker.jsonl',source=dict(identity=json.loads((d/'case.json').read_text())['identity']),clock=dict(name='CLOCK_MONOTONIC'),bytes_seen=0,bytes_retained=0,bytes_dropped=0,records_dropped=0,eof=True,closed=True)))
    check('interrupted-bounded-protocol-capture',capped,'blocked',lambda d:save(d,'capture.json',dict(schema_version=1,stream='stdout',raw_file='worker.jsonl',source=dict(identity=json.loads((d/'case.json').read_text())['identity']),clock=dict(name='CLOCK_MONOTONIC'),bytes_seen=0,bytes_retained=0,bytes_dropped=0,records_dropped=0,eof=False,closed=True)))
if __name__=='__main__':main()
