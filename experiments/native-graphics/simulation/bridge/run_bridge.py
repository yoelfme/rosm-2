"""Host orchestrator: connects separately activated processes, never imports ROS/Gazebo."""
from pathlib import Path
from datetime import datetime, timezone
import argparse
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import threading
import time

from analyze import analyze

HERE = Path(__file__).resolve().parent
GRAPHICS = HERE.parents[1]
ROS = GRAPHICS.parent/'native-feasibility'
PIXI = ROS/'.local/tools/pixi'

def stop(process):
    if process and process.poll() is None:
        os.killpg(process.pid,signal.SIGINT)
        try: process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid,signal.SIGKILL)
            process.wait(timeout=5)

def run(output, helper, viewport=None, ui_output=None):
    output.mkdir(parents=True,exist_ok=False)
    expected=json.loads((HERE/'expectations.json').read_text())
    partition=f'rosm_bridge_{os.getpid()}_{time.time_ns()}'
    gzprefix=[str(PIXI),'run','--manifest-path',str(GRAPHICS/'pixi.toml'),'--locked','env',f'GZ_PARTITION={partition}','GZ_IP=127.0.0.1']
    rosprefix=[str(PIXI),'run','--manifest-path',str(ROS/'pixi.toml'),'--locked','env','ROS_DOMAIN_ID=174','ROS_AUTOMATIC_DISCOVERY_RANGE=LOCALHOST',f'ROS_LOG_DIR={output}/ros-logs',f'ROS_HOME={output}/ros-home']
    commands={
        'helper':gzprefix+[str(helper)],
        'ros_bridge':rosprefix+['python',str(HERE/'ros_bridge.py')],
        'exercise':rosprefix+['python',str(HERE/'exercise.py'),str(output/'exercise.json')],
        'server':gzprefix+['gz','sim','-s','-r','-v','4','--iterations',str(expected['server_iterations']),str(HERE/'bridge.sdf')],
    }
    if viewport:
        ui_output=ui_output or GRAPHICS/'.local/combined-ui-01'
        if ui_output.exists():raise RuntimeError(f'Refusing to overwrite UI evidence: {ui_output}')
        commands['viewport']=gzprefix+[f'ROSM_VIEWPORT_HELPER={GRAPHICS}/.local/viewport-build/owned-camera',f'ROSM_VIEWPORT_OUTPUT={ui_output}',str(viewport)]
        commands['server']=gzprefix+['gz','sim','-s','-v','4',str(HERE/'bridge.sdf')]
        commands['ros_bridge'].append('180')
        commands['exercise'].append('180')
    manifest={'started_utc':datetime.now(timezone.utc).isoformat(),'commands':commands,'partition':partition,
              'fixture_sha256':hashlib.sha256((HERE/'bridge.sdf').read_bytes()).hexdigest(),
              'expectations_sha256':hashlib.sha256((HERE/'expectations.json').read_bytes()).hexdigest(),
              'boundary':'separate native environment processes connected by JSON stdin/stdout; no ros_gz claim'}
    if viewport:
        manifest['combined_ui']={'output':str(ui_output),'initially_paused':True,'wall_watchdog_s':180}
        manifest['combined_expectations_sha256']=hashlib.sha256((HERE/'combined-expectations.json').read_bytes()).hexdigest()
    (output/'run.json').write_text(json.dumps(manifest,indent=2)+'\n')
    processes={}; logs=[]; threads=[]; ready=threading.Event(); errors=[]
    started=time.monotonic(); epoch=time.time()
    try:
        if viewport:
            ui_log=(output/'viewport.log').open('w');logs.append(ui_log)
            processes['viewport']=subprocess.Popen(commands['viewport'],stdout=ui_log,stderr=subprocess.STDOUT,start_new_session=True)
            ui_deadline=time.monotonic()+30
            while not (ui_output/'latest.frame').exists():
                if processes['viewport'].poll() is not None or time.monotonic()>ui_deadline:
                    raise RuntimeError('Owned viewport did not produce first frame within30 s')
                time.sleep(0.05)
        for key in ['helper','ros_bridge']:
            errorlog=(output/f'{key}.log').open('w');logs.append(errorlog)
            processes[key]=subprocess.Popen(commands[key],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                stderr=errorlog,text=True,bufsize=1,start_new_session=True)
        def pump_native():
            try:
                with (output/'native-messages.jsonl').open('w') as log:
                    for line in processes['helper'].stdout:
                        log.write(line);log.flush()
                        # Pixi emits terminal cursor restoration escapes on exit.
                        line=re.sub(r'\x1b\[[0-?]*[ -/]*[@-~]','',line)
                        if not line.strip():continue
                        item=json.loads(line)
                        if item.get('kind')=='ready':ready.set()
                        if item.get('kind') in ['clock','scan','joint']:
                            processes['ros_bridge'].stdin.write(line)
                            processes['ros_bridge'].stdin.flush()
            except (ValueError,BrokenPipeError,OSError) as error: errors.append(f'native pump: {error}')
        def pump_ros():
            try:
                with (output/'ros-commands.jsonl').open('w') as log:
                    for line in processes['ros_bridge'].stdout:
                        log.write(line);log.flush()
                        line=re.sub(r'\x1b\[[0-?]*[ -/]*[@-~]','',line)
                        if not line.strip():continue
                        processes['helper'].stdin.write(line)
                        processes['helper'].stdin.flush()
            except (BrokenPipeError,OSError) as error: errors.append(f'ROS pump: {error}')
        for fn in [pump_native,pump_ros]:
            thread=threading.Thread(target=fn,daemon=True);thread.start();threads.append(thread)
        exercise_log=(output/'exercise.log').open('w');logs.append(exercise_log)
        processes['exercise']=subprocess.Popen(commands['exercise'],stdout=exercise_log,stderr=subprocess.STDOUT,start_new_session=True)
        deadline=time.monotonic()+20
        while not (ready.is_set() and 'ready' in (output/'ros_bridge.log').read_text() and 'READY' in (output/'exercise.log').read_text()):
            if any(p.poll() is not None for p in processes.values()) or time.monotonic()>deadline:
                raise RuntimeError('Bridge/exercise startup failed or exceeded20 s')
            time.sleep(0.05)
        server_log=(output/'server.log').open('w');logs.append(server_log)
        processes['server']=subprocess.Popen(commands['server'],stdout=server_log,stderr=subprocess.STDOUT,start_new_session=True)
        if viewport:
            (output/'COMBINED_READY').write_text('Server started paused. Resume/Pause through the owned GPUI viewport, then close UI after the Python exercise completes.\n')
            print(f'COMBINED_READY {output}',flush=True)
            ui_deadline=started+180
            while processes['viewport'].poll() is None:
                if time.monotonic()>ui_deadline:raise TimeoutError('Combined UI watchdog180 s reached')
                if any(processes[key].poll() is not None for key in ['helper','ros_bridge','server']):
                    raise RuntimeError('Combined integration process exited before UI closed')
                if processes['exercise'].poll() not in (None,0):raise RuntimeError('Ordinary Python exercise failed')
                time.sleep(0.05)
            processes['exercise'].wait(timeout=5)
            processes['helper'].stdin.write('{"stop":true}\n')
            processes['helper'].stdin.flush()
            processes['server'].wait(timeout=8)
        else:
            processes['server'].wait(timeout=expected['server_wall_watchdog_s'])
            processes['exercise'].wait(timeout=5)
        processes['ros_bridge'].stdin.close()
        processes['ros_bridge'].wait(timeout=5)
        processes['helper'].stdin.close()
        processes['helper'].wait(timeout=5)
    except Exception as error:
        manifest['error']=repr(error)
    finally:
        for key in ['viewport','server','exercise','ros_bridge','helper']:stop(processes.get(key))
        for thread in threads:thread.join(timeout=1)
        for log in logs:log.close()
        manifest['elapsed_seconds']=time.monotonic()-started
        manifest['exit_codes']={key:p.returncode for key,p in processes.items()}
        manifest['pipe_errors']=errors
        ogrelog=Path.home()/'.gz/rendering/ogre2.log'
        if ogrelog.exists() and ogrelog.stat().st_mtime>=epoch:shutil.copyfile(ogrelog,output/'ogre2.log')
        if viewport and ui_output.exists():
            for name in ['helper-events.log','helper-stderr.log']:
                if (ui_output/name).exists():shutil.copyfile(ui_output/name,output/name)
        (output/'run.json').write_text(json.dumps(manifest,indent=2)+'\n')
    result=analyze(output)
    if viewport:
        bound=json.loads((HERE/'combined-expectations.json').read_text())
        events={}
        event_file=output/'helper-events.log'
        if event_file.exists():
            for line in event_file.read_text(errors='replace').splitlines():
                if ' ' not in line:continue
                kind,payload=line.split(' ',1)
                if not kind.startswith('ROSM_'):continue
                try:events.setdefault(kind,[]).append(json.loads(payload))
                except ValueError:pass
        states=[s for s in events.get('ROSM_STATE',[]) if s.get('received')]
        controls=events.get('ROSM_CONTROL',[])
        checks={}
        checks['same_native_pose_stream']=bool(states) and max(s['pose_messages'] for s in states)>=bound['minimum_subscribed_pose_messages']
        checks['same_cube_motion']=bool(states) and max(s['falling_z'] for s in states)-min(s['falling_z'] for s in states)>=bound['minimum_observed_cube_drop_m']
        checks['same_joint_motion']=bool(states) and max(s['pendulum_pitch'] for s in states)-min(s['pendulum_pitch'] for s in states)>=bound['minimum_observed_pendulum_pitch_span_rad']
        accepted=[c['op'] for c in controls if c.get('executed') and c.get('accepted')]
        checks['pause_resume_services']=all(op in accepted for op in ['pause','resume'])
        checks['pause_holds_time']=any(a['paused'] and b['paused'] and abs(a['simulation_seconds']-b['simulation_seconds'])<=bound['paused_sim_time_tolerance_seconds'] and b['pose_messages']>a['pose_messages'] for a,b in zip(states,states[1:]))
        checks['resume_advances_time']=any(a['paused'] and not b['paused'] and b['simulation_seconds']>a['simulation_seconds']+bound['resume_time_advancement_min_seconds'] for a,b in zip(states,states[1:]))
        ui_log=(output/'viewport.log').read_text(errors='replace') if (output/'viewport.log').exists() else ''
        checks['gpui_issued_controls']='UI_COMMAND pause' in ui_log and 'UI_COMMAND resume' in ui_log
        checks['owned_camera_helper_clean_exit']='HELPER_EXIT exit status: 0' in ui_log
        result['combined_checks']=checks
        result['combined_observations']={'accepted_controls':accepted,'state_samples':len(states),'final_state':states[-1] if states else None}
        result['passed']=result['passed'] and all(checks.values())
    result['processes_passed']=set(manifest['exit_codes'])==set(commands) and all(code==0 for code in manifest['exit_codes'].values()) and not manifest.get('error') and not errors
    result['passed']=result['passed'] and result['processes_passed']
    (output/'analysis.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result,indent=2))
    return 0 if result['passed'] else 1

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--output',required=True)
    parser.add_argument('--helper',required=True)
    parser.add_argument('--viewport')
    parser.add_argument('--ui-output')
    args=parser.parse_args()
    # Preserve the .app bundle path when its executable is a symlink.
    raise SystemExit(run(Path(args.output).resolve(),Path(args.helper).resolve(),
                        Path(args.viewport).absolute() if args.viewport else None,
                        Path(args.ui_output).resolve() if args.ui_output else None))
