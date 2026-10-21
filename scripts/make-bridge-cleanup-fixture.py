#!/usr/bin/env python3
"""Create an explicit native fault fixture; never modify the production adapters.

The bridge still runs real rclpy and Gazebo. One added owned descendant ignores
shutdown signals so the guardian's existing escalation schedule is observable.
"""
import argparse,json,pathlib,shutil
p=argparse.ArgumentParser();p.add_argument('startup',type=pathlib.Path);p.add_argument('output',type=pathlib.Path);a=p.parse_args()
root=pathlib.Path(__file__).resolve().parents[1];out=a.output.resolve();out.mkdir()
shutil.copytree(root/'workers',out/'workers',ignore=shutil.ignore_patterns('__pycache__','*.pyc'))
shutil.copytree(root/'runtime-inputs',out/'runtime-inputs')
source=out/'workers/bridge/ros.py'
addition='''
# Test-only owned descendant. Real ROS publication below remains unchanged.
import subprocess,os
_delay_path=Path(sys.argv[1]).with_name('cleanup-delay-child.json')
_delay_source="import os,signal,time,json,pathlib,sys;os.setsid();signal.signal(signal.SIGINT,signal.SIG_IGN);signal.signal(signal.SIGTERM,signal.SIG_IGN);signal.signal(signal.SIGHUP,signal.SIG_IGN);pathlib.Path(sys.argv[1]).write_text(json.dumps({'pid':os.getpid(),'token_present':bool(os.environ.get('ROSM_OWNERSHIP_TOKEN'))}));time.sleep(120)"
subprocess.Popen([sys.executable,'-I','-B','-c',_delay_source,str(_delay_path)],stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
_deadline=time.monotonic()+3
while not _delay_path.exists():
    if time.monotonic()>_deadline:raise RuntimeError('cleanup test descendant failed to start')
    time.sleep(.01)
'''
source.write_text(source.read_text().replace('import rclpy\n',addition+'\nimport rclpy\n',1))
startup=json.loads(a.startup.read_text());startup['repository']=str(out)
(out/'startup.json').write_text(json.dumps(startup,indent=2))
(out/'fixture.json').write_text(json.dumps({'purpose':'real native ROS/Gazebo plus one signal-resistant owned descendant','original_repository':str(root),'added_source':addition},indent=2))
print(out/'startup.json')
