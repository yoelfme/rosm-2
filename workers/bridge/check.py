#!/usr/bin/env python3
"""Real native end-to-end bridge proof; no source-built fake ROS/Gazebo implementations."""
import argparse
import bisect
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import time
ROOT=Path(__file__).resolve().parents[2]
p=argparse.ArgumentParser()
p.add_argument('--ros-prefix',type=Path,required=True)
p.add_argument('--ros-lock',type=Path,default=ROOT/'runtime-inputs/ros/pixi.lock',help='the lock the ROS prefix was installed from, when it is not the repository one')
p.add_argument('--harmonic-prefix',type=Path,required=True)
p.add_argument('--harmonic-native',type=Path,required=True)
p.add_argument('--bridge-native',type=Path,required=True)
p.add_argument('--output',type=Path,required=True)
p.add_argument('--domain',type=int,default=93,help='the ROS domain of the check; another one lets a second suite run beside this one')
p.add_argument('--bin',type=Path,default=ROOT/'target/debug',help='the folder holding rosm-supervisor and rosm-bridge, when not the shared target (another worktree may rebuild it meanwhile)')
p.add_argument('--case',choices=['exchange','producer-death','saturation','stale-generation','malformed','publication-policy','native-startup','image-soak','bulk-drop','bulk-fault','reliable-startup','kinds','command-drop'],default='exchange')
a=p.parse_args();a.output=a.output.resolve();a.output.mkdir(parents=True)
revision=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
(a.output/'invocation.json').write_text(json.dumps({'revision':revision,'worktree_status':subprocess.check_output(['git','status','--porcelain'],cwd=ROOT,text=True),'argv':__import__('sys').argv,'sources':{str(f.relative_to(ROOT)):hashlib.sha256(f.read_bytes()).hexdigest() for f in list((ROOT/'workers/bridge').glob('*'))+list((ROOT/'crates/rosm-bridge/src').glob('*.rs')) if f.is_file()}},indent=2))
launch=a.output/'physics-launch.json'
subprocess.run(['python3',str(ROOT/'scripts/harmonic-launch.py'),'--prefix',str(a.harmonic_prefix),'--native',str(a.harmonic_native),'--output',str(launch),'--run-id','bridge-check'],check=True)
# kinds (#322): its own world, mappings and peer; the Gazebo side of the Int32 and String commands is a `gz topic -e` each.
kinds=a.case=='kinds'
spec=json.loads(launch.read_text());spec['args'][-1]=str(ROOT/'workers/bridge'/('kinds.sdf' if kinds else 'world.sdf'))
# The world's gpu_lidar (#213) needs the rendering server environment of docs/development/ros-contexts.md.
H=a.harmonic_prefix.resolve();(a.output/'home').mkdir()
spec['environment'].update({'OGRE2_RESOURCE_PATH':str(H/'lib/OGRE-Next'),'GZ_RENDERING_RESOURCE_PATH':str(H/'share/gz/gz-rendering8'),'GZ_SIM_SYSTEM_PLUGIN_PATH':str(H/'lib/gz-sim-8/plugins'),'HOME':str(a.output/'home')})
launch.write_text(json.dumps(spec,indent=2))
physics=bridge=peer=None
handles=[];echoes={}
def file(name):
 f=(a.output/name).open('w');handles.append(f);return f
try:
 physics=subprocess.Popen([str(a.bin/'rosm-supervisor'),'run',str(launch),str(a.output/'physics')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=file('physics.stderr'),text=True)
 events=file('physics.events.jsonl')
 def physics_event():
  line=physics.stdout.readline();events.write(line);events.flush()
  if not line:raise RuntimeError('physics exited before observation')
  return json.loads(line)['event']
 while physics_event()['type']!='ready':pass
 physics.stdin.write(json.dumps({'type':'request','identity':spec['identity'],'request_id':'1','operation':'observe','arguments':{},'timeout_ms':30000})+'\n');physics.stdin.flush()
 while True:
  e=physics_event()
  if e['type']=='completed':
   if e['outcome']!='success':raise RuntimeError(e)
   break
 selection={'runtime_prefix':str(a.ros_prefix.resolve()),'runtime_lock':str(a.ros_lock.resolve()),'overlays':[],'domain':a.domain,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':str(ROOT),'context_generation':1,'run':{'id':'bridge-check','generation':1}}
 selection_file=a.output/'selection.json';selection_file.write_text(json.dumps(selection,indent=2))
 identity=json.loads(subprocess.check_output([str(a.bin/'rosm-bridge'),'identity',str(selection_file)],text=True))
 mappings=json.loads((ROOT/'workers/bridge'/('kinds-mappings.json' if kinds else 'mappings.json')).read_text())
 if kinds:
  for topic in ('int32','string'):echoes[topic]=subprocess.Popen([str(H/'bin/gz'),'topic','-e','-t','/bridge/'+topic],env=spec['environment'],stdout=file(f'gz-{topic}.stdout'),stderr=subprocess.STDOUT)
  # The Gazebo Int32 publisher of int32_to_ros (#330): 330, 331, ... one `gz topic -p` each.
  echoes['button']=subprocess.Popen(['/bin/sh','-c','trap exit INT; i=330; while :; do "$0" topic -t /bridge/button -m gz.msgs.Int32 -p "data: $i"; i=$((i+1)); sleep .2; done',str(H/'bin/gz')],env=spec['environment'],stdout=file('gz-button.stdout'),stderr=subprocess.STDOUT)
  time.sleep(2)  # the native refuses a command while its Gazebo topic has no subscriber
 if a.case=='saturation':
  for mapping in mappings['mappings']:
   if mapping['kind']=='imu':mapping['qos']={'reliability':'reliable','depth':1}
 # command-drop (#311): the peer's 10 Hz cmd_vel into a reliable ROS command queue of depth 2.
 if a.case=='command-drop':
  for mapping in mappings['mappings']:
   if mapping['kind']=='twist':mapping['qos']['depth']=2
 # The full-ring policy (#215) on a ring of one buffer. bulk-drop: the first ROS exchange's wait for rclpy holds the only lease while the lidar scans, a counted drop.
 # bulk-fault: once the ring has delivered, the ROS worker is stopped for a second (under the 2 s exchange and 3 s heartbeat budgets), a consumer that stops releasing.
 # reliable-startup (#272): the 60 Hz pose mapped reliable, depth 16, as the lab maps its 50 Hz tf.
 if a.case=='reliable-startup':
  for mapping in mappings['mappings']:
   if mapping['kind']=='pose':mapping['qos']['reliability']='reliable'
 if a.case in ('bulk-drop','bulk-fault'):
  for mapping in mappings['mappings']:
   if mapping['kind']=='laser_scan':
    mapping['bulk']['buffers']=1
    if a.case=='bulk-fault':mapping['bulk']['fault_after']=2;mapping['qos']['reliability']='reliable'
 config={'supervisor':str(a.bin/'rosm-supervisor'),'repository':str(ROOT),'ros_selection':selection,'harmonic_prefix':str(a.harmonic_prefix.resolve()),'native':str(a.bridge_native.resolve()),'evidence':str(a.output/'bridge'),'identity':identity,'partition':spec['environment']['GZ_PARTITION'],'world':'rosm_control','mappings':mappings}
 if a.case=='native-startup':
  wrapper=a.output/'delayed-native'
  wrapper.write_text('#!'+str(a.harmonic_prefix.resolve()/'bin/python3.12')+'\nimport os, sys, time\ntime.sleep(3.5)\nos.execv('+repr(str(a.bridge_native.resolve()))+', ['+repr(str(a.bridge_native.resolve()))+', *sys.argv[1:]])\n')
  wrapper.chmod(0o700);config['native']=str(wrapper)
 config_file=a.output/'config.json';config_file.write_text(json.dumps(config,indent=2))
 bridge=subprocess.Popen([str(a.bin/'rosm-bridge'),'serve',str(config_file)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=file('bridge.stderr'),text=True)
 bridge_events=file('bridge.events.jsonl')
 def bridge_line():
  line=bridge.stdout.readline();bridge_events.write(line);bridge_events.flush()
  if not line:raise RuntimeError('bridge CLI ended: '+(a.output/'bridge.stderr').read_text())
  return json.loads(line)
 ready=bridge_line()
 if not ready.get('ready'):raise RuntimeError(ready)
 source_policy=json.loads((a.output/'bridge/bridge.json').read_text())
 expected_policy={'ros_publication_mode':'ASYNCHRONOUS','published_counter':'native_api_accepted','shm_segment_bytes':10485760}
 assert source_policy.get('adapter_policy')==expected_policy,source_policy.get('adapter_policy')
 # The bridge's own Fast DDS profile (#247): written beside bridge.json with the policy's segment, named in no launch environment.
 assert '<segment_size>10485760</segment_size>' in (a.output/'bridge/ros-profile.xml').read_text()
 assert 'RMW_FASTRTPS_PUBLICATION_MODE' not in source_policy['resolved']['environment']
 ros_launch=json.loads((a.output/'bridge/ros/launch.json').read_text())
 assert ros_launch['environment']['RMW_FASTRTPS_PUBLICATION_MODE']=='ASYNCHRONOUS'
 hello=next(json.loads(line) for line in (a.output/'bridge/ros/supervision/worker.stdout.jsonl').read_text().splitlines() if json.loads(line).get('type')=='hello')
 assert hello['dependencies']['ros_publication_mode']=='ASYNCHRONOUS'
 assert hello['dependencies']['published_counter']=='native_api_accepted'
 assert hello['dependencies']['shm_segment_bytes']=='10485760'
 assert 'XMLPARSER' not in (a.output/'bridge/ros/supervision/worker.stderr').read_text(),'Fast DDS refused the bridge profile'
 def status():
  bridge.stdin.write('status\n');bridge.stdin.flush();return bridge_line()
 if a.case=='native-startup':
  # This case measures native initialization, not command-queue overload.
  # Wait for an actual exchange before introducing the reliable command peer.
  deadline=time.monotonic()+10
  while True:
   state=status()
   assert state['state']!='faulted',state
   if state.get('harmonic') is not None:break
   assert time.monotonic()<deadline,'delayed native exchange never completed'
   time.sleep(.05)
 if a.case=='saturation':
  # A full reliable queue drops its oldest message, like a ROS KEEP_LAST publisher (#311): the ROS worker is stopped
  # for a second (under the exchange and heartbeat budgets) while the IMU samples at 30 Hz into a queue of depth 1.
  deadline=time.monotonic()+12
  while True:
   state=status()
   assert state['state']!='faulted',state
   if state['state']=='connected':break
   assert time.monotonic()<deadline,state
   time.sleep(.05)
  before=state['harmonic']['counters']['imu']
  os.kill(state['ros']['pid'],signal.SIGSTOP);time.sleep(1);os.kill(state['ros']['pid'],signal.SIGCONT)
  # The session goes on; the IMU descriptors it delivers after the stall are the newest, in order.
  deadline=time.monotonic()+3;seen=[];published=state['ros']['counters']['imu']['published']
  while time.monotonic()<deadline:
   state=status()
   assert state['state']=='connected',state
   seen+=[q['sequence'] for q in state['harmonic']['packets'] if q['mapping']=='imu']
   time.sleep(.05)
  imu=state['harmonic']['counters']['imu']
  assert imu['reliability']=='reliable' and imu['dropped']>=before['dropped']+20 and imu['pending']<=1,(before,imu)
  assert seen and all(y>x for x,y in zip(seen,seen[1:])),seen
  assert state['ros']['counters']['imu']['published']>=published+30,state['ros']['counters']['imu']
  logged=[line for line in (a.output/'bridge/harmonic/supervision/worker.stderr').read_text().splitlines() if line.startswith('bridge: full reliable queue imu (depth 1) dropped its oldest ')]
  assert logged and len(logged)<=6,logged  # at most one line a second
  result={'status':'passed','before':before,'after':imu,'log':logged}
 elif a.case=='bulk-fault':
  deadline=time.monotonic()+12
  while True:
   state=status()
   assert state['state']!='faulted',state  # the startup drops are not saturation
   if state['state']=='connected' and state['ros']['counters']['scan']['published']>=3:break
   assert time.monotonic()<deadline,state
   time.sleep(.05)
  steady=state['harmonic']['counters']['scan'];assert steady['full']==0 and steady['dropped']>=1,steady
  os.kill(state['ros']['pid'],signal.SIGSTOP);time.sleep(1);os.kill(state['ros']['pid'],signal.SIGCONT)
  deadline=time.monotonic()+8
  while time.monotonic()<deadline:
   state=status()
   if state['state']=='faulted':break
   time.sleep(.05)
  assert state['state']=='faulted' and 'reliable bulk ring saturated: scan after 2 consecutive full rings; evidence '+str(a.output/'bridge') in state['error'] and state['fault_mapping']=='scan',state
  result={'status':'passed','steady_state_counters':steady,'fault':state}
 elif a.case=='reliable-startup':
  # #272: a session started into a running world. The pose fills depth 16 in 0.27 s while the first exchange waits
  # for rclpy; those samples precede every subscriber, so they are dropped and counted, not a fault. Two sessions
  # in a row against one world, as the window starts them after Reset or a second Start; once connected neither drops.
  result={'status':'passed','sessions':[]}
  for n in (1,2):
   if n==2:
    bridge.stdin.write('stop\n');bridge.stdin.flush();bridge.stdin.close()
    stopped=bridge_line();assert stopped['state']=='stopped',stopped
    assert bridge.wait(timeout=10)==0
    second=a.output/'config-2.json';second.write_text(json.dumps({**config,'evidence':str(a.output/'bridge-2')},indent=2))
    bridge=subprocess.Popen([str(a.bin/'rosm-bridge'),'serve',str(second)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=file('bridge-2.stderr'),text=True)
    ready=bridge_line()
    if not ready.get('ready'):raise RuntimeError(ready)
   deadline=time.monotonic()+12
   while True:
    state=status()
    assert state['state']!='faulted',state
    if state['state']=='connected' and state['ros']['counters']['pose']['published']>=30:break
    assert time.monotonic()<deadline,state
    time.sleep(.05)
   startup=state['harmonic']['counters']['pose']
   assert startup['reliability']=='reliable',startup
   time.sleep(2)
   state=status();steady=state['harmonic']['counters']['pose']
   assert state['state']=='connected' and steady['dropped']==startup['dropped'] and steady['received']>=startup['received']+60,(startup,state)
   result['sessions'].append({'startup':startup,'steady':steady})
  # Gazebo discovery may still be settling when a session starts; one session must have hit the window.
  assert any(session['startup']['dropped']>=1 for session in result['sessions']),result
  bridge.stdin.write('stop\n');bridge.stdin.flush();bridge.stdin.close()
  stopped=bridge_line();assert stopped['state']=='stopped',stopped
  assert bridge.wait(timeout=10)==0
 elif a.case=='image-soak':
  # The 640x480 rgb8 camera for 60 s (#214): the frames reach image_peer.py at the camera's rate with strictly increasing stamps, the
  # descriptor sequence seen on every status poll is strictly increasing, and once the world is paused every lease comes back.
  source=json.loads((a.output/'bridge/bridge.json').read_text())['resolved']
  peer_inputs=a.output/'peer-inputs.json';peer_inputs.write_text(json.dumps(source))
  env=source['environment'];env['ROS_LOG_DIR']=str(a.output/'peer-ros-logs')
  peer=subprocess.Popen([str(a.ros_prefix/'bin/python3.12'),'-I','-B',str(ROOT/'workers/bridge/image_peer.py'),str(peer_inputs),str(a.output/'peer'),'60'],env=env,stdout=file('peer.stdout'),stderr=file('peer.stderr'))
  deadline=time.monotonic()+85;polls=[]
  while not (a.output/'peer/result.json').exists():
   if peer.poll() is not None or time.monotonic()>deadline:raise RuntimeError('external native ROS image peer failed: '+(a.output/'peer.stderr').read_text())
   state=status()
   if state['state']=='faulted':raise RuntimeError(state)
   if state.get('harmonic'):
    sequences=[q['sequence'] for q in state['harmonic']['packets'] if q['mapping']=='image']
    polls.append({'elapsed':time.monotonic()+85-deadline,'counters':state['harmonic']['counters']['image'],'published':state['ros']['counters']['image']['published'],'sequences':sequences})
   time.sleep(.25)
  proof=json.loads((a.output/'peer/result.json').read_text())
  if proof['status']!='passed':raise RuntimeError(proof['errors'])
  seen=[q for poll in polls for q in poll['sequences']]
  assert seen and all(b>a for a,b in zip(seen,seen[1:])),'image descriptor sequences are not strictly increasing across status polls'
  physics.stdin.write(json.dumps({'type':'request','identity':spec['identity'],'request_id':'2','operation':'pause','arguments':{},'timeout_ms':20000})+'\n');physics.stdin.flush()
  while True:
   e=physics_event()
   if e['type']=='completed':
    if e['outcome']!='success':raise RuntimeError(e)
    break
  deadline=time.monotonic()+10
  while True:
   state=status();image=state['harmonic']['counters']['image']
   if image['leased']==0 and image['pending']==0:break
   assert time.monotonic()<deadline,f'leases still out after the pause: {image}'
   time.sleep(.25)
  published=state['ros']['counters']['image']['published']
  assert image['received']-image['dropped']==published,(image,published)
  # The reliable contract (#215): drops only before the ring's first release, then none and no fault.
  assert image['full']==0 and state['state']=='connected',(image,state['state'],state.get('error'))
  assert all(poll['counters']['full']==0 for poll in polls),'a full ring during the soak'
  bridge.stdin.write('stop\n');bridge.stdin.flush();bridge.stdin.close()
  stopped=bridge_line();assert stopped['state']=='stopped',stopped
  assert bridge.wait(timeout=10)==0
  # The two pump legs (#247): the Harmonic adapter samples while the ROS adapter publishes, so a frame never waits
  # for a ROS exchange and a pause before its pickup; the lockstep pump never overlapped them. Read from the guardians' journals.
  carried={}  # ROS request id -> the image stamps it carried
  def exchanges(role):
   opened,closed={},{}
   for line in (a.output/f'bridge/{role}/supervision/guardian.jsonl').read_text().splitlines():
    entry=json.loads(line)
    if entry['kind']=='request':
     opened[entry['value']['request_id']]=entry['monotonic_ns']
     if role=='ros':carried[entry['value']['request_id']]=[q['stamp_ns'] for q in entry['value']['arguments']['packets'] if q['mapping']=='image']
    elif entry['kind']=='event' and entry['value']['event'].get('type')=='completed':closed[entry['value']['event']['request_id']]=entry['monotonic_ns']
   return opened,closed
  harmonic_opened,_=exchanges('harmonic');ros_opened,ros_closed=exchanges('ros')
  # The bridge's own Fast DDS profile (#247): a frame reaches the reliable subscriber within 15 ms (median) of the ROS
  # exchange that published it. A plain rclpy probe on this Mac took 24 ms with the default 512 KiB segment, 6 ms with 10 MiB.
  published_at={ns:ros_closed[r] for r,stamps in carried.items() if r in ros_closed for ns in stamps}
  delivery=sorted((f['clock_monotonic_ns']-published_at[f['ns']])/1e6 for f in json.loads((a.output/'peer/frames.json').read_text()) if f['ns'] in published_at)
  assert len(delivery)>=100 and delivery[len(delivery)//2]<=15,f'images reached the subscriber {delivery[len(delivery)//2] if delivery else None} ms after their ROS exchange (median of {len(delivery)})'
  ros_open=sorted((ros_opened[r],ros_closed[r]) for r in ros_opened if r in ros_closed)
  starts=[start for start,_ in ros_open]  # one ROS leg: its exchanges never overlap each other
  overlapped=sum(1 for t in harmonic_opened.values() if (i:=bisect.bisect_left(starts,t)-1)>=0 and t<ros_open[i][1])
  assert overlapped>=len(harmonic_opened)//20,f'the Harmonic leg waited for the ROS leg: {overlapped} of {len(harmonic_opened)} exchanges overlapped one'
  result={'status':'passed','peer':proof,'image':image,'published':published,'overlapped_exchanges':overlapped,'delivery_ms_median':delivery[len(delivery)//2],'max_leased':max(poll['counters']['leased'] for poll in polls),'polls':len(polls),'descriptor_sequences_seen':len(seen),'last_sequence':seen[-1],'bridge':state}
 else:
  source=json.loads((a.output/'bridge/bridge.json').read_text())['resolved']
  peer_inputs=a.output/'peer-inputs.json';peer_inputs.write_text(json.dumps(source))
  env=source['environment'];env['ROS_LOG_DIR']=str(a.output/'peer-ros-logs')
  peer=subprocess.Popen([str(a.ros_prefix/'bin/python3.12'),'-I','-B',str(ROOT/'workers/bridge'/('kinds_peer.py' if kinds else 'peer.py')),str(peer_inputs),str(a.output/'peer')],env=env,stdout=file('peer.stdout'),stderr=file('peer.stderr'))
  deadline=time.monotonic()+(20 if kinds else 12)
  if a.case=='command-drop':
   # The pump's exchanges stop for a second (the bridge CLI stopped, under the exchange and heartbeat budgets) while the
   # peer keeps sending commands; the ROS command queue of depth 2 drops its oldest, counted and logged, and the session goes on.
   while True:
    state=status()
    assert state['state']!='faulted',state
    if state['state']=='connected' and state['ros']['counters']['command']['received']>=3:break
    assert time.monotonic()<deadline,state
    time.sleep(.05)
   os.kill(bridge.pid,signal.SIGSTOP);time.sleep(1);os.kill(bridge.pid,signal.SIGCONT)
   time.sleep(.5);state=status();command=state['ros']['counters']['command']
   assert state['state']=='connected' and command['reliability']=='reliable' and command['capacity']==2 and command['dropped']>=5,state
   logged=[line for line in (a.output/'bridge/ros/supervision/worker.stderr').read_text().splitlines() if line.startswith('bridge: full reliable queue command (depth 2) dropped its oldest ')]
   assert logged,'no drop line in the ROS worker stderr'
   deadline=time.monotonic()+12
  while not (a.output/'peer/result.json').exists():
   if peer.poll() is not None or time.monotonic()>deadline:raise RuntimeError('external native ROS peer failed: '+(a.output/'peer.stderr').read_text())
   state=status()
   if state['state']=='faulted':raise RuntimeError(state)
   time.sleep(.1)
  proof=json.loads((a.output/'peer/result.json').read_text())
  if proof['status']!='passed':raise RuntimeError(proof['errors'])
  before=json.loads((a.output/'peer/heartbeat.json').read_text())
  state=status()
  assert state['ros']['publication_mode']=='ASYNCHRONOUS',state
  assert state['ros']['published_counter']=='native_api_accepted',state
  for mapping in mappings['mappings']:
   counter=state['ros']['counters'][mapping['id']]
   assert counter['capacity']==mapping['qos']['depth'] and counter['pending']<=counter['capacity'],counter
  if a.case=='bulk-drop':
   scan=state['harmonic']['counters']['scan']
   assert scan['buffers']==1 and scan['max_bytes']==4096 and scan['fault_after']==32 and scan['ros_topic']=='/scan' and scan['dropped']>=1 and scan['full']==0 and scan['leased']<=1,scan
   assert state['state']=='connected',state
  if a.case=='producer-death':
   native_pid=state['harmonic']['pid'];os.kill(native_pid,signal.SIGKILL)
   deadline=time.monotonic()+5
   while time.monotonic()<deadline:
    state=status()
    if state['state']=='faulted':break
    time.sleep(.05)
   assert state['state']=='faulted',state
   bridge.stdin.write('stop\n');bridge.stdin.flush();bridge.stdin.close()
   stopped=bridge_line();assert stopped['state']=='stopped' and stopped['error'],stopped
   assert bridge.wait(timeout=10)==0
  else:
   bridge.stdin.write('stop\n');bridge.stdin.flush();bridge.stdin.close()
   stopped=bridge_line();assert stopped['state']=='stopped',stopped
   assert bridge.wait(timeout=10)==0
  time.sleep(.3)
  after=json.loads((a.output/'peer/heartbeat.json').read_text());assert peer.poll() is None and after['elapsed']>before['elapsed']
  result={'status':'passed','bridge':state,'external_peer_survived':True,'native_peer_result':str(a.output/'peer/result.json')}
  if kinds:
   for topic,value in (('int32','data: 322'),('string','data: "rosm-322 0"')):
    echoed=(a.output/f'gz-{topic}.stdout').read_text()
    assert value in echoed,(topic,echoed[:400])
    result['gazebo_'+topic]=echoed.split('\n\n')[:3]
  if a.case=='native-startup':
   source=json.loads((a.output/'bridge/bridge.json').read_text())
   wrapper=a.output/'stopped-native';marker=a.output/'stopped-native-entered'
   wrapper.write_text('#!'+str(a.harmonic_prefix.resolve()/'bin/python3.12')+'\nimport os, sys, time\nfrom pathlib import Path\nPath('+repr(str(marker))+').write_text(str(os.getpid()))\ntime.sleep(20)\nos.execv('+repr(str(a.bridge_native.resolve()))+', ['+repr(str(a.bridge_native.resolve()))+', *sys.argv[1:]])\n')
   wrapper.chmod(0o700);source['config']['native']=str(wrapper)
   source_file=a.output/'stopped-source.json';source_file.write_text(json.dumps(source,indent=2))
   changed=json.loads((a.output/'bridge/harmonic/launch.json').read_text());changed['args'][1]=str(source_file)
   changed_file=a.output/'stopped-launch.json';changed_file.write_text(json.dumps(changed,indent=2))
   evidence=a.output/'stopped-initialization'
   proc=subprocess.Popen([config['supervisor'],'run',str(changed_file),str(evidence)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=file('stopped-initialization.stderr'),text=True)
   try:
    deadline=time.monotonic()+8
    while not marker.exists():
     assert proc.poll() is None and time.monotonic()<deadline,'native wrapper did not start'
     time.sleep(.02)
    stop_at=time.monotonic();proc.stdin.write('{"type":"stop"}\n');proc.stdin.flush()
    proc.wait(timeout=4)
    result['native_initialization_stop_seconds']=time.monotonic()-stop_at
   finally:
    proc.stdin.close()
    if proc.poll() is None:proc.wait(timeout=12)
   stopped_events=[json.loads(line) for line in proc.stdout]
   (a.output/'stopped-initialization.events.json').write_text(json.dumps(stopped_events,indent=2))
   assert not any(event['event']['type']=='completed' for event in stopped_events),stopped_events
   assert any(event['event']['type']=='stopped' and event['event']['successful'] for event in stopped_events),stopped_events
   cleanup=json.loads((evidence/'cleanup.json').read_text())
   assert cleanup['complete'] and not cleanup['term_claimed'] and not cleanup['kill_claimed'],cleanup
  if a.case=='publication-policy':
   rejected=[]
   for name,overrides in [('mode',{'RMW_FASTRTPS_PUBLICATION_MODE':'SYNCHRONOUS'}),('xml',{'RMW_FASTRTPS_USE_QOS_FROM_XML':'1'}),('profile',{'FASTRTPS_DEFAULT_PROFILES_FILE':str(a.output/'bridge/ros-profile.xml')})]:
    changed=json.loads((a.output/'bridge/ros/launch.json').read_text())
    changed['environment'].update(overrides)
    changed_file=a.output/('policy-'+name+'-launch.json');changed_file.write_text(json.dumps(changed,indent=2))
    evidence=a.output/('policy-'+name)
    proc=subprocess.Popen([config['supervisor'],'run',str(changed_file),str(evidence)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=file('policy-'+name+'.stderr'),text=True)
    try:
     proc.wait(timeout=12)
    finally:
     proc.stdin.close()
     if proc.poll() is None:proc.wait(timeout=12)
    policy_events=[json.loads(line) for line in proc.stdout]
    (a.output/('policy-'+name+'.events.json')).write_text(json.dumps(policy_events,indent=2))
    assert not any(e['event']['type']=='ready' for e in policy_events),policy_events
    assert 'bridge ROS publication policy' in (evidence/'worker.stderr').read_text()
    assert json.loads((evidence/'cleanup.json').read_text())['complete'] is True
    rejected.append(name)
   result['publication_policy_rejected_overrides']=rejected
  if a.case in ('stale-generation','malformed'):
   stale=json.loads((a.output/'bridge/ros/launch.json').read_text())
   # The session unlinked the bulk ring after its first exchange, so this second ROS worker gets the inputs without the bulk mapping.
   inputs=json.loads((a.output/'bridge/bridge.json').read_text());inputs['config']['mappings']['mappings']=[m for m in inputs['config']['mappings']['mappings'] if 'bulk' not in m];inputs['rings']={}
   stale_inputs=a.output/'stale-bridge.json';stale_inputs.write_text(json.dumps(inputs));stale['args'][-1]=str(stale_inputs)
   stale_launch=a.output/'stale-launch.json';stale_launch.write_text(json.dumps(stale))
   proc=subprocess.Popen([config['supervisor'],'run',str(stale_launch),str(a.output/'stale-supervision')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=file('stale.stderr'),text=True)
   stale_events=[]
   try:
    for line in proc.stdout:
     event=json.loads(line);stale_events.append(event)
     if event['event']['type']=='ready':break
    old=json.loads(json.dumps(identity));old['run']['generation']=0
    packet={'version':1,'identity':old,'mapping':'clock','sequence':1,'stamp_ns':1,'data':{}}
    if a.case=='malformed':packet={'version':1,'identity':identity,'mapping':'imu','sequence':1,'stamp_ns':1,'data':{'frame':'','orientation':[0,0,0,1],'angular_velocity':[1,2],'linear_acceleration':[0,0,0]}}
    proc.stdin.write(json.dumps({'type':'request','identity':identity,'request_id':'1','operation':'exchange','arguments':{'version':1,'packets':[packet]},'timeout_ms':10000})+'\n');proc.stdin.flush()
    for line in proc.stdout:
     event=json.loads(line);stale_events.append(event)
     if event['event']['type']=='invalidated':break
    assert any(e['event']['type']=='invalidated' for e in stale_events)
   finally:
    proc.stdin.close();proc.wait(timeout=12)
    (a.output/'stale.events.json').write_text(json.dumps(stale_events,indent=2))
   error=(a.output/'stale-supervision/worker.stderr').read_text()
   assert ('stale generation' if a.case=='stale-generation' else 'malformed/nonfinite') in error,error
   result[a.case+'_rejected']=True
finally:
 for echo in echoes.values():
  if echo.poll() is None:echo.send_signal(signal.SIGINT);echo.wait(timeout=10)
 if bridge and bridge.poll() is None:
  try:bridge.stdin.close()
  except Exception:pass
  bridge.wait(timeout=30)
 if peer and peer.poll() is None:
  peer.send_signal(signal.SIGINT);peer.wait(timeout=10)
 if physics:
  if physics.poll() is None:
   try:physics.stdin.write('{"type":"stop"}\n');physics.stdin.flush();physics.stdin.close()
   except Exception:pass
   for line in physics.stdout:events.write(line)
   physics.wait(timeout=12)
 for handle in handles:handle.close()

receipts=list(a.output.rglob('cleanup.json'))
assert receipts and all(json.loads(path.read_text())['complete'] for path in receipts),receipts
result['confirmed_cleanup_receipts']=len(receipts)
(a.output/'result.json').write_text(json.dumps(result,indent=2))
print(json.dumps({'case':a.case,'status':'passed','evidence':str(a.output/'result.json')}))
