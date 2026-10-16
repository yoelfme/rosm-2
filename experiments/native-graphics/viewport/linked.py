"""Bounded helper-to-native-physics connection and world control verification."""
from pathlib import Path
import argparse, json, os, signal, subprocess, time

def run(args):
    output=Path(args.output).resolve(); output.mkdir(parents=True,exist_ok=False)
    env=dict(os.environ,GZ_PARTITION=f'rosm-owned-linked-{os.getpid()}-{time.time_ns()}')
    result={'partition':env['GZ_PARTITION'],'checks':{},'events':[]}; started=time.monotonic(); server=helper=None
    def events(kind):
        return [json.loads(x[len(kind)+1:]) for x in (output/'helper.log').read_text(errors='replace').splitlines() if x.startswith(kind+' ')]
    def wait(predicate,seconds=20):
        until=time.monotonic()+seconds
        while time.monotonic()<until:
            if predicate(): return
            if helper.poll() is not None or server.poll() is not None: raise RuntimeError(f'premature exit helper={helper.poll()},server={server.poll()}')
            time.sleep(.05)
        raise TimeoutError('Expected linked-state observation not received')
    def send(command): helper.stdin.write((command+'\n').encode()); helper.stdin.flush(); result['events'].append(command)
    try:
        with (output/'server.log').open('wb') as sl, (output/'helper.log').open('wb') as hl:
            helper=subprocess.Popen([str(Path(args.helper).resolve()),str(output/'latest.frame'),'60'],stdin=subprocess.PIPE,stdout=hl,stderr=subprocess.STDOUT,env=env,start_new_session=True)
            server=subprocess.Popen(['gz','sim','-s','-v','3',str(Path(args.fixture).resolve())],stdout=sl,stderr=subprocess.STDOUT,env=env,start_new_session=True)
            result['owned_pids']=[helper.pid,server.pid]
            wait(lambda:events('ROSM_STATE') and events('ROSM_STATE')[-1]['received'] and events('ROSM_STATE')[-1]['pose_messages']>0)
            initial=events('ROSM_STATE')[-1]; result['initial']=initial; result['checks']['initial_paused']=initial['paused']
            send('resume'); wait(lambda:events('ROSM_CONTROL') and events('ROSM_CONTROL')[-1]['op']=='resume')
            result['checks']['resume_service']=events('ROSM_CONTROL')[-1]['accepted']
            wait(lambda:events('ROSM_STATE')[-1]['simulation_seconds']>1 and not events('ROSM_STATE')[-1]['paused'])
            running=events('ROSM_STATE')[-1]; result['running']=running
            result['checks']['real_fall']=initial['falling_z']>1.9 and 0.18<running['falling_z']<0.22
            result['checks']['real_joint']=abs(running['pendulum_pitch']-initial['pendulum_pitch'])>0.01
            send('pause'); wait(lambda:events('ROSM_CONTROL')[-1]['op']=='pause')
            result['checks']['pause_service']=events('ROSM_CONTROL')[-1]['accepted']
            wait(lambda:events('ROSM_STATE')[-1]['paused']); paused=events('ROSM_STATE')[-1]; result['paused']=paused
            count=len(events('ROSM_STATE')); wait(lambda:len(events('ROSM_STATE'))>=count+2)
            held=events('ROSM_STATE')[-1]; result['held']=held
            result['checks']['pause_freezes_simulation']=abs(held['simulation_seconds']-paused['simulation_seconds'])<0.002 and held['pose_messages']>paused['pose_messages']
            send('resume'); wait(lambda:events('ROSM_STATE')[-1]['simulation_seconds']>held['simulation_seconds']+1)
            result['resumed']=events('ROSM_STATE')[-1]; result['checks']['resume_advances_simulation']=not result['resumed']['paused']
            send('quit'); result['helper_exit']=helper.wait(timeout=10)
            os.killpg(server.pid,signal.SIGINT); result['server_exit']=server.wait(timeout=10)
            result['checks']['clean_exits']=result['helper_exit']==0 and result['server_exit']==0
    finally:
        for p in [helper,server]:
            if p and p.poll() is None:
                os.killpg(p.pid,signal.SIGTERM)
                try:p.wait(timeout=5)
                except subprocess.TimeoutExpired:os.killpg(p.pid,signal.SIGKILL);p.wait(timeout=5)
        result['elapsed_seconds']=time.monotonic()-started; result['passed']=bool(result['checks']) and all(result['checks'].values())
        (output/'analysis.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result,indent=2)); return 0 if result['passed'] else 1

if __name__=='__main__':
    p=argparse.ArgumentParser(); p.add_argument('--helper',required=True); p.add_argument('--fixture',required=True); p.add_argument('--output',required=True); raise SystemExit(run(p.parse_args()))
