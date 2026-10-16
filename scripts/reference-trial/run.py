#!/usr/bin/env python3
"""Public reference capture CLI. A new output directory is mandatory for each attempt."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import runpy
import subprocess
import sys
import time
from datetime import datetime, timezone

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
IMAGE = 'sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3'

def digest(path): return hashlib.sha256(Path(path).read_bytes()).hexdigest()
def save(path, data): path.write_text(json.dumps(data, indent=2, allow_nan=False)+'\n')
def artifact(root, path):
    return {'path':path.relative_to(root).as_posix(),'sha256':digest(path),'bytes':path.stat().st_size,'media_type':'application/octet-stream'}
def na(reason): return {'applicability':'not_applicable','reason':reason}
def required(value): return {'applicability':'required','value':value}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--trial-id',required=True)
    parser.add_argument('--seed',type=int,required=True)
    parser.add_argument('--abort-after-steps',type=int,default=0)
    args=parser.parse_args()
    if args.seed<0 or args.seed>4294967295: parser.error('seed must be uint32')
    if args.abort_after_steps and not 0<args.abort_after_steps<1200: parser.error('abort step must be within planned window')
    if not args.trial_id or len(args.trial_id)>80 or not all(c.isalnum() or c in '-_' for c in args.trial_id): parser.error('trial ID must be 1..80 letters/digits/dashes/underscores')
    output=args.output.resolve()
    output.mkdir(parents=True,exist_ok=False)
    started=datetime.now(timezone.utc).isoformat()
    start=time.monotonic()
    source=output/'source'; source.mkdir()
    for name in ['run.py','container.py','generate.py','check.py','observer.cc','CMakeLists.txt']:
        shutil.copyfile(HERE/name,source/name)
    for name in ['profile.json','oracle.json','engine-contract.json']:
        shutil.copyfile(REPO/'fixtures/reference/freefall'/name,output/name)
    revision=subprocess.check_output(['git','rev-parse','HEAD'],cwd=REPO,text=True).strip()
    save(output/'source-state.json',{'revision':revision,'dirty_status':subprocess.check_output(['git','status','--short'],cwd=REPO,text=True),
         'identity':'instrumentation under construction; exact source snapshots are hashed independently of checkout revision'})
    save(output/'capture-request.json',{'trial_id':args.trial_id,'seed':args.seed,'abort_after_steps':args.abort_after_steps,
         'planned_iterations':1200,'planned_sim_s':1.2,'settling_sim_s':0,'image':IMAGE})
    subprocess.run([sys.executable,str(source/'generate.py'),str(output/'profile.json'),str(output/'world.sdf')],check=True)
    name='rosm-issue39-'+args.trial_id.lower()+'-'+str(os.getpid())
    command=['docker','run','--rm','--name',name,'--label','rosm.task=issue39','--network','none',
             '--mount',f'type=bind,src={output},dst=/evidence',IMAGE,'bash','-lc',
             'source /opt/ros/jazzy/setup.bash && python3 /evidence/source/container.py']
    save(output/'commands.json',{'host_argv':sys.argv,'container_command':command,'container_commands_artifact':'container-commands.json'})
    save(output/'environment.json',{'image_id':IMAGE,'container_name':name,'network':'none','host_os':platform.platform(),
         'host_arch':platform.machine(),'reference_role':'independent Linux reference, not a separate LAN peer or native performance run',
         'clock_domains':{'host_wall':'Python time.monotonic, host-only duration', 'reference_wall':'C++ std::chrono::steady_clock on Linux, CLOCK_MONOTONIC; process-local capture in ns',
                         'simulation':'Gazebo UpdateInfo.simTime in ns; no host epoch alignment'},
         'container_detail_artifact':'container-host.json'})
    status=1
    with (output/'container.log').open('wb') as log:
        try:
            process=subprocess.Popen(command,stdout=log,stderr=subprocess.STDOUT)
            save(output/'host-process.json',{'pid':process.pid,'ppid':os.getpid(),'container_name':name,'pid_namespace':'host'})
            try: status=process.wait(timeout=150)
            except (subprocess.TimeoutExpired,KeyboardInterrupt):
                subprocess.run(['docker','stop','--time','5',name],stdout=log,stderr=log,timeout=15)
                status=process.wait(timeout=15)
                save(output/'container-result.json',{'status':'aborted','reason':'host timeout or interrupted capture'})
        except OSError as error:
            save(output/'host-process.json',{'pid':None,'ppid':os.getpid(),'container_name':name,'reason':str(error)})
            save(output/'container-result.json',{'status':'failed','reason':'container launcher unavailable: '+str(error)})
        if not (output/'container-result.json').exists():
            save(output/'container-result.json',{'status':'failed','reason':'container did not produce a completion record; launcher exit '+str(status)})
    elapsed=time.monotonic()-start
    save(output/'exits.json',{'docker_exit':status,'observed_host_wall_s':elapsed,
         'processes_artifact':'processes.json','engine_exits_artifact':'container-exits.json'})
    # Analysis before sealing; the checker later verifies this exact manifest and all artifacts.
    try:
        checker=runpy.run_path(str(source/'check.py'))
        report=checker['analyze_capture'](output)
        comparison_valid=True
    except (ValueError,KeyError,TypeError,OSError) as error:
        report={'comparison':'invalid','reason':str(error),'gate_result':'blocked'}
        comparison_valid=False
    save(output/'comparison.json',report)
    reason=report.get('reason','Reference construction capture completed; numerical margins and independent approvals remain pending')
    host=json.loads((output/'container-host.json').read_text()) if (output/'container-host.json').exists() else {}
    memory=next((int(line.split()[1])*1024 for line in host.get('memory','').splitlines() if line.startswith('MemTotal:')),1)
    cpu=next((line.split(':',1)[1].strip() for line in host.get('cpu','').splitlines() if line.startswith(('model name','CPU implementer'))),'unavailable; see container failure')
    lock=output/'packages.lock.tsv'
    if not lock.exists(): lock.write_text('unavailable: container did not produce package inventory\n')
    metrics=[]
    if report.get('comparison')=='valid_descriptive_only':
        for metric in ['max_abs_z_error_m','rms_z_error_m','max_abs_vz_error_m_s']:
            metrics.append({'id':metric,'unit':'m/s' if metric.endswith('m_s') else 'm','sample_unit':'within-one-deterministic-trial-physics-step',
                'count':report['precontact_samples'],'estimate':report['deviation'][metric],
                'uncertainty':na('Descriptive single trial; no independent-trial uncertainty claimed'),
                'registered_threshold':na('Engineering limits, calibration and margin approvals pending'),'outcome':'blocked'})
    manifest={'schema_version':1,'evidence_id':args.trial_id,'gate_id':'G4','case_id':'S2-reference-freefall','trial_id':args.trial_id,
       'stage':'feasibility','claim_scope':'Reference capture instrumentation feasibility and freefall construction only; candidate identity is the capture tool, no native candidate fidelity claim',
       'adaptation':'not_yet_assessed','adaptation_details':[],'result':'blocked' if comparison_valid else 'fail','result_reason':reason,
       'candidate':{'revision':revision,'artifact_sha256':digest(source/'observer.cc'),'lock_sha256':digest(lock)},
       'reference':required({'profile_id':'S2-independent-freefall-v1','profile_sha256':digest(output/'profile.json'),'lock_sha256':digest(lock)}),
       'registration':na('Construction feasibility precedes approved calibration registration'),
       'peer':na('Reference container is not the separate LAN peer'),
       'host':{'os':host.get('os','reference did not start; '+platform.platform()),'arch':host.get('arch',platform.machine()),'cpu':cpu,'memory_bytes':memory},
       'execution':{'started_at':started,'finished_at':datetime.now(timezone.utc).isoformat(),'clock':'Host Python time.monotonic duration; Linux steady_clock ns and Gazebo simulation ns are distinct domains',
           'seed':required(args.seed),'commands_artifact':'commands.json','environment_artifact':'environment.json',
           'process_inventory_artifact':'host-process.json','exit_statuses_artifact':'exits.json',
           'planned_duration_s':1.2,'observed_duration_s':elapsed,'exclusions':[]},
       'metrics':metrics,'artifacts':[],
       'analysis':{'revision':revision,'sha256':digest(source/'check.py'),'command':'python3 source/check.py .'},
       'review':{'reviewer':'','decision':'pending','comment_url':''}}
    manifest['artifacts']=[artifact(output,p) for p in sorted(output.rglob('*')) if p.is_file()]
    save(output/'manifest.json',manifest)
    save(output/'index.json',{'schema_version':1,'required_cases':['S2-reference-freefall'],'manifests':[artifact(output,output/'manifest.json')]})
    print(json.dumps({'output':str(output),'comparison':report.get('comparison'),'gate_result':'blocked','reason':reason}))
    return 0 if comparison_valid else 1

if __name__=='__main__': sys.exit(main())
