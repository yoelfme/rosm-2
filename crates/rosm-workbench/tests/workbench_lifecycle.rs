//! Adversarial protocol peers exercise public ownership boundaries, not ROS data.
use rosm_workbench::client::Client;
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
/// Fixture peers that outlive their test (a failed assert, a read the owner
/// never ends) are killed when the test binary exits; they carry its PID (#261).
extern "C" fn kill_leftover_peers() {
    let pattern = format!("rosm-lifecycle-{}-", std::process::id());
    let Ok(found) = std::process::Command::new("/usr/bin/pgrep")
        .args(["-f", &pattern])
        .output()
    else {
        return;
    };
    for pid in String::from_utf8_lossy(&found.stdout)
        .split_whitespace()
        .filter_map(|pid| pid.parse::<i32>().ok())
    {
        // SAFETY: kill has no memory preconditions; each PID was just matched by this binary's PID.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
}
fn fixture() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static CLEANUP: std::sync::Once = std::sync::Once::new();
    // SAFETY: registers a plain extern "C" fn once; it runs at process exit.
    CLEANUP.call_once(|| unsafe {
        libc::atexit(kill_leftover_peers);
    });
    let path = std::env::temp_dir().join(format!(
        "rosm-lifecycle-{}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}
/// An inert runtime selection: opening a simulation requires one (#189).
fn runtime(root: &std::path::Path) -> PathBuf {
    let path = root.join("runtime.json");
    fs::write(
        &path,
        serde_json::json!({"runtime_prefix":root.join("prefix"),"runtime_lock":root.join("prefix/pixi.lock"),
            "overlays":[],"domain":173,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root,
            "context_generation":1,"run":null})
        .to_string(),
    )
    .unwrap();
    path
}
#[test]
fn stop_before_ready_cannot_be_revived_by_late_worker_frames() {
    let root = fixture();
    let script = root.join("peer.py");
    fs::write(&script, r#"import sys,json,time
identity={'context_id':'protocol-fixture','context_generation':1,'run':None}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
assert json.loads(sys.stdin.readline())['type']=='stop'
for event in [{'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe'],'dependencies':{}}},{'type':'completed','request_id':'1','outcome':'success','detail':{}}]:
 print(json.dumps({'stamp':stamp,'event':event}),flush=True)
time.sleep(1)
"#).unwrap();
    let mut client = Client::spawn(
        std::path::Path::new("/usr/bin/python3"),
        script.to_str().unwrap(),
        &root.join("selection"),
        &root.join("evidence"),
    )
    .unwrap();
    client.stop().unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut observed = 0;
    while observed < 2 && Instant::now() < deadline {
        observed += client.poll().unwrap().len();
        assert!(!client.live, "late Ready reopened a stopped owner lease");
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(observed, 2);
    assert!(client.request("observe", serde_json::json!({})).is_err());
    drop(client);
    // Retain adversarial protocol evidence; backend ownership ends asynchronously.
}

#[test]
fn stopped_simulation_does_not_reconnect_or_overwrite_final_history() {
    use rosm_workbench::backend::{Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script,r#"#!/usr/bin/python3
import sys,json,time,pathlib
identity={'context_id':'protocol-fixture','context_generation':1,'run':{'id':'fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): return json.dumps({'stamp':stamp,'event':e})+'\n'
pathlib.Path(sys.argv[-1]).mkdir()
print(emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe'],'dependencies':{}}}),end='',flush=True)
request=json.loads(sys.stdin.readline())
detail={'identity':identity,'world':{'state':'running'},'scene_connection':{'identity':identity}}
sys.stdout.write(emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':detail})+emit({'type':'invalidated','identity':identity,'reason':'fixture invalidation'})+emit({'type':'stopped','successful':True,'reason':'fixture ended'}));sys.stdout.flush()
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let c = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(4);
    let snapshot = loop {
        let s = c.snapshot();
        // A durable starting row exists before spawn, and process termination
        // precedes terminal history publication. Wait for the public history
        // milestone; ownership and disk persistence are separate assertions.
        if s.runs
            .first()
            .is_some_and(|run| run["status"] == "stopped" && run["historical"] == true)
        {
            break s;
        }
        assert!(Instant::now() < deadline, "{:?}", s.diagnostic);
        thread::sleep(Duration::from_millis(20));
    };
    assert!(!snapshot.is_busy());
    assert_eq!(snapshot.runs[0]["status"], "stopped");
    assert_eq!(snapshot.runs[0]["historical"], true);
    assert!(snapshot.scene.is_none());
    assert!(snapshot.scene_identity.is_none());
    assert!(snapshot.context.is_none());
    let record: serde_json::Value = serde_json::from_reader(
        fs::File::open(
            PathBuf::from(snapshot.runs[0]["evidence"].as_str().unwrap())
                .join("workbench-run.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(record["status"], "stopped");
    assert!(
        record["started_at_unix_ns"].as_u64().is_some(),
        "run creation time was not persisted"
    );
    assert_eq!(
        record["started_at_unix_ns"],
        snapshot.runs[0]["started_at_unix_ns"]
    );
    drop(c);
    // Retain adversarial protocol evidence; backend ownership ends asynchronously.
}

/// Closing the controller with a live simulation joins the backend thread:
/// its `Drop` has released the coordinator's owner pipe by the time `close`
/// returns, and the coordinator sees the owner end (audit 5).
#[test]
fn closing_the_controller_with_a_live_simulation_ends_the_coordinator_owner_pipe() {
    use rosm_workbench::backend::{Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script, format!(r#"#!/usr/bin/python3
import sys,json,pathlib
identity={{'context_id':'protocol-fixture','context_generation':1,'run':{{'id':'fixture','generation':1}}}}
stamp={{'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}}
def emit(e): sys.stdout.write(json.dumps({{'stamp':stamp,'event':e}})+'\n');sys.stdout.flush()
pathlib.Path(sys.argv[-1]).mkdir()
emit({{'type':'ready','hello':{{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe'],'dependencies':{{}}}}}})
request=json.loads(sys.stdin.readline())
emit({{'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{{'identity':identity,'world':{{'state':'running'}},'scene_connection':{{'identity':identity}}}}}})
line=sys.stdin.readline()
pathlib.Path({marker:?}).write_text('eof' if not line else json.loads(line)['type'])
"#, marker = root.join("owner-ended").to_str().unwrap())).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let mut c = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let s = c.snapshot();
        if s.runs.first().is_some_and(|run| run["status"] == "active") {
            break;
        }
        assert!(Instant::now() < deadline, "{:?}", s.diagnostic);
        thread::sleep(Duration::from_millis(20));
    }
    let marker = root.join("owner-ended");
    assert!(!marker.exists(), "the owner pipe ended before close");
    c.close();
    // Drop for Backend released the coordinator client; the fixture writes
    // what ended its input once it reads the end of file.
    let deadline = Instant::now() + Duration::from_secs(3);
    while !marker.exists() {
        assert!(
            Instant::now() < deadline,
            "the coordinator never saw its owner end"
        );
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fs::read_to_string(&marker).unwrap(), "eof");
}

#[test]
fn blocked_measurement_storage_does_not_block_ui_snapshots() {
    use rosm_workbench::backend::{Controller, Startup};
    use std::{
        os::unix::fs::PermissionsExt,
        sync::{Arc, mpsc},
    };
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script,r#"#!/usr/bin/python3
import sys,json,pathlib,os
identity={'context_id':'protocol-fixture','context_generation':1,'run':{'id':'fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): print(json.dumps({'stamp':stamp,'event':e}),flush=True)
output=pathlib.Path(sys.argv[-1]);output.mkdir();os.mkfifo(output.parent/'presentation.json')
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe'],'dependencies':{}}})
request=json.loads(sys.stdin.readline())
emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'identity':identity,'world':{'state':'running'}}})
for line in sys.stdin: pass
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let c = Arc::new(Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    }));
    let (tx, rx) = mpsc::channel();
    let reader = c.clone();
    let handle = thread::spawn(move || {
        loop {
            let s = reader.snapshot();
            if s.scene.is_some() {
                tx.send(()).unwrap();
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
    });
    let responsive = rx.recv_timeout(Duration::from_secs(2)).is_ok();
    // Release the intentionally blocked write even when the regression fails.
    let entry = fs::read_dir(root.join("runs"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let bytes = fs::read(entry.join("presentation.json")).unwrap();
    assert!(!bytes.is_empty());
    fs::remove_file(entry.join("presentation.json")).unwrap();
    handle.join().unwrap();
    drop(c);
    assert!(
        responsive,
        "measurement disk I/O held the public UI snapshot mutex"
    );
    // Retain adversarial protocol evidence; backend ownership ends asynchronously.
}

#[test]
fn invalidated_live_context_rejects_late_success_without_reconnecting() {
    use rosm_workbench::backend::{Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script, r#"#!/usr/bin/python3
import sys,json,pathlib
identity={'context_id':'protocol-fixture','context_generation':1,'run':{'id':'fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): return json.dumps({'stamp':stamp,'event':e})+'\n'
pathlib.Path(sys.argv[-1]).mkdir()
print(emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe'],'dependencies':{}}}),end='',flush=True)
request=json.loads(sys.stdin.readline())
detail={'identity':identity,'world':{'state':'running'},'scene_connection':{'identity':identity}}
sys.stdout.write(emit({'type':'invalidated','identity':identity,'reason':'fixture invalidated'})+emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':detail}));sys.stdout.flush()
for line in sys.stdin: pass
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let controller = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let state = controller.snapshot();
        if state.world.display() == "Invalidated" {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "late success replaced invalidation: {}",
            state.world.display()
        );
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(100));
    let state = controller.snapshot();
    assert_eq!(state.world.display(), "Invalidated");
    assert!(state.scene.is_none() && state.scene_identity.is_none() && state.context.is_none());
    assert!(
        state.runs.iter().all(|run| run["status"] != "active"),
        "invalidated observation became active history"
    );
    drop(controller);
    // Retain adversarial protocol evidence; backend ownership ends asynchronously.
}

#[test]
fn latest_topic_selection_requeues_and_never_accepts_an_obsolete_sample() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script,r#"#!/usr/bin/python3
import sys,json,pathlib,threading,time
identity={'context_id':'protocol-fixture','context_generation':1,'run':{'id':'fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): print(json.dumps({'stamp':stamp,'event':e}),flush=True)
def done(r,d): emit({'type':'completed','request_id':r['request_id'],'outcome':'success','detail':d})
pathlib.Path(sys.argv[-1]).mkdir()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','graph','sample'],'dependencies':{}}})
pending=False
for line in sys.stdin:
 r=json.loads(line)
 if r['type']=='stop': break
 op=r['operation']
 if op=='observe':
  selection={'runtime_prefix':'/fixture','runtime_lock':'/fixture/lock','overlays':[],'domain':98,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':'/fixture','context_generation':1,'run':None}
  done(r,{'identity':identity,'world':{'state':'running'},'scene_connection':{'identity':identity,'ros_selection':selection}})
 elif op=='graph': done(r,{'nodes':[],'topics':[{'name':'/A','types':['fixture/msg/Value']},{'name':'/B','types':['fixture/msg/Value']}]})
 elif op=='sample':
  if pending: emit({'type':'rejected','request_id':r['request_id'],'reason':'sample already pending'}); continue
  pending=True
  pathlib.Path(__file__).with_name('pending').write_text(r['arguments']['topic'])
  def finish(request):
   global pending
   time.sleep(.4)
   pending=False
   done(request,{'topic':request['arguments']['topic'],'type':request['arguments']['type'],'value':request['arguments']['topic']})
  threading.Thread(target=finish,args=(r,)).start()
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let c = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while c.snapshot().graph.is_none() {
        assert!(Instant::now() < deadline, "{:?}", c.snapshot().diagnostic);
        thread::sleep(Duration::from_millis(10));
    }
    c.send(Command::Sample {
        name: "/A".into(),
        kind: "fixture/msg/Value".into(),
    });
    while !root.join("pending").exists() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
    c.send(Command::Sample {
        name: "/B".into(),
        kind: "fixture/msg/Value".into(),
    });
    loop {
        let s = c.snapshot();
        if let Some(sample) = s.sample {
            assert_eq!(
                sample["topic"], "/B",
                "obsolete A result painted after B selection"
            );
            break;
        }
        assert!(
            Instant::now() < deadline,
            "latest selection not delivered: {:?}",
            s.diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    }
    drop(c);
}

#[test]
fn startup_owner_loss_retains_an_interrupted_simulation_record() {
    use rosm_workbench::backend::{Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script,"#!/usr/bin/python3\nimport sys,pathlib\npathlib.Path(sys.argv[-1]).mkdir()\nfor line in sys.stdin: pass\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    fs::write(
        root.join("package.xml"),
        "<package><name>fixture</name><version>0.0.0</version></package>",
    )
    .unwrap();
    let runs = root.join("runs");
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "startup_interruption_child", "--nocapture"])
        .env("ROSM_STARTUP_TEST_ROOT", &root)
        .stdout(fs::File::create(root.join("child.stdout")).unwrap())
        .stderr(fs::File::create(root.join("child.stderr")).unwrap())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.join("owner-started").exists() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    let reopened = Controller::start(Startup {
        workspace: Some(root.clone()),
        evidence_root: Some(runs),
        ..Default::default()
    });
    loop {
        let s = reopened.snapshot();
        if !s.runs.is_empty() {
            assert_eq!(s.runs[0]["status"], "interrupted or outcome unknown");
            assert_eq!(s.runs[0]["historical"], true);
            assert!(s.context.is_none() && !s.is_busy());
            break;
        }
        assert!(
            Instant::now() < deadline,
            "starting run vanished after owner loss"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn startup_interruption_child() {
    use rosm_workbench::backend::{Controller, Startup};
    let Some(root) = std::env::var_os("ROSM_STARTUP_TEST_ROOT").map(PathBuf::from) else {
        return;
    };
    let c = Controller::start(Startup {
        supervisor: Some(root.join("supervisor")),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(root.join("simulation.json")),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    while !c.snapshot().is_busy() {
        thread::sleep(Duration::from_millis(10));
    }
    fs::write(root.join("owner-started"), b"before native Ready").unwrap();
    loop {
        thread::sleep(Duration::from_secs(1));
    }
}

#[test]
fn stopped_recording_retains_last_observation_without_claiming_live_or_finalized_state() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script,r#"#!/usr/bin/python3
import sys,json,pathlib
identity={'context_id':'fixture','context_generation':1,'run':{'id':'recording-fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): print(json.dumps({'stamp':stamp,'event':e}),flush=True)
pathlib.Path(sys.argv[-1]).mkdir()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe'],'dependencies':{}}})
for line in sys.stdin:
 request=json.loads(line)
 if request['type']=='stop':
  emit({'type':'stopped','successful':True,'reason':'fixture stopped without recording finalization observation'});break
 emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'identity':identity,'world':{'state':'running'},'recording':{'active':True,'bag':'fixture.sqlite3'}}})
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let c = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while c
        .snapshot()
        .runs
        .first()
        .is_none_or(|r| r["bags"]["current"]["active"] != true)
    {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
    c.send(Command::Stop);
    loop {
        let s = c.snapshot();
        if let Some(record) = s.runs.first()
            && record["historical"] == true
        {
            assert!(record["bags"]["current"].is_null());
            assert_eq!(record["bags"]["last_observed"]["active"], true);
            assert!(record["bags"]["last_observed"].get("finalized").is_none());
            assert_eq!(record["identity"]["run"]["id"], "recording-fixture");
            break;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn observer_request_saturation_does_not_close_simulation_owner_lease() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script, r#"#!/usr/bin/python3
import sys,json,pathlib,threading,time
root=pathlib.Path(__file__).parent
identity={'context_id':'fixture','context_generation':1,'run':{'id':'simulation','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): print(json.dumps({'stamp':stamp,'event':e}),flush=True)
def done(r,d): emit({'type':'completed','request_id':r['request_id'],'outcome':'success','detail':d})
pathlib.Path(sys.argv[-1]).mkdir()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','graph','sample'],'dependencies':{}}})
pending=[]
if sys.argv[1]=='ros-context':
 def release():
  while not (root/'release').exists(): time.sleep(.01)
  for r in pending[1:]: done(r,{'nodes':[],'topics':[]})
 threading.Thread(target=release,daemon=True).start()
for line in sys.stdin:
 r=json.loads(line)
 if r['type']=='stop': break
 if r['operation']=='observe':
  selection={'runtime_prefix':'/fixture','runtime_lock':'/fixture/lock','overlays':[],'domain':98,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':'/fixture','context_generation':1,'run':None}
  done(r,{'identity':identity,'world':{'state':'running'},'scene_connection':{'identity':identity,'ros_selection':selection}})
 elif r['operation']=='graph':
  if not pending: done(r,{'nodes':[],'topics':[]}); pending.append(None)
  else:
   pending.append(r); (root/'pending-count').write_text(str(len(pending)-1))
 elif r['operation']=='sample': done(r,{'topic':r['arguments']['topic'],'type':r['arguments']['type'],'value':42})
(root/('observer-closed' if sys.argv[1]=='ros-context' else 'simulation-closed')).write_text('EOF')
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let c = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(6);
    while c.snapshot().graph.is_none() {
        assert!(Instant::now() < deadline, "{:?}", c.snapshot().diagnostic);
        thread::sleep(Duration::from_millis(10));
    }
    for count in 1..=32 {
        c.send(Command::Graph);
        while fs::read_to_string(root.join("pending-count")).unwrap_or_default()
            != count.to_string()
        {
            assert!(
                Instant::now() < deadline,
                "graph {count}: {:?}",
                c.snapshot().diagnostic
            );
            thread::sleep(Duration::from_millis(5));
        }
    }
    c.send(Command::Sample {
        name: "/value".into(),
        kind: "fixture/msg/Value".into(),
    });
    thread::sleep(Duration::from_millis(200));
    let state = c.snapshot();
    assert!(
        state.is_busy(),
        "observer capacity dropped owned simulation: {:?}",
        state.diagnostic
    );
    assert!(
        !root.join("simulation-closed").exists(),
        "simulation owner lease closed by observer saturation"
    );
    fs::write(root.join("release"), "release graph completions").unwrap();
    while c.snapshot().sample.is_none() {
        assert!(
            Instant::now() < deadline,
            "queued sample was lost: {:?}",
            c.snapshot().diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(c.snapshot().sample.unwrap()["value"], 42);
    assert!(c.snapshot().is_busy());
}

/// Selecting a node sends two requests. When the observer queue is full, a
/// send fails. Whether the first or the second send fails, both tables keep
/// the previous selection and no section waits for a completion that never
/// comes. The next selection after the queue drains works (#79, #81).
#[test]
fn select_node_changes_nothing_when_a_request_cannot_be_sent() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use rosm_workbench::state::{LifecycleState, ParameterState};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script, r#"#!/usr/bin/python3
import sys,json,pathlib,threading,time
root=pathlib.Path(__file__).parent
identity={'context_id':'fixture','context_generation':1,'run':{'id':'simulation','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): print(json.dumps({'stamp':stamp,'event':e}),flush=True)
def done(r,d): emit({'type':'completed','request_id':r['request_id'],'outcome':'success','detail':d})
pathlib.Path(sys.argv[-1]).mkdir()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','graph','sample','list_parameters','get_lifecycle_state','get_available_transitions','change_lifecycle_state'],'dependencies':{}}})
nodes={'nodes':[{'name':'alpha','namespace':'/','ownership':'external_or_unknown'}],'topics':[]}
def fq(r): a=r['arguments']; return a['namespace'].rstrip('/')+'/'+a['node']
def answer(r):
 op=r['operation']
 if op=='graph': done(r,nodes)
 elif op=='list_parameters':
  node=fq(r); done(r,{'node':node,'service':node+'/describe_parameters','listed_by':node+'/list_parameters','parameters':[]})
 elif op=='get_lifecycle_state': done(r,{'node':fq(r),'service':None,'reachable':True,'managed':False})
pending=[]
released=False
lock=threading.Lock()
if sys.argv[1]=='ros-context':
 def release():
  global released
  while not (root/'release').exists(): time.sleep(.01)
  with lock:
   released=True
   for r in pending: answer(r)
 threading.Thread(target=release,daemon=True).start()
first=True
for line in sys.stdin:
 r=json.loads(line)
 if r['type']=='stop': break
 op=r['operation']
 if op=='observe':
  selection={'runtime_prefix':'/fixture','runtime_lock':'/fixture/lock','overlays':[],'domain':98,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':'/fixture','context_generation':1,'run':None}
  done(r,{'identity':identity,'world':{'state':'running'},'scene_connection':{'identity':identity,'ros_selection':selection}})
 elif op=='graph' and first:
  first=False; done(r,nodes)
 else:
  with lock:
   if released: answer(r)
   else:
    pending.append(r); (root/'pending-count').write_text(str(len(pending)))
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let c = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(6);
    while c.snapshot().graph.is_none() {
        assert!(Instant::now() < deadline, "{:?}", c.snapshot().diagnostic);
        thread::sleep(Duration::from_millis(10));
    }
    let pending_count = || fs::read_to_string(root.join("pending-count")).unwrap_or_default();
    // The first graph selects its default node, alpha, as a click would
    // (#173): its list and get state requests take the first two slots.
    while pending_count() != "2" {
        assert!(Instant::now() < deadline, "{:?}", c.snapshot().diagnostic);
        thread::sleep(Duration::from_millis(5));
    }
    let before = c.snapshot();
    let tables = |state: &rosm_workbench::state::WorkbenchState| {
        format!("{:?} {:?}", state.parameters, state.lifecycle)
    };
    assert_eq!(
        before.parameters.node.as_ref().map(|n| n.fully_qualified()),
        Some("/alpha".to_owned())
    );
    for count in 3..=31 {
        c.send(Command::Graph);
        while pending_count() != count.to_string() {
            assert!(
                Instant::now() < deadline,
                "graph {count}: {:?}",
                c.snapshot().diagnostic
            );
            thread::sleep(Duration::from_millis(5));
        }
    }
    let unchanged =
        |state: &rosm_workbench::state::WorkbenchState| tables(state) == tables(&before);
    let select = || {
        c.send(Command::SelectNode {
            name: "alpha".into(),
            namespace: "/".into(),
        })
    };
    // The list request takes the last slot and the get state request is refused.
    select();
    while c
        .snapshot()
        .diagnostic
        .as_deref()
        .is_none_or(|d| !d.contains("capacity"))
    {
        assert!(Instant::now() < deadline, "{:?}", c.snapshot().diagnostic);
        thread::sleep(Duration::from_millis(5));
    }
    while pending_count() != "32" {
        assert!(Instant::now() < deadline, "{:?}", c.snapshot().diagnostic);
        thread::sleep(Duration::from_millis(5));
    }
    let state = c.snapshot();
    assert!(
        unchanged(&state),
        "{:?} {:?}",
        state.parameters,
        state.lifecycle
    );
    // Now the list request itself is refused.
    select();
    thread::sleep(Duration::from_millis(200));
    let state = c.snapshot();
    assert_eq!(pending_count(), "32");
    assert!(
        unchanged(&state),
        "{:?} {:?}",
        state.parameters,
        state.lifecycle
    );
    assert!(
        state
            .diagnostic
            .as_deref()
            .is_some_and(|d| d.contains("capacity")),
        "{:?}",
        state.diagnostic
    );
    // The queue drains. The requests still in flight are the default
    // selection's, so its answers land; the stray list completion lands on
    // no table.
    fs::write(root.join("release"), "release queued completions").unwrap();
    select();
    while !matches!(
        c.snapshot().parameters.state,
        ParameterState::Listed { count: 0 }
    ) || !matches!(c.snapshot().lifecycle.state, LifecycleState::NotManaged)
    {
        assert!(
            Instant::now() < deadline,
            "{:?} {:?} {:?}",
            c.snapshot().diagnostic,
            c.snapshot().parameters,
            c.snapshot().lifecycle
        );
        thread::sleep(Duration::from_millis(10));
    }
    assert!(c.snapshot().is_busy());
}

#[test]
fn explicit_repository_follows_simulation_and_observer_without_changing_process_environment() {
    use rosm_workbench::backend::{Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    for name in ["workers", "scripts", "runtime-inputs"] {
        fs::create_dir(root.join(name)).unwrap();
    }
    let script = root.join("supervisor");
    fs::write(&script,r#"#!/usr/bin/python3
import os,pathlib,sys,json
root=pathlib.Path(__file__).parent
(root/('selected-'+sys.argv[1])).write_text(os.environ['ROSM_REPOSITORY'])
(root/('argv-'+sys.argv[1])).write_text(json.dumps(sys.argv[2:]))
pathlib.Path(sys.argv[-1]).mkdir()
identity={'context_id':'fixture','context_generation':1,'run':{'id':'fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(event): print(json.dumps({'stamp':stamp,'event':event}),flush=True)
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','graph'],'dependencies':{}}})
for line in sys.stdin:
 request=json.loads(line)
 if request['type']=='stop': break
 selection={'runtime_prefix':'/fixture','runtime_lock':'/fixture/lock','overlays':[],'domain':98,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':'/fixture','context_generation':1,'run':None}
 detail={'nodes':[],'topics':[]} if request['operation']=='graph' else {'identity':identity,'world':{'state':'running'},'scene_connection':{'identity':identity,'ros_selection':selection}}
 emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':detail})
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(root.join("simulation.json"), "{}").unwrap();
    let before = std::env::var_os("ROSM_REPOSITORY");
    let controller = Controller::start(Startup {
        repository: Some(root.clone()),
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(root.join("simulation.json")),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while controller.snapshot().graph.is_none() {
        assert!(
            Instant::now() < deadline,
            "{:?}",
            controller.snapshot().diagnostic
        );
        thread::sleep(Duration::from_millis(5));
    }
    for role in ["reset-run", "ros-context"] {
        assert_eq!(
            fs::read_to_string(root.join(format!("selected-{role}"))).unwrap(),
            fs::canonicalize(&root).unwrap().to_string_lossy()
        );
    }
    assert_eq!(std::env::var_os("ROSM_REPOSITORY"), before);
    // The coordinator receives the configuration, the selected runtime
    // selection, the startup's Harmonic binary and its evidence folder (#189).
    let argv: Vec<String> =
        serde_json::from_str(&fs::read_to_string(root.join("argv-reset-run")).unwrap()).unwrap();
    assert_eq!(argv.len(), 4, "{argv:?}");
    assert_eq!(argv[0], root.join("simulation.json").to_string_lossy());
    assert_eq!(argv[1], root.join("runtime.json").to_string_lossy());
    assert_eq!(argv[2], root.join("harmonic-native").to_string_lossy());
    assert!(argv[3].ends_with("/coordinator"), "{argv:?}");
    assert!(controller.snapshot().is_busy());
    drop(controller);
}

#[test]
fn opening_a_simulation_without_a_runtime_selected_is_refused_naming_the_step() {
    use rosm_workbench::backend::{Controller, Startup};
    let root = fixture();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let controller = Controller::start(Startup {
        supervisor: Some(root.join("absent-supervisor")),
        evidence_root: Some(root.join("runs")),
        harmonic_native: Some(root.join("harmonic-native")),
        start_simulation: Some(selection),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    let diagnostic = loop {
        if let Some(diagnostic) = controller.snapshot().diagnostic {
            break diagnostic;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(diagnostic, "Select a runtime before opening a simulation");
    assert!(
        !root.join("runs").exists(),
        "no run record for a refused open"
    );
    drop(controller);
}

#[test]
fn a_reset_completion_that_is_not_paused_at_time_zero_shows_a_failed_reset() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use rosm_workbench::state::{World, WorldOperation};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script, r#"#!/usr/bin/python3
import sys,json,pathlib
identity={'context_id':'protocol-fixture','context_generation':1,'run':{'id':'fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): print(json.dumps({'stamp':stamp,'event':e}),flush=True)
pathlib.Path(sys.argv[-1]).mkdir()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','reset'],'dependencies':{}}})
for line in sys.stdin:
 request=json.loads(line)
 if request['type']=='stop': break
 # The same identity answers every request, so a reset never advances the generation.
 emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'identity':identity,'world':{'state':'running','simulation_ns':1500},'scene_connection':{'identity':identity}}})
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let controller = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while controller.snapshot().world != World::Running {
        assert!(
            Instant::now() < deadline,
            "{:?}",
            controller.snapshot().diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    }
    controller.send(Command::Reset);
    let state = loop {
        let state = controller.snapshot();
        if matches!(state.world, World::Failed { .. }) {
            break state;
        }
        assert!(
            Instant::now() < deadline,
            "failed reset was skipped: {} / {:?}",
            state.world.display(),
            state.diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    };
    let reason = "world not paused, simulation time not zero, generation not advanced by one";
    assert_eq!(
        state.world,
        World::Failed {
            operation: WorldOperation::Reset,
            reason: reason.into()
        }
    );
    assert_eq!(state.world.display(), format!("reset failed: {reason}"));
    // The status region shows the failed state while the original reason
    // stays in the diagnostic and the log (#78).
    let [_, world_status, _, _] = state.status_nodes();
    assert_eq!(world_status.id, "world-status");
    assert_eq!(world_status.label, "reset failed, original diagnostic kept");
    assert_eq!(world_status.tone, rosm_workbench::state::Tone::Coral);
    assert_eq!(state.diagnostic.as_deref(), Some(reason));
    assert!(
        state
            .log
            .iter()
            .any(|line| line.text == format!("reset failed: {reason}")),
        "{:?}",
        state.log
    );
    assert!(
        state.is_busy(),
        "a failed reset must not release the simulation lease"
    );
    drop(controller);
    // Retain adversarial protocol evidence; backend ownership ends asynchronously.
}

/// A confirmed reset reads `resetting, generation 1 → 2` until the
/// coordinator reports the world paused at zero on the next generation, then
/// `reset, paused`; the clock chip shows 0.000 s and the Scene chip the generation, the
/// run's, as the protocol identity carries it (#147, #350).
#[test]
fn a_confirmed_reset_reads_resetting_until_observed_paused_at_zero_on_the_next_generation() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use rosm_workbench::state::{Tone, World};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script, r#"#!/usr/bin/python3
import sys,json,pathlib,time
run={'id':'fixture','generation':1}
identity={'context_id':'protocol-fixture','context_generation':1,'run':run}
def emit(e): print(json.dumps({'stamp':{'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None},'event':e}),flush=True)
pathlib.Path(sys.argv[-1]).mkdir()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','reset'],'dependencies':{}}})
ns=4200000000
for line in sys.stdin:
 request=json.loads(line)
 if request['type']=='stop': break
 if request.get('operation')=='reset':
  time.sleep(0.4)
  run['generation']+=1
  ns=0
 emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'identity':identity,'world':{'state':'paused','simulation_ns':ns},'programs_stopped':True,'scene_connection':{'identity':identity}}})
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let controller = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    let wait = |label: &str| loop {
        let phrase = controller.snapshot().simulation_phrase();
        if phrase.label == label {
            break phrase;
        }
        assert!(
            Instant::now() < deadline,
            "{label:?}, last {:?}",
            phrase.label
        );
        thread::sleep(Duration::from_millis(5));
    };
    wait("paused");
    // The time moved to the clock chip (#361); the world still reports it.
    let scene = controller.snapshot().scene.expect("the open simulation");
    assert_eq!(scene["world"]["simulation_ns"], 4_200_000_000_u64);
    controller.send(Command::Reset);
    assert_eq!(wait("resetting, generation 1 → 2").tone, Tone::Amber);
    wait("reset, paused");
    assert_eq!(controller.snapshot().world, World::Paused);
    let scene = controller.snapshot().scene.clone().unwrap();
    assert_eq!(scene["identity"]["run"]["generation"], 2);
    drop(controller);
}

/// A reset the coordinator refuses after the dialog confirmed it: the
/// program stop or the backend reset fails. The phrase reads `reset failed,
/// original diagnostic kept`, never `reset, paused at 0.000 s`, and the
/// coordinator's own text stays in the diagnostic (#147).
#[test]
fn a_reset_whose_program_stop_or_backend_reset_fails_keeps_the_original_diagnostic() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use rosm_workbench::state::{Tone, World, WorldOperation};
    use std::os::unix::fs::PermissionsExt;
    for failure in [
        "stopping_programs: program did not exit after kill",
        "resetting_world: Harmonic reset_world failed: no world loaded",
    ] {
        let root = fixture();
        let script = root.join("supervisor");
        fs::write(&script, format!(r#"#!/usr/bin/python3
import sys,json,pathlib
identity={{'context_id':'protocol-fixture','context_generation':1,'run':{{'id':'fixture','generation':1}}}}
stamp={{'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}}
def emit(e): print(json.dumps({{'stamp':stamp,'event':e}}),flush=True)
pathlib.Path(sys.argv[-1]).mkdir()
emit({{'type':'ready','hello':{{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','reset'],'dependencies':{{}}}}}})
for line in sys.stdin:
 request=json.loads(line)
 if request['type']=='stop': break
 if request.get('operation')=='reset':
  emit({{'type':'completed','request_id':request['request_id'],'outcome':'failure','detail':{failure:?}}})
 else:
  emit({{'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{{'identity':identity,'world':{{'state':'paused','simulation_ns':4200000000}},'scene_connection':{{'identity':identity}}}}}})
"#)).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        let selection = root.join("simulation.json");
        fs::write(&selection, "{}").unwrap();
        let controller = Controller::start(Startup {
            supervisor: Some(script),
            evidence_root: Some(root.join("runs")),
            start_simulation: Some(selection),
            selection: Some(runtime(&root)),
            harmonic_native: Some(root.join("harmonic-native")),
            ..Default::default()
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        while controller.snapshot().world != World::Paused {
            assert!(
                Instant::now() < deadline,
                "{:?}",
                controller.snapshot().diagnostic
            );
            thread::sleep(Duration::from_millis(10));
        }
        controller.send(Command::Reset);
        let state = loop {
            let state = controller.snapshot();
            assert!(
                !state.simulation_phrase().label.starts_with("reset, paused"),
                "{failure}: a failed reset read as done"
            );
            if matches!(state.world, World::Failed { .. }) {
                break state;
            }
            assert!(
                Instant::now() < deadline,
                "{failure}: {:?}",
                state.diagnostic
            );
            thread::sleep(Duration::from_millis(5));
        };
        assert!(matches!(
            state.world,
            World::Failed {
                operation: WorldOperation::Reset,
                ..
            }
        ));
        let phrase = state.simulation_phrase();
        assert_eq!(phrase.label, "reset failed, original diagnostic kept");
        assert_eq!(phrase.tone, Tone::Coral);
        assert!(
            state
                .diagnostic
                .as_deref()
                .is_some_and(|d| d.contains(failure)),
            "{failure}: {:?}",
            state.diagnostic
        );
        drop(controller);
    }
}

/// A reset the coordinator completes as a failure whose detail is its
/// `{"cause", "identity"}` object, as a model that did not land (#202): the
/// diagnostic and the failed world read the cause text, not the JSON.
#[test]
fn a_reset_failure_with_a_cause_object_shows_the_cause_text() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use rosm_workbench::state::{World, WorldOperation};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script, r#"#!/usr/bin/python3
import sys,json,pathlib
identity={'context_id':'protocol-fixture','context_generation':1,'run':{'id':'fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): print(json.dumps({'stamp':stamp,'event':e}),flush=True)
pathlib.Path(sys.argv[-1]).mkdir()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','reset'],'dependencies':{}}})
for line in sys.stdin:
 request=json.loads(line)
 if request['type']=='stop': break
 if request.get('operation')=='reset':
  emit({'type':'completed','request_id':request['request_id'],'outcome':'failure','detail':{'cause':'spawn: Failure: model box: not in the scene state after 10 s','identity':identity}})
 else:
  emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'identity':identity,'world':{'state':'paused','simulation_ns':0},'scene_connection':{'identity':identity}}})
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let controller = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while controller.snapshot().world != World::Paused {
        assert!(
            Instant::now() < deadline,
            "{:?}",
            controller.snapshot().diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    }
    controller.send(Command::Reset);
    let state = loop {
        let state = controller.snapshot();
        if matches!(state.world, World::Failed { .. }) {
            break state;
        }
        assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
        thread::sleep(Duration::from_millis(5));
    };
    let reason = "failed: spawn: Failure: model box: not in the scene state after 10 s";
    assert_eq!(
        state.world,
        World::Failed {
            operation: WorldOperation::Reset,
            reason: reason.into()
        }
    );
    assert_eq!(state.diagnostic.as_deref(), Some(reason));
    drop(controller);
}

/// A workspace, inert runtime prefix and scripted supervisor for an owned
/// program run. The run-private branch emits `stop_escalated` phases after the
/// stop control arrives, gated on marker files so each state is observable.
fn escalation_fixture(case: &str) -> (PathBuf, rosm_workbench::backend::Startup) {
    use rosm_workbench::backend::Startup;
    use std::os::unix::fs::{PermissionsExt, symlink};
    let root = fixture();
    for path in [
        "workspace/pkg",
        "assets/workers",
        "assets/scripts",
        "assets/runtime-inputs",
        "prefix/bin",
        "prefix/conda-meta",
        "prefix/lib/python3.12/site-packages/rclpy",
        "runs",
    ] {
        fs::create_dir_all(root.join(path)).unwrap();
    }
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("case"), case).unwrap();
    fs::write(root.join("workspace/pkg/package.xml"),"<package><name>fixture</name><version>1</version><export><build_type>ament_python</build_type></export></package>").unwrap();
    fs::write(
        root.join("workspace/program.py"),
        "# protocol peer handles this fixture",
    )
    .unwrap();
    for helper in ["workspace_operation.py", "workspace_program.py"] {
        fs::write(
            root.join("assets/workers").join(helper),
            "# selected fixture asset",
        )
        .unwrap();
    }
    // The console session worker is the real one: the scripted supervisor
    // runs it, so the shell really attaches to the test's terminal (#100).
    fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workers/console_session.py"),
        root.join("assets/workers/console_session.py"),
    )
    .unwrap();
    symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
    fs::write(
        root.join("prefix/bin/colcon"),
        "# not executed by protocol peer",
    )
    .unwrap();
    fs::write(
        root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        "inert metadata; not loaded",
    )
    .unwrap();
    fs::write(root.join("runtime.lock"), "version: 6\n").unwrap();
    // The workspace environment's manifest beside the selection and the
    // pixi the install runs (#121); the scripted supervisor plays pixi.
    fs::write(root.join("pixi.toml"), "[workspace]\n").unwrap();
    // The fake pixi prints, rewrites the lock in one case, and exits once the
    // test allows it (#121, #140). It never solves anything.
    fs::write(
        root.join("pixi"),
        format!(
            "#!/bin/sh\necho \"solved $1 $2 $3\"\n[ \"$(cat {root}/case)\" = install-changes-lock ] && printf 'version: 6\\npackages: []\\n' > {root}/runtime.lock\n[ \"$(cat {root}/case)\" = install-creates-prefix ] && mv {root}/prefix-solved {root}/prefix\nwhile [ ! -e {root}/install-finish ]; do sleep 0.01; done\n",
            root = root.display()
        ),
    )
    .unwrap();
    fs::set_permissions(root.join("pixi"), fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("selection.json");
    fs::write(&selection,serde_json::json!({"runtime_prefix":root.join("prefix"),"runtime_lock":root.join("runtime.lock"),"overlays":[],"domain":86,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root.join("workspace"),"context_generation":1,"run":null}).to_string()).unwrap();
    let supervisor = root.join("supervisor");
    fs::write(&supervisor, r#"#!/usr/bin/python3
import json,pathlib,sys,time
root=pathlib.Path(__file__).parent
if sys.argv[1]=='ros-context':
 identity={'context_id':'fixture-observer','context_generation':1,'run':None}
 stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
 def emit(event): print(json.dumps({'stamp':stamp,'event':event}),flush=True)
 emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['graph'],'dependencies':{}}})
 for line in sys.stdin:
  request=json.loads(line)
  if request['type']=='stop': break
  # Each request is one line, so a test counts the graph timer's requests (#137).
  with open(root/'observer-requests.log','a') as log: log.write(request['operation']+'\n')
  # A test writes graph-nodes.json to make discovery find nodes late (#162 F3).
  nodes=json.loads((root/'graph-nodes.json').read_text()) if (root/'graph-nodes.json').exists() else []
  emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'nodes':nodes,'topics':[]}})
 sys.exit(0)
launch=json.loads(sys.stdin.readline());directory=pathlib.Path(sys.argv[2]).parent
kind=json.loads((directory/'operation.json').read_text())['kind']
stamp={'identity':launch['identity'],'origin':'guardian','observed_ns':1,'simulation_ns':None}
def emit(event): print(json.dumps({'stamp':stamp,'event':event}),flush=True)
def exit_json():
 temporary=directory/'exit.pending';temporary.write_text('{"returncode":0}');temporary.rename(directory/'exit.json')
def wait_stop():
 for line in sys.stdin:
  if json.loads(line)['type']=='stop': return
def wait_marker(name):
 while not (root/name).exists(): time.sleep(.005)
if kind=='console':
 # The real launcher runs under this script, with this interpreter: the
 # fixture prefix's python is a symlink the macOS shim refuses by name. The signals it is sent are
 # recorded in the order the real chain sends them: hangup, interrupt,
 # then terminate and kill on the markers (#100).
 import os,signal,subprocess
 env=dict(launch['environment']);env['ROSM_OWNERSHIP_TOKEN']='fixture-token'
 launcher=subprocess.Popen([sys.executable,*launch['args']],cwd=launch['cwd'],env=env,stdin=subprocess.PIPE,stdout=subprocess.DEVNULL,stderr=open(directory/'launcher.stderr','w'))
 log=open(root/'console-signals.log','a')
 def send(name,number):
  log.write(name+'\n');log.flush()
  for pid in [launcher.pid]+[json.loads((directory/'program.json').read_text())['pid']] if (directory/'program.json').exists() else [launcher.pid]:
   try: os.kill(pid,number)
   except ProcessLookupError: pass
 wait_stop()
 send('HUP',signal.SIGHUP);send('INT',signal.SIGINT)
 wait_marker('console-terminate');emit({'type':'stop_escalated','phase':'terminate'});send('TERM',signal.SIGTERM)
 wait_marker('console-kill');emit({'type':'stop_escalated','phase':'kill'});send('KILL',signal.SIGKILL)
 wait_marker('console-finish');launcher.wait()
 emit({'type':'stopped','reason':'owner stop; owned shutdown required escalation','successful':False})
 sys.exit(0)
for name in ['stdout.log','stderr.log']: (directory/name).write_text('')
if kind=='build' and (root/'case').read_text()=='build-deadline':
 # The worker missed its handshake: the supervisor stops the build with no exit file (#249).
 reason='worker handshake/heartbeat deadline exceeded'
 emit({'type':'invalidated','identity':launch['identity'],'reason':reason})
 emit({'type':'stopped','reason':reason,'successful':False})
 print(reason,file=sys.stderr,flush=True)
 sys.exit(1)
if kind=='build':
 (directory/'install').mkdir();exit_json();wait_stop();sys.exit(0)
if launch.get('launch'):
 # As the guardian does (#140): run each process of the description with
 # the launch environment alone, merge its output with the name prefix,
 # and write the run's exit file.
 import subprocess
 code=0
 with open(directory/'stdout.log','a') as merged:
  for process in launch['launch']['processes']:
   done=subprocess.run(process['argv'],cwd=process.get('cwd') or launch['cwd'],env=launch['environment'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
   for line in done.stdout.splitlines(): merged.write('[%s] %s\n'%(process['name'],line))
   code=code or done.returncode
 temporary=directory/'exit.pending';temporary.write_text(json.dumps({'returncode':code}));temporary.rename(directory/'exit.json')
 wait_stop();sys.exit(0)
wait_stop()
wait_marker('advance-terminate')
emit({'type':'stop_escalated','phase':'terminate'})
wait_marker('advance-kill')
emit({'type':'stop_escalated','phase':'kill'})
wait_marker('advance-finish')
if (root/'case').read_text()=='unresolved':
 emit({'type':'stop_escalated','phase':'unresolved'})
 print('owned processes unresolved two seconds after SIGKILL',file=sys.stderr,flush=True)
 sys.exit(1)
exit_json()
emit({'type':'stopped','reason':'owner stop; owned shutdown required escalation','successful':False})
"#).unwrap();
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    let startup = Startup {
        workspace: Some(root.join("workspace")),
        selection: Some(selection),
        program: Some(root.join("workspace/program.py")),
        repository: Some(root.join("assets")),
        supervisor: Some(supervisor),
        evidence_root: Some(root.join("runs")),
        pixi: Some(root.join("pixi")),
        ..Default::default()
    };
    (root, startup)
}

fn wait_for_owned(
    controller: &rosm_workbench::backend::Controller,
    predicate: impl Fn(&rosm_workbench::state::WorkbenchState) -> bool,
) -> rosm_workbench::state::WorkbenchState {
    // Under a loaded machine the deaf-coordinator fixtures take well over 4 s.
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        let state = controller.snapshot();
        if predicate(&state) {
            return state;
        }
        assert!(
            Instant::now() < deadline,
            "owned={} diagnostic={:?}",
            state.owned.display(),
            state.diagnostic
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// Build, then start the program, then press Stop and return once the
/// graceful phase is shown.
fn start_and_stop_program(
    controller: &rosm_workbench::backend::Controller,
) -> rosm_workbench::state::WorkbenchState {
    use rosm_workbench::backend::Command;
    wait_for_owned(controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::Start);
    wait_for_owned(controller, |state| {
        state.owned.display() == "Owned program active" && state.graph.is_some()
    });
    controller.send(Command::Stop);
    wait_for_owned(controller, |state| {
        state.owned.display() == "Stopping owned execution…"
    })
}

#[test]
fn scripted_terminate_and_kill_phases_are_shown_before_the_run_finishes() {
    use rosm_workbench::backend::Controller;
    let (root, startup) = escalation_fixture("finished");
    let controller = Controller::start(startup);
    start_and_stop_program(&controller);
    fs::write(root.join("advance-terminate"), "").unwrap();
    wait_for_owned(&controller, |state| {
        state.owned.display() == "Stopping owned execution… terminate sent"
    });
    fs::write(root.join("advance-kill"), "").unwrap();
    wait_for_owned(&controller, |state| {
        state.owned.display() == "Stopping owned execution… kill sent"
    });
    fs::write(root.join("advance-finish"), "").unwrap();
    let state = wait_for_owned(&controller, |state| state.owned.display() == "run stopped");
    assert!(!state.is_busy());
    assert_eq!(state.runs[0]["kind"], "run");
    assert_eq!(state.runs[0]["status"], "stopped");
    drop(controller);
}

#[test]
fn scripted_unresolved_phase_shows_a_failed_run_that_survives_completion() {
    use rosm_workbench::backend::Controller;
    let (root, startup) = escalation_fixture("unresolved");
    let controller = Controller::start(startup);
    start_and_stop_program(&controller);
    fs::write(root.join("advance-terminate"), "").unwrap();
    fs::write(root.join("advance-kill"), "").unwrap();
    wait_for_owned(&controller, |state| {
        state.owned.display() == "Stopping owned execution… kill sent"
    });
    fs::write(root.join("advance-finish"), "").unwrap();
    let failed = "Failed; owned processes unresolved after kill";
    let reason = rosm_runtime::supervision::UNRESOLVED_AFTER_KILL;
    wait_for_owned(&controller, |state| state.owned.display() == failed);
    // The build record is already historical, so wait for the run's record.
    let state = wait_for_owned(&controller, |state| {
        state
            .runs
            .first()
            .is_some_and(|run| run["kind"] == "run" && run["historical"] == true)
    });
    assert_eq!(state.owned.display(), failed, "finishing hid the failure");
    assert!(!state.is_busy());
    // The status region shows the failed state while the original supervisor
    // reason stays in the diagnostic and the log (#78).
    let [owned_status, _, _, _] = state.status_nodes();
    assert_eq!(owned_status.id, "owned-run-status");
    assert_eq!(
        owned_status.label,
        "Stop escalated, owned processes unresolved"
    );
    assert_eq!(owned_status.tone, rosm_workbench::state::Tone::Coral);
    assert_eq!(state.diagnostic.as_deref(), Some(reason));
    assert!(
        state.log.iter().any(|line| line.text == reason),
        "{:?}",
        state.log
    );
    assert_eq!(state.runs[0]["kind"], "run");
    // Stop owned run asked for the stop, so the row reads stopped while the
    // status line keeps the failure (#111).
    assert_eq!(state.runs[0]["status"], "stopped");
    drop(controller);
}

/// A build the supervisor stops before the worker's handshake fails at once
/// (#249): the window is not busy, the Build output names the supervisor's
/// reason, and Start program says why it is disabled.
#[test]
fn a_build_the_supervisor_stops_before_the_handshake_fails_at_once() {
    use rosm_workbench::backend::{Command, Controller};
    let (_root, startup) = escalation_fixture("build-deadline");
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    let state = wait_for_owned(&controller, |state| {
        state
            .runs
            .first()
            .is_some_and(|run| run["kind"] == "build" && run["historical"] == true)
    });
    assert!(!state.is_busy());
    assert_eq!(state.runs[0]["status"], "exited; status unknown");
    assert_eq!(state.build_status(0).label, "build failed");
    assert!(!state.start_program().1);
    assert_eq!(state.start_disabled_reason(), Some("build failed"));
    assert!(
        state.log.iter().any(|line| line
            .text
            .contains("worker handshake/heartbeat deadline exceeded")),
        "{:?}",
        state.log
    );
    drop(controller);
}

/// The observer folders in the runs root: one per observer the window started.
fn observer_records(root: &std::path::Path) -> usize {
    fs::read_dir(root.join("runs"))
        .unwrap()
        .filter(|entry| {
            let name = entry.as_ref().unwrap().file_name();
            let name = name.to_string_lossy();
            name.starts_with("observer-") && name.ends_with(".selection.json")
        })
        .count()
}

/// The graph requests the fixture observer has answered.
fn graph_requests(root: &std::path::Path) -> usize {
    fs::read_to_string(root.join("observer-requests.log"))
        .unwrap_or_default()
        .lines()
        .filter(|line| *line == "graph")
        .count()
}

/// Start with an unchanged selection keeps the connected observer and still
/// opens the Graph view (#137).
#[test]
fn start_keeps_the_connected_observer_and_the_current_view() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::View;
    let (root, startup) = escalation_fixture("finished");
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    // The workspace opened on Graph (#159); leave it so Observe's switch shows.
    controller.send(Command::View(View::Runs));
    wait_for_owned(&controller, |state| state.view == View::Runs);
    controller.send(Command::Observe);
    // Observe opens the Graph view, so the graph seen is the new observer's.
    wait_for_owned(&controller, |state| {
        state.view == View::Graph && state.graph.is_some()
    });
    // The window observed on its own at startup; the built selection is new.
    assert_eq!(observer_records(&root), 2);
    controller.send(Command::View(View::Runs));
    wait_for_owned(&controller, |state| state.view == View::Runs);
    controller.send(Command::Start);
    let state = wait_for_owned(&controller, |state| {
        state.owned.display() == "Owned program active"
    });
    // Start keeps the current view (#251).
    assert_eq!(state.view, View::Runs);
    assert!(
        state.graph.is_some(),
        "the kept observer's graph was cleared"
    );
    assert_eq!(observer_records(&root), 2, "Start started another observer");
    // Refresh graph still reaches the kept observer.
    let before = graph_requests(&root);
    controller.send(Command::Graph);
    let deadline = Instant::now() + Duration::from_secs(2);
    while graph_requests(&root) == before {
        assert!(Instant::now() < deadline, "Refresh graph sent no request");
        thread::sleep(Duration::from_millis(5));
    }
    drop(controller);
}

/// Opening a workspace with no simulation selects the Graph view, the front
/// view of the no-simulation state, also after another view was chosen (#159).
#[test]
fn opening_a_workspace_with_no_simulation_selects_the_graph_view() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::View;
    let (_root, startup) = escalation_fixture("finished");
    let workspace = startup.workspace.clone().unwrap();
    let controller = Controller::start(startup);
    let state = wait_for_owned(&controller, |state| state.workspace.is_some());
    assert!(!state.simulation_open());
    assert_eq!(state.view, View::Graph);
    controller.send(Command::View(View::Packages));
    wait_for_owned(&controller, |state| state.view == View::Packages);
    controller.send(Command::Open(workspace));
    wait_for_owned(&controller, |state| state.view == View::Graph);
    drop(controller);
}

/// Opening a workspace with a runtime selection starts the observer once,
/// without Connect graph, on the Graph view (#159); selecting the same
/// runtime again keeps it (#148).
#[test]
fn a_workspace_with_a_runtime_selection_observes_by_itself_once() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::View;
    let (root, startup) = escalation_fixture("finished");
    let selection = startup.selection.clone().unwrap();
    let controller = Controller::start(startup);
    let state = wait_for_owned(&controller, |state| state.graph.is_some());
    assert_eq!(state.view, View::Graph);
    assert_eq!(observer_records(&root), 1);
    controller.send(Command::SelectRuntime(selection));
    // Commands are handled in order: once the view changed, the selection was.
    controller.send(Command::View(View::Runs));
    let state = wait_for_owned(&controller, |state| state.view == View::Runs);
    assert!(
        state.graph.is_some(),
        "the kept observer's graph was cleared"
    );
    assert_eq!(
        observer_records(&root),
        1,
        "an unchanged selection started another observer"
    );
    drop(controller);
}

/// While the observer is live, the window requests the graph every 2
/// seconds in any view, with or without an owned run, so the sidebar's
/// Connected system lists nodes discovery finds late (#162 F3).
#[test]
fn the_graph_refreshes_while_the_observer_is_live_in_any_view() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::View;
    let (root, startup) = escalation_fixture("finished");
    let controller = Controller::start(startup);
    let refreshes = |what: &str| {
        let before = graph_requests(&root);
        let deadline = Instant::now() + Duration::from_secs(5);
        while graph_requests(&root) < before + 2 {
            assert!(Instant::now() < deadline, "{what}");
            thread::sleep(Duration::from_millis(20));
        }
    };
    let state = wait_for_owned(&controller, |state| state.graph.is_some());
    assert_eq!(state.view, View::Graph);
    controller.send(Command::View(View::Packages));
    wait_for_owned(&controller, |state| state.view == View::Packages);
    refreshes("the graph did not refresh in the Packages view without an owned run");
    controller.send(Command::View(View::Runs));
    wait_for_owned(&controller, |state| state.view == View::Runs);
    refreshes("the graph did not refresh in the Runs view");
    drop(controller);
}

/// An external node that discovery finds after the workspace opened is
/// listed in Connected system without Start program, in any view, and again
/// after a window restart (#162 F3).
#[test]
fn an_external_node_is_listed_without_start_also_after_a_restart() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::View;
    let (root, startup) = escalation_fixture("finished");
    let listed = |state: &rosm_workbench::state::WorkbenchState| {
        state
            .node_rows()
            .iter()
            .any(|row| row.node.fully_qualified() == "/turtlesim" && row.ownership == "external")
    };
    let controller = Controller::start(startup.clone());
    let state = wait_for_owned(&controller, |state| state.graph.is_some());
    assert!(!listed(&state));
    controller.send(Command::View(View::Packages));
    wait_for_owned(&controller, |state| state.view == View::Packages);
    fs::write(
        root.join("graph-nodes.json"),
        r#"[{"name":"turtlesim","namespace":"/"}]"#,
    )
    .unwrap();
    let state = wait_for_owned(&controller, listed);
    assert!(state.live_run.is_none(), "the node needed a program");
    drop(controller);
    let controller = Controller::start(startup);
    let state = wait_for_owned(&controller, listed);
    assert!(state.live_run.is_none(), "the node needed a program");
    drop(controller);
}

/// A live run cannot be deleted. The same delete succeeds once the run has
/// stopped and its record is historical (#80).
#[test]
fn deleting_the_live_run_is_refused_until_it_stops() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::run_record::LIVE_RUN_CANNOT_BE_DELETED;
    let (root, startup) = escalation_fixture("finished");
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    let id = controller.snapshot().preview.unwrap()["program"]["run"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let folder = root.join("runs").join(&id);
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| {
        state.owned.display() == "Owned program active" && state.graph.is_some()
    });
    assert!(folder.is_dir(), "{}", folder.display());
    controller.send(Command::DeleteRecord(id.clone()));
    let state = wait_for_owned(&controller, |state| {
        state.delete_failure == Some((id.clone(), LIVE_RUN_CANNOT_BE_DELETED.to_owned()))
    });
    assert_eq!(state.owned.display(), "Owned program active");
    assert_ne!(
        state.diagnostic.as_deref(),
        Some(LIVE_RUN_CANNOT_BE_DELETED)
    );
    assert!(folder.is_dir(), "the live run folder was removed");
    controller.send(Command::Stop);
    wait_for_owned(&controller, |state| {
        state.owned.display() == "Stopping owned execution…"
    });
    for marker in ["advance-terminate", "advance-kill", "advance-finish"] {
        fs::write(root.join(marker), "").unwrap();
    }
    // The finished record is compressed once before it can be deleted.
    let state = wait_for_owned(&controller, |state| {
        state.owned.display() == "run stopped"
            && state
                .runs
                .iter()
                .any(|run| run["id"] == id.as_str() && run["compression"]["state"] == "complete")
    });
    assert!(!state.can_delete_record(&id), "no selection yet");
    controller.send(Command::History(id.clone()));
    let state = wait_for_owned(&controller, |state| {
        state.historical.as_deref() == Some(&id)
    });
    assert!(state.can_delete_record(&id));
    assert!(
        state
            .historical_output
            .as_ref()
            .is_some_and(|(selected, text)| selected == &id && text.contains("stdout.log")),
        "{:?}",
        state.historical_output
    );
    controller.send(Command::DeleteRecord(id.clone()));
    let state = wait_for_owned(&controller, |state| {
        state.runs.iter().all(|run| run["id"] != id.as_str())
    });
    assert!(
        !folder.exists(),
        "the stopped run folder survived the delete"
    );
    assert!(state.diagnostic.is_none(), "{:?}", state.diagnostic);
    drop(controller);
}

/// The build record whose install overlay the live program imports from
/// cannot be deleted while the program runs. The same delete succeeds once
/// the program has stopped, and then drops the retained overlay (#80).
#[test]
fn deleting_the_build_record_in_use_by_the_live_run_is_refused_until_it_stops() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::run_record::BUILD_RECORD_IN_USE;
    let (root, startup) = escalation_fixture("finished");
    let controller = Controller::start(startup);
    let state = wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    let build_id = std::path::Path::new(
        state.preview.unwrap()["build"]["evidence"]
            .as_str()
            .unwrap(),
    )
    .file_name()
    .unwrap()
    .to_string_lossy()
    .into_owned();
    let folder = root.join("runs").join(&build_id);
    controller.send(Command::Build);
    let state = wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    assert!(folder.join("install").is_dir(), "{}", folder.display());
    assert!(state.live_build_record.is_none(), "no program is live yet");
    controller.send(Command::Start);
    let state = wait_for_owned(&controller, |state| {
        state.owned.display() == "Owned program active" && state.graph.is_some()
    });
    assert_eq!(state.live_build_record.as_deref(), Some(build_id.as_str()));
    controller.send(Command::History(build_id.clone()));
    let state = wait_for_owned(&controller, |state| {
        state.historical.as_deref() == Some(&build_id)
    });
    assert!(
        !state.can_delete_record(&build_id),
        "the delete button is enabled for the build record in use"
    );
    controller.send(Command::DeleteRecord(build_id.clone()));
    let state = wait_for_owned(&controller, |state| {
        state.delete_failure == Some((build_id.clone(), BUILD_RECORD_IN_USE.to_owned()))
    });
    assert_eq!(state.owned.display(), "Owned program active");
    assert!(
        state.build_ready,
        "the overlay was dropped under the live program"
    );
    assert!(
        state.diagnostic.is_none(),
        "the refusal is shown beside the record only: {:?}",
        state.diagnostic
    );
    assert!(
        folder.join("install").is_dir(),
        "the overlay folder was removed"
    );
    controller.send(Command::Stop);
    wait_for_owned(&controller, |state| {
        state.owned.display() == "Stopping owned execution…"
    });
    for marker in ["advance-terminate", "advance-kill", "advance-finish"] {
        fs::write(root.join(marker), "").unwrap();
    }
    wait_for_owned(&controller, |state| {
        state.owned.display() == "run stopped" && state.live_build_record.is_none()
    });
    controller.send(Command::History(build_id.clone()));
    wait_for_owned(&controller, |state| {
        state.historical.as_deref() == Some(&build_id) && state.can_delete_record(&build_id)
    });
    controller.send(Command::DeleteRecord(build_id.clone()));
    let state = wait_for_owned(&controller, |state| {
        state.runs.iter().all(|run| run["id"] != build_id.as_str())
    });
    assert!(!folder.exists(), "the build record survived the delete");
    assert!(
        !state.build_ready,
        "the deleted overlay is still offered to Start"
    );
    assert!(state.diagnostic.is_none(), "{:?}", state.diagnostic);
    drop(controller);
}

/// Deleting another record while a run is live reloads the history without
/// touching the live record. Its logs stay plain, it takes no compression
/// mark and it is not read back as a historical row (#80, ADR 0003).
#[test]
fn deleting_another_record_while_a_run_is_live_leaves_the_live_record_alone() {
    use rosm_workbench::backend::{Command, Controller};
    let (root, startup) = escalation_fixture("finished");
    let old = root.join("runs/run-old");
    fs::create_dir_all(&old).unwrap();
    fs::write(
        old.join("workbench-run.json"),
        serde_json::json!({"id":"run-old","status":"stopped","historical":true,"evidence":old,"started_at_unix_ns":1}).to_string(),
    )
    .unwrap();
    fs::write(old.join("stdout.log"), "old output\n").unwrap();
    fs::write(
        old.join("compression.json"),
        r#"{"state":"complete","reason":null,"files":[]}"#,
    )
    .unwrap();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some()
            && state.entrypoint.is_some()
            && state.runs.iter().any(|run| run["id"] == "run-old")
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    let id = controller.snapshot().preview.unwrap()["program"]["run"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let folder = root.join("runs").join(&id);
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| {
        state.owned.display() == "Owned program active" && state.graph.is_some()
    });
    assert!(folder.join("stdout.log").is_file(), "{}", folder.display());
    controller.send(Command::DeleteRecord("run-old".into()));
    let state = wait_for_owned(&controller, |state| {
        state.runs.iter().all(|run| run["id"] != "run-old")
    });
    assert!(!old.exists(), "the historical record survived the delete");
    assert!(state.diagnostic.is_none(), "{:?}", state.diagnostic);
    assert_eq!(state.owned.display(), "Owned program active");
    assert!(
        state.runs.iter().all(|run| run["id"] != id.as_str()),
        "the live run was read back as history: {:?}",
        state.runs
    );
    // Compression runs on a background thread. Give it time it must not use.
    thread::sleep(Duration::from_millis(300));
    assert!(
        folder.join("stdout.log").is_file(),
        "the live log was rewritten under the supervisor"
    );
    assert!(!folder.join("stdout.log.zst").exists());
    assert!(!folder.join("compression.json").exists());
    controller.send(Command::Stop);
    wait_for_owned(&controller, |state| {
        state.owned.display() == "Stopping owned execution…"
    });
    for marker in ["advance-terminate", "advance-kill", "advance-finish"] {
        fs::write(root.join(marker), "").unwrap();
    }
    // The record is compressed once it is historical, as before.
    wait_for_owned(&controller, |state| {
        state.owned.display() == "run stopped"
            && state
                .runs
                .iter()
                .any(|run| run["id"] == id.as_str() && run["compression"]["state"] == "complete")
    });
    assert!(folder.join("stdout.log.zst").is_file());
    drop(controller);
}

/// A scripted supervisor that answers graph and the four parameter
/// operations for two nodes (#79). `alpha` answers at once. `beta` answers
/// its list after a delay, so a result can arrive for a deselected node.
/// `rate` must be even. `label` set to `hang` times out and set to `fail`
/// fails.
fn parameter_fixture() -> (PathBuf, rosm_workbench::backend::Startup) {
    use rosm_workbench::backend::Startup;
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script,r#"#!/usr/bin/python3
import sys,json,pathlib,threading,time
identity={'context_id':'protocol-fixture','context_generation':1,'run':{'id':'fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): print(json.dumps({'stamp':stamp,'event':e}),flush=True)
def done(r,d,outcome='success'): emit({'type':'completed','request_id':r['request_id'],'outcome':outcome,'detail':d})
pathlib.Path(sys.argv[-1]).mkdir()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','graph','sample','list_parameters','get_parameters','set_parameters','set_parameters_atomically'],'dependencies':{}}})
declared={'/alpha':[('rate','integer'),('label','string'),('gains','double_array')],'/ns/beta':[('mode','string')]}
values={'/alpha':{'rate':7,'label':'demo','gains':[1.0,2.0]},'/ns/beta':{'mode':'idle'}}
def fq(r): a=r['arguments']; return a['namespace'].rstrip('/')+'/'+a['node']
def refused(p): return p['name']=='rate' and p['value']%2
for line in sys.stdin:
 r=json.loads(line)
 if r['type']=='stop': break
 op=r['operation']
 if op=='observe':
  selection={'runtime_prefix':'/fixture','runtime_lock':'/fixture/lock','overlays':[],'domain':98,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':'/fixture','context_generation':1,'run':None}
  done(r,{'identity':identity,'world':{'state':'running'},'scene_connection':{'identity':identity,'ros_selection':selection}})
 elif op=='graph': done(r,{'nodes':[{'name':'alpha','namespace':'/','ownership':'external_or_unknown'},{'name':'beta','namespace':'/ns','ownership':'external_or_unknown'}],'topics':[]})
 elif op=='list_parameters':
  node=fq(r)
  def answer(request,node):
   if node=='/ns/beta': time.sleep(.6)
   pathlib.Path(__file__).with_name('listed-'+node.strip('/').replace('/','-')+'-'+request['request_id']).write_text(request['request_id'])
   done(request,{'node':node,'service':node+'/describe_parameters','listed_by':node+'/list_parameters','parameters':[{'name':n,'type':t} for n,t in declared[node]]})
  threading.Thread(target=answer,args=(r,node)).start()
 elif op=='get_parameters':
  node=fq(r); names=r['arguments']['names']
  done(r,{'node':node,'service':node+'/get_parameters','read_at':'2026-10-19T10:00:00Z','values':[{'name':n,'type':dict(declared[node])[n],'value':values[node][n],'omitted':40 if n=='gains' else 0} for n in names]})
 elif op=='set_parameters':
  node=fq(r); p=r['arguments']['parameters'][0]
  if p['name']=='label' and p['value']=='hang': done(r,'observed completion deadline exceeded; state is unknown','timed_out'); continue
  if p['name']=='label' and p['value']=='fail': done(r,{'node':node,'service':node+'/set_parameters','diagnostic':'service exploded'},'failure'); continue
  if p['type']!=dict(declared[node])[p['name']]: done(r,{'node':node,'service':node+'/set_parameters','results':[{'name':p['name'],'successful':False,'reason':'Wrong parameter type, expected '+dict(declared[node])[p['name']]+' got '+p['type']}]}); continue
  ok=not refused(p)
  if ok: values[node][p['name']]=p['value']
  done(r,{'node':node,'service':node+'/set_parameters','results':[{'name':p['name'],'successful':ok,'reason':'' if ok else 'rate must be even'}]})
 elif op=='set_parameters_atomically':
  node=fq(r); ps=r['arguments']['parameters']
  ok=not any(refused(p) for p in ps)
  if ok:
   for p in ps: values[node][p['name']]=p['value']
  done(r,{'node':node,'service':node+'/set_parameters_atomically','result':{'successful':ok,'reason':'' if ok else 'rate must be even'}})
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let startup = Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    };
    (root, startup)
}

fn wait_for_parameters(
    controller: &rosm_workbench::backend::Controller,
    display: &str,
) -> rosm_workbench::state::WorkbenchState {
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let state = controller.snapshot();
        if state.parameters.state.display() == display {
            return state;
        }
        assert!(
            Instant::now() < deadline,
            "parameters={} diagnostic={:?}",
            state.parameters.state.display(),
            state.diagnostic
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn row_words(
    state: &rosm_workbench::state::WorkbenchState,
) -> Vec<(String, String, Option<String>)> {
    state
        .parameters
        .rows
        .iter()
        .map(|row| {
            (
                row.name.clone(),
                row.result.display(),
                row.value.as_ref().map(|value| value.text.clone()),
            )
        })
        .collect()
}

fn select_alpha(controller: &rosm_workbench::backend::Controller) {
    use rosm_workbench::backend::Command;
    let deadline = Instant::now() + Duration::from_secs(5);
    while controller.snapshot().graph.is_none() {
        assert!(
            Instant::now() < deadline,
            "{:?}",
            controller.snapshot().diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    }
    controller.send(Command::SelectNode {
        name: "alpha".into(),
        namespace: "/".into(),
    });
}

#[test]
fn a_selected_node_lists_gets_and_sets_parameters_with_endpoint_identity() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::{InputField, ParameterState, Tone};
    let (_root, startup) = parameter_fixture();
    let c = Controller::start(startup);
    select_alpha(&c);
    let state = wait_for_parameters(&c, "3 parameters");
    assert_eq!(
        state.parameters.node.as_ref().map(|n| n.fully_qualified()),
        Some("/alpha".into())
    );
    assert_eq!(
        row_words(&state),
        [
            ("rate".to_string(), "not read".to_string(), None),
            ("label".into(), "not read".into(), None),
            ("gains".into(), "not read".into(), None),
        ]
    );
    assert_eq!(
        state.parameters.endpoint.as_ref().map(|e| e.display()),
        Some("/alpha, /alpha/describe_parameters, observed at 1 ns".into())
    );
    let [_, _, status, _] = state.status_nodes();
    assert_eq!(status.id, "parameter-status");
    assert_eq!(status.label, "3 parameters");
    assert_eq!(status.tone, Tone::Plain);
    // The sample selection is gone: a node and a topic are never both selected.
    assert!(state.sample.is_none());

    c.send(Command::GetParameters { names: vec![] });
    let deadline = Instant::now() + Duration::from_secs(4);
    let state = loop {
        let state = c.snapshot();
        if state.parameters.rows.iter().all(|row| row.value.is_some()) {
            break state;
        }
        assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(state.parameters.state.display(), "3 parameters");
    assert_eq!(
        row_words(&state),
        [
            (
                "rate".to_string(),
                "read".to_string(),
                Some("7".to_string())
            ),
            ("label".into(), "read".into(), Some("demo".into())),
            (
                "gains".into(),
                "read".into(),
                Some("[1.0,2.0] … 40 more omitted".into())
            ),
        ]
    );
    assert!(
        state
            .parameters
            .rows
            .iter()
            .all(|row| row.value.as_ref().unwrap().read_at == "2026-10-19T10:00:00Z")
    );
    assert_eq!(
        state
            .parameters
            .endpoint
            .as_ref()
            .map(|e| e.service.clone()),
        Some("/alpha/get_parameters".into())
    );

    c.send(Command::SetParameter {
        name: "rate".into(),
        text: "8".into(),
    });
    let state = wait_for_parameters(&c, "rate set");
    assert_eq!(row_words(&state)[0].1, "set");
    assert_eq!(
        state
            .parameters
            .endpoint
            .as_ref()
            .map(|e| e.service.clone()),
        Some("/alpha/set_parameters".into())
    );
    c.send(Command::SetParameter {
        name: "rate".into(),
        text: "9".into(),
    });
    let state = wait_for_parameters(&c, "rate rejected: rate must be even");
    assert_eq!(row_words(&state)[0].1, "rejected: rate must be even");
    assert_eq!(state.parameters.state.tone(), Tone::Amber);
    // The node's own type error is observed when another type is sent on purpose.
    c.send(Command::SetParameter {
        name: "rate".into(),
        text: "string: eight".into(),
    });
    let state = wait_for_parameters(
        &c,
        "rate rejected: Wrong parameter type, expected integer got string",
    );
    assert_eq!(
        state.parameters.state,
        ParameterState::Rejected {
            name: "rate".into(),
            reason: "Wrong parameter type, expected integer got string".into()
        }
    );
    // A malformed value never leaves the workbench.
    c.send(Command::SetParameter {
        name: "rate".into(),
        text: "x".into(),
    });
    let refused = |c: &Controller| {
        let deadline = Instant::now() + Duration::from_secs(4);
        loop {
            let state = c.snapshot();
            if state.field_error(InputField::ParameterValue) == Some("rate: value is not a integer")
            {
                break state;
            }
            assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
            thread::sleep(Duration::from_millis(5));
        }
    };
    let state = refused(&c);
    // The refusal is shown at the value field; the banner stays empty (#139).
    assert_eq!(state.diagnostic, None);
    assert_eq!(row_words(&state)[0].1, "rejected: value is not a integer");
    // The first edit clears it, and the next refused submit shows it again.
    c.send(Command::FieldEdited(InputField::ParameterValue));
    let deadline = Instant::now() + Duration::from_secs(4);
    while c
        .snapshot()
        .field_error(InputField::ParameterValue)
        .is_some()
    {
        assert!(Instant::now() < deadline, "the edit kept the field error");
        thread::sleep(Duration::from_millis(5));
    }
    c.send(Command::SetParameter {
        name: "rate".into(),
        text: "x".into(),
    });
    let state = refused(&c);
    assert_eq!(state.diagnostic, None);
    assert_eq!(
        state.parameters.state.display(),
        "rate rejected: Wrong parameter type, expected integer got string",
        "a refused parse is not an operation on the node"
    );
    // Another node selection resets the value field, so the error goes too.
    select_alpha(&c);
    let deadline = Instant::now() + Duration::from_secs(4);
    while c
        .snapshot()
        .field_error(InputField::ParameterValue)
        .is_some()
    {
        assert!(
            Instant::now() < deadline,
            "the selection kept the field error"
        );
        thread::sleep(Duration::from_millis(5));
    }
    drop(c);
}

#[test]
fn a_rejected_atomic_set_leaves_every_value_unchanged_and_an_accepted_one_sets_them_all() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::InputField;
    let (_root, startup) = parameter_fixture();
    let c = Controller::start(startup);
    select_alpha(&c);
    wait_for_parameters(&c, "3 parameters");
    c.send(Command::GetParameters { names: vec![] });
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let state = c.snapshot();
        if state.parameters.rows.iter().all(|row| row.value.is_some()) {
            break;
        }
        assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
        thread::sleep(Duration::from_millis(5));
    }
    c.send(Command::SetParametersAtomically {
        values: vec![("rate".into(), "9".into()), ("label".into(), "next".into())],
    });
    let state = wait_for_parameters(
        &c,
        "Atomic update rejected: rate must be even. No value changed",
    );
    assert_eq!(
        row_words(&state),
        [
            (
                "rate".to_string(),
                "unchanged".to_string(),
                Some("7".to_string())
            ),
            ("label".into(), "unchanged".into(), Some("demo".into())),
            (
                "gains".into(),
                "read".into(),
                Some("[1.0,2.0] … 40 more omitted".into())
            ),
        ]
    );
    assert_eq!(
        state
            .parameters
            .endpoint
            .as_ref()
            .map(|e| e.service.clone()),
        Some("/alpha/set_parameters_atomically".into())
    );
    // The values the node holds are the old ones: a Get agrees.
    c.send(Command::GetParameters {
        names: vec!["rate".into(), "label".into()],
    });
    let state = wait_for_parameters(&c, "3 parameters");
    assert_eq!(row_words(&state)[0].2, Some("7".into()));
    assert_eq!(row_words(&state)[1].2, Some("demo".into()));
    c.send(Command::SetParametersAtomically {
        values: vec![
            ("rate".into(), "10".into()),
            ("label".into(), "next".into()),
        ],
    });
    let state = wait_for_parameters(&c, "2 parameters set");
    assert_eq!(row_words(&state)[0].1, "set");
    assert_eq!(row_words(&state)[1].1, "set");
    assert_eq!(row_words(&state)[2].1, "read");
    // A refused parse in an atomic set sends nothing and marks only its row.
    c.send(Command::SetParametersAtomically {
        values: vec![("rate".into(), "12".into()), ("gains".into(), "x".into())],
    });
    let deadline = Instant::now() + Duration::from_secs(4);
    let state = loop {
        let state = c.snapshot();
        if state.field_error(InputField::ParameterValue)
            == Some("gains: value is not a double_array")
        {
            break state;
        }
        assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(state.diagnostic, None);
    assert_eq!(state.parameters.state.display(), "2 parameters set");
    assert_eq!(row_words(&state)[0].1, "set");
    assert_eq!(
        row_words(&state)[2].1,
        "rejected: value is not a double_array"
    );
    drop(c);
}

#[test]
fn parameter_timeouts_failures_pending_refusals_and_late_results_are_handled() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::{PARAMETER_OPERATION_PENDING, Tone};
    let (root, startup) = parameter_fixture();
    let c = Controller::start(startup);
    select_alpha(&c);
    wait_for_parameters(&c, "3 parameters");
    c.send(Command::GetParameters { names: vec![] });
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let state = c.snapshot();
        if state.parameters.rows.iter().all(|row| row.value.is_some()) {
            break;
        }
        assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
        thread::sleep(Duration::from_millis(5));
    }
    c.send(Command::SetParameter {
        name: "label".into(),
        text: "hang".into(),
    });
    let state = wait_for_parameters(&c, "Set timed out. Values unknown");
    assert_eq!(state.parameters.state.tone(), Tone::Amber);
    assert_eq!(
        row_words(&state)[1],
        ("label".into(), "not read".into(), None)
    );
    assert_eq!(row_words(&state)[0].1, "read");
    c.send(Command::SetParameter {
        name: "label".into(),
        text: "fail".into(),
    });
    let state = wait_for_parameters(&c, "Set failed: service exploded");
    assert_eq!(state.parameters.state.tone(), Tone::Coral);

    // A second request while one is pending is refused and the pending one
    // still completes.
    c.send(Command::SelectNode {
        name: "beta".into(),
        namespace: "/ns".into(),
    });
    c.send(Command::GetParameters { names: vec![] });
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let state = c.snapshot();
        if state.diagnostic.as_deref() == Some(PARAMETER_OPERATION_PENDING) {
            assert_eq!(state.parameters.state.display(), "Listing parameters…");
            break;
        }
        assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
        thread::sleep(Duration::from_millis(5));
    }
    let state = wait_for_parameters(&c, "1 parameters");
    assert_eq!(
        row_words(&state),
        [("mode".to_string(), "not read".to_string(), None)]
    );

    // A result for a node that is no longer selected is discarded.
    c.send(Command::SelectNode {
        name: "beta".into(),
        namespace: "/ns".into(),
    });
    c.send(Command::SelectNode {
        name: "alpha".into(),
        namespace: "/".into(),
    });
    let state = wait_for_parameters(&c, "3 parameters");
    assert_eq!(state.parameters.rows.len(), 3);
    let deadline = Instant::now() + Duration::from_secs(4);
    while fs::read_dir(&root)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("listed-ns-beta")
        })
        .count()
        < 2
    {
        assert!(Instant::now() < deadline, "beta never answered twice");
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(100));
    let state = c.snapshot();
    assert_eq!(
        state.parameters.node.as_ref().map(|n| n.fully_qualified()),
        Some("/alpha".into())
    );
    assert_eq!(state.parameters.state.display(), "3 parameters");
    assert_eq!(
        state.parameters.rows.len(),
        3,
        "the late beta list landed on alpha"
    );

    // Stop ends the simulation and its observer: the selection and the list go.
    c.send(Command::Stop);
    let state = wait_for_parameters(&c, "Select a node to inspect its parameters");
    assert!(state.parameters.node.is_none());
    assert!(state.parameters.rows.is_empty());
    drop(c);
}

/// A scripted supervisor that answers graph, list_parameters and the three
/// lifecycle operations for five nodes (#81). `lc_talker` keeps the upstream
/// state machine and also offers `hang` (id 42), which times out, and keeps
/// offering `activate` while active and refuses it, so the rejection is the
/// node's own answer. `plain` has no lifecycle services. `ghost` accepts
/// shutdown and is then gone from the graph. `broken` fails the transitions
/// read. `slow` answers get state after a delay and writes a marker per
/// answer, so a result can arrive for a deselected node.
fn lifecycle_fixture() -> (PathBuf, rosm_workbench::backend::Startup) {
    use rosm_workbench::backend::Startup;
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script,r#"#!/usr/bin/python3
import sys,json,pathlib,threading,time
identity={'context_id':'protocol-fixture','context_generation':1,'run':{'id':'fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): print(json.dumps({'stamp':stamp,'event':e}),flush=True)
def done(r,d,outcome='success'): emit({'type':'completed','request_id':r['request_id'],'outcome':outcome,'detail':d})
pathlib.Path(sys.argv[-1]).mkdir()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','graph','sample','list_parameters','get_lifecycle_state','get_available_transitions','change_lifecycle_state'],'dependencies':{}}})
nodes=[('lc_talker','/'),('plain','/'),('ghost','/ns'),('broken','/'),('slow','/')]
STATES={1:'unconfigured',2:'inactive',3:'active',4:'finalized',10:'configuring',11:'cleaningup',12:'shuttingdown',13:'activating',14:'deactivating'}
# transition id -> (label, start state, goal transition state, settled state)
TRANSITIONS={1:('configure',1,10,2),2:('cleanup',2,11,1),3:('activate',2,13,3),4:('deactivate',3,14,2),5:('shutdown',1,12,4),6:('shutdown',2,12,4),7:('shutdown',3,12,4)}
state={'/lc_talker':1,'/ns/ghost':1,'/broken':1,'/slow':1}
gone=set()
def label(i): return {'id':i,'label':STATES[i]}
def offered(node):
  current=state[node]
  items=[{'id':i,'label':l,'start':label(s),'goal':label(g)} for i,(l,s,g,_) in TRANSITIONS.items() if s==current]
  if node=='/lc_talker' and current!=4:
    items.append({'id':42,'label':'hang','start':label(current),'goal':label(current)})
    if current==3: items.append({'id':3,'label':'activate','start':label(2),'goal':label(13)})
  return items
def fq(r): a=r['arguments']; return a['namespace'].rstrip('/')+'/'+a['node']
def ident(node,service): return {'node':node,'service':node+'/'+service,'reachable':True,'managed':True}
for line in sys.stdin:
 r=json.loads(line)
 if r['type']=='stop': break
 op=r['operation']
 if op=='observe':
  selection={'runtime_prefix':'/fixture','runtime_lock':'/fixture/lock','overlays':[],'domain':98,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':'/fixture','context_generation':1,'run':None}
  done(r,{'identity':identity,'world':{'state':'running'},'scene_connection':{'identity':identity,'ros_selection':selection}})
 elif op=='graph': done(r,{'nodes':[{'name':n,'namespace':ns,'ownership':'external_or_unknown'} for n,ns in nodes],'topics':[]})
 elif op=='list_parameters':
  node=fq(r); done(r,{'node':node,'service':node+'/describe_parameters','listed_by':node+'/list_parameters','parameters':[]})
 elif op in ('get_lifecycle_state','get_available_transitions','change_lifecycle_state'):
  node=fq(r)
  if node in gone: done(r,{'node':node,'service':None,'reachable':False,'managed':None,'reason':'node not in graph'}); continue
  if node=='/plain': done(r,{'node':node,'service':None,'reachable':True,'managed':False}); continue
  if op=='get_lifecycle_state':
   def answer(request,node):
    if node=='/slow':
     time.sleep(.6)
     pathlib.Path(__file__).with_name('state-slow-'+request['request_id']).write_text(request['request_id'])
    done(request,{**ident(node,'get_state'),'state':label(state[node])})
   threading.Thread(target=answer,args=(r,node)).start()
  elif op=='get_available_transitions':
   if node=='/broken': done(r,{**ident(node,'get_available_transitions'),'diagnostic':'service exploded'},'failure'); continue
   done(r,{**ident(node,'get_available_transitions'),'transitions':offered(node)})
  else:
   t=r['arguments']['transition']
   if t==42: done(r,'lifecycle service did not answer; state unknown','timed_out'); continue
   ok=t in TRANSITIONS and TRANSITIONS[t][1]==state[node]
   if ok:
    state[node]=TRANSITIONS[t][3]
    if node=='/ns/ghost' and state[node]==4: gone.add(node)
   done(r,{**ident(node,'change_state'),'transition':{'id':t,'label':r['arguments'].get('label','')},'successful':ok})
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let startup = Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    };
    (root, startup)
}

/// Poll until the lifecycle section shows the display string and nothing is
/// pending for it, so the next command is not refused by the one-pending rule.
fn wait_for_lifecycle(
    controller: &rosm_workbench::backend::Controller,
    display: &str,
) -> rosm_workbench::state::WorkbenchState {
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let state = controller.snapshot();
        if state.lifecycle.state.display() == display && state.lifecycle.pending().is_none() {
            return state;
        }
        assert!(
            Instant::now() < deadline,
            "lifecycle={} pending={:?} diagnostic={:?}",
            state.lifecycle.state.display(),
            state.lifecycle.pending(),
            state.diagnostic
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn select_node(controller: &rosm_workbench::backend::Controller, name: &str, namespace: &str) {
    use rosm_workbench::backend::Command;
    let deadline = Instant::now() + Duration::from_secs(5);
    while controller.snapshot().graph.is_none() {
        assert!(
            Instant::now() < deadline,
            "{:?}",
            controller.snapshot().diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    }
    controller.send(Command::SelectNode {
        name: name.into(),
        namespace: namespace.into(),
    });
    // The selection lands on both tables only after both requests are sent.
    // Wait for it, so a wait on the next display never reads the previous
    // selection.
    let node = rosm_workbench::state::SelectedNode {
        name: name.into(),
        namespace: namespace.into(),
    };
    loop {
        let state = controller.snapshot();
        if state.lifecycle.node.as_ref() == Some(&node)
            && state.parameters.node.as_ref() == Some(&node)
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{:?} {:?}",
            state.diagnostic,
            state.lifecycle.node
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn offered(state: &rosm_workbench::state::WorkbenchState) -> Vec<String> {
    state
        .lifecycle
        .transitions
        .iter()
        .map(|t| t.label.clone())
        .collect()
}
fn fields(state: &rosm_workbench::state::WorkbenchState) -> (Option<String>, Option<String>) {
    (
        state.lifecycle.requested.as_ref().map(|r| r.display()),
        state.lifecycle.observed.as_ref().map(|o| o.display()),
    )
}

#[test]
fn a_selected_managed_node_shows_its_state_its_transitions_and_each_result_with_endpoint_identity()
{
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::{LifecycleState, OwnedRun, Tone};
    let (_root, startup) = lifecycle_fixture();
    let c = Controller::start(startup);
    select_node(&c, "lc_talker", "/");
    let state = wait_for_lifecycle(&c, "unconfigured");
    assert_eq!(
        state.lifecycle.node.as_ref().map(|n| n.fully_qualified()),
        Some("/lc_talker".into())
    );
    assert_eq!(state.lifecycle.managed, Some(true));
    assert_eq!(offered(&state), ["configure", "shutdown", "hang"]);
    assert_eq!(state.lifecycle.transitions[0].goal.label, "configuring");
    assert_eq!(fields(&state), (None, None));
    assert_eq!(
        state.lifecycle.endpoint.as_ref().map(|e| e.display()),
        Some("/lc_talker, /lc_talker/get_available_transitions, observed at 1 ns".into())
    );
    let [_, _, _, status] = state.status_nodes();
    assert_eq!(status.id, "lifecycle-status");
    assert_eq!(status.label, "unconfigured");
    assert_eq!(status.tone, Tone::Plain);
    // The parameter section is driven by the same selection.
    assert_eq!(
        state.parameters.node.as_ref().map(|n| n.fully_qualified()),
        Some("/lc_talker".into())
    );

    c.send(Command::RequestTransition { id: 1 });
    let state = wait_for_lifecycle(&c, "configure accepted. observed inactive");
    assert_eq!(
        fields(&state),
        (Some("configure accepted".into()), Some("inactive".into()))
    );
    assert_eq!(
        state.lifecycle.current.as_ref().map(|c| c.label.as_str()),
        Some("inactive")
    );
    // The transitions were read again for the new state and the result stays.
    assert_eq!(offered(&state), ["cleanup", "activate", "shutdown", "hang"]);
    assert_eq!(
        state.lifecycle.endpoint.as_ref().map(|e| e.service.clone()),
        Some("/lc_talker/get_available_transitions".into())
    );
    c.send(Command::RequestTransition { id: 3 });
    let state = wait_for_lifecycle(&c, "activate accepted. observed active");
    assert_eq!(
        offered(&state),
        ["deactivate", "shutdown", "hang", "activate"]
    );
    // The node's own rejection stays visible across the transitions refresh.
    c.send(Command::RequestTransition { id: 3 });
    let state = wait_for_lifecycle(&c, "activate rejected. observed active");
    assert_eq!(
        state.lifecycle.state,
        LifecycleState::Rejected {
            transition: "activate".into(),
            state: "active".into()
        }
    );
    assert_eq!(state.lifecycle.state.tone(), Tone::Amber);
    assert_eq!(
        fields(&state),
        (Some("activate rejected".into()), Some("active".into()))
    );
    thread::sleep(Duration::from_millis(100));
    let state = c.snapshot();
    assert_eq!(
        state.lifecycle.state.display(),
        "activate rejected. observed active"
    );
    // Refresh lifecycle clears it and reads the state again.
    c.send(Command::RefreshLifecycle);
    let state = wait_for_lifecycle(&c, "active");
    assert_eq!(fields(&state), (None, None));
    // Shutdown is observed finalized only because the node reports it.
    c.send(Command::RequestTransition { id: 7 });
    let state = wait_for_lifecycle(&c, "shutdown accepted. observed finalized");
    assert!(offered(&state).is_empty());
    // No lifecycle input changed the owned run.
    assert_eq!(state.owned, OwnedRun::Idle);
    assert_eq!(state.owned.display(), "No owned run");
    assert!(state.diagnostic.is_none(), "{:?}", state.diagnostic);
    drop(c);
}

#[test]
fn a_node_without_lifecycle_services_is_not_managed_and_refuses_a_transition() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::{NOT_A_MANAGED_NODE, Tone};
    let (_root, startup) = lifecycle_fixture();
    let c = Controller::start(startup);
    select_node(&c, "plain", "/");
    let state = wait_for_lifecycle(&c, "Not a managed node");
    assert_eq!(state.lifecycle.managed, Some(false));
    assert!(state.lifecycle.current.is_none());
    assert!(offered(&state).is_empty());
    assert_eq!(state.lifecycle.state.tone(), Tone::Muted);
    c.send(Command::RequestTransition { id: 1 });
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let state = c.snapshot();
        if state.diagnostic.as_deref() == Some(NOT_A_MANAGED_NODE) {
            assert_eq!(state.lifecycle.state.display(), "Not a managed node");
            break;
        }
        assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
        thread::sleep(Duration::from_millis(5));
    }
    drop(c);
}

#[test]
fn lifecycle_unreachable_timeouts_failures_pending_refusals_and_late_results_are_handled() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::{LIFECYCLE_OPERATION_PENDING, LifecycleState, Tone};
    let (root, startup) = lifecycle_fixture();
    let c = Controller::start(startup);
    // An accepted shutdown whose read-back finds no node is unreachable and
    // never finalized.
    select_node(&c, "ghost", "/ns");
    wait_for_lifecycle(&c, "unconfigured");
    c.send(Command::RequestTransition { id: 5 });
    let state = wait_for_lifecycle(&c, "shutdown accepted. node unreachable: node not in graph");
    assert_eq!(
        state.lifecycle.state,
        LifecycleState::Unreachable {
            transition: "shutdown".into(),
            accepted: true,
            reason: "node not in graph".into()
        }
    );
    assert_eq!(state.lifecycle.state.tone(), Tone::Amber);
    assert_eq!(
        fields(&state),
        (
            Some("shutdown accepted".into()),
            Some("node unreachable: node not in graph".into())
        )
    );
    assert!(state.lifecycle.current.is_none());
    assert!(!format!("{:?}", state.lifecycle).contains("finalized"));

    // A transition that does not answer in time is never a success.
    select_node(&c, "lc_talker", "/");
    wait_for_lifecycle(&c, "unconfigured");
    c.send(Command::RequestTransition { id: 42 });
    let state = wait_for_lifecycle(&c, "hang timed out. State unknown");
    assert_eq!(state.lifecycle.state.tone(), Tone::Amber);
    assert_eq!(
        fields(&state),
        (Some("hang timed out".into()), Some("State unknown".into()))
    );
    assert!(state.lifecycle.current.is_none());
    assert!(offered(&state).is_empty());

    // A failed read keeps the worker's original diagnostic.
    select_node(&c, "broken", "/");
    let state = wait_for_lifecycle(&c, "Get available transitions failed: service exploded");
    assert_eq!(state.lifecycle.state.tone(), Tone::Coral);

    // A second request while one is pending is refused and the pending one
    // still completes.
    select_node(&c, "slow", "/");
    c.send(Command::RequestTransition { id: 1 });
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let state = c.snapshot();
        if state.diagnostic.as_deref() == Some(LIFECYCLE_OPERATION_PENDING) {
            assert_eq!(state.lifecycle.state.display(), "Discovering lifecycle…");
            break;
        }
        assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
        thread::sleep(Duration::from_millis(5));
    }
    let state = wait_for_lifecycle(&c, "unconfigured");
    assert_eq!(offered(&state), ["configure", "shutdown"]);

    // A result for a node that is no longer selected is discarded.
    select_node(&c, "slow", "/");
    select_node(&c, "lc_talker", "/");
    let state = wait_for_lifecycle(&c, "unconfigured");
    assert_eq!(offered(&state), ["configure", "shutdown", "hang"]);
    let deadline = Instant::now() + Duration::from_secs(4);
    while fs::read_dir(&root)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("state-slow-")
        })
        .count()
        < 2
    {
        assert!(Instant::now() < deadline, "slow never answered twice");
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(100));
    let state = c.snapshot();
    assert_eq!(
        state.lifecycle.node.as_ref().map(|n| n.fully_qualified()),
        Some("/lc_talker".into())
    );
    assert_eq!(state.lifecycle.state.display(), "unconfigured");
    assert_eq!(
        offered(&state),
        ["configure", "shutdown", "hang"],
        "the late slow answer landed on lc_talker"
    );

    // Stop ends the simulation and its observer: the selection and every
    // lifecycle field go, and Stop sent no lifecycle request.
    c.send(Command::Stop);
    let state = wait_for_lifecycle(&c, "Select a node to inspect its lifecycle");
    assert!(state.lifecycle.node.is_none());
    assert!(state.lifecycle.requested.is_none());
    assert!(state.lifecycle.observed.is_none());
    assert!(state.lifecycle.endpoint.is_none());
    drop(c);
}

/// A workspace whose scripted supervisor answers the observer, completes a
/// build at once, and for a run writes the command it was handed to
/// `received-command.json` before it exits (#89). The program never runs.
fn arguments_fixture() -> (PathBuf, rosm_workbench::backend::Startup) {
    use rosm_workbench::backend::Startup;
    use std::os::unix::fs::{PermissionsExt, symlink};
    let root = fixture();
    for path in [
        "workspace/pkg",
        "assets/workers",
        "assets/scripts",
        "assets/runtime-inputs",
        "prefix/bin",
        "prefix/conda-meta",
        "prefix/lib/python3.12/site-packages/rclpy",
        "runs",
    ] {
        fs::create_dir_all(root.join(path)).unwrap();
    }
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("workspace/pkg/package.xml"),"<package><name>fixture</name><version>1</version><export><build_type>ament_python</build_type></export></package>").unwrap();
    fs::write(
        root.join("workspace/program.py"),
        "# protocol peer handles this fixture",
    )
    .unwrap();
    for helper in ["workspace_operation.py", "workspace_program.py"] {
        fs::write(
            root.join("assets/workers").join(helper),
            "# selected fixture asset",
        )
        .unwrap();
    }
    // The console session worker is the real one: the scripted supervisor
    // runs it, so the shell really attaches to the test's terminal (#100).
    fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workers/console_session.py"),
        root.join("assets/workers/console_session.py"),
    )
    .unwrap();
    symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
    fs::write(
        root.join("prefix/bin/colcon"),
        "# not executed by protocol peer",
    )
    .unwrap();
    fs::write(
        root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        "inert metadata; not loaded",
    )
    .unwrap();
    fs::write(root.join("runtime.lock"), "version: 6\n").unwrap();
    let selection = root.join("selection.json");
    fs::write(&selection,serde_json::json!({"runtime_prefix":root.join("prefix"),"runtime_lock":root.join("runtime.lock"),"overlays":[],"domain":86,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root.join("workspace"),"context_generation":1,"run":null}).to_string()).unwrap();
    let supervisor = root.join("supervisor");
    fs::write(&supervisor, r#"#!/usr/bin/python3
import json,pathlib,sys
root=pathlib.Path(__file__).parent
if sys.argv[1]=='ros-context':
 identity={'context_id':'fixture-observer','context_generation':1,'run':None}
 stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
 def emit(event): print(json.dumps({'stamp':stamp,'event':event}),flush=True)
 emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['graph'],'dependencies':{}}})
 for line in sys.stdin:
  request=json.loads(line)
  if request['type']=='stop': break
  emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'nodes':[],'topics':[]}})
 sys.exit(0)
launch=json.loads(sys.stdin.readline());directory=pathlib.Path(sys.argv[2]).parent
kind=json.loads((directory/'operation.json').read_text())['kind']
for name in ['stdout.log','stderr.log']: (directory/name).write_text('')
if kind=='build': (directory/'install').mkdir()
else: (root/'received-command.json').write_text(launch['environment']['ROSM_WORKSPACE_COMMAND'])
temporary=directory/'exit.pending';temporary.write_text('{"returncode":0}');temporary.rename(directory/'exit.json')
for line in sys.stdin:
 if json.loads(line)['type']=='stop': break
"#).unwrap();
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    let startup = Startup {
        workspace: Some(root.join("workspace")),
        selection: Some(selection),
        program: Some(root.join("workspace/program.py")),
        repository: Some(root.join("assets")),
        supervisor: Some(supervisor),
        evidence_root: Some(root.join("runs")),
        ..Default::default()
    };
    (root, startup)
}

/// The arguments fixture with a scripted coordinator beside it (#192): the
/// `reset-run` branch answers every request with a paused, unrecorded world
/// until `start`, follows pause, resume and reset (generation advanced, time
/// zero, paused) and the `program_stopped` notice (#193), reports a ROS
/// selection on domain 98 with the SUBNET range, logs every stdin line it
/// receives and writes one Harmonic stderr line; the run branch keeps the
/// whole launch spec it is handed and prints one program line, exiting at
/// once, or on the stop line when `program-waits` exists beside it. Two
/// failure levers: `coordinator-deaf-after` names the operation after which
/// the coordinator closes its stdin, before it logs and answers that
/// request, then lingers, so the owner's next write fails at once;
/// `program-deaf` makes the program close its stdin after the launch spec
/// and exit, without an exit record, once `program-exit` exists.
fn beside_simulation_fixture() -> (PathBuf, rosm_workbench::backend::Startup) {
    use std::os::unix::fs::PermissionsExt;
    let (root, mut startup) = arguments_fixture();
    let supervisor = root.join("supervisor");
    fs::write(&supervisor, r#"#!/usr/bin/python3
import json,os,pathlib,sys,time
root=pathlib.Path(__file__).parent
if sys.argv[1]=='ros-context':
 identity={'context_id':'fixture-observer','context_generation':1,'run':None}
 stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
 def emit(event): print(json.dumps({'stamp':stamp,'event':event}),flush=True)
 emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['graph'],'dependencies':{}}})
 for line in sys.stdin:
  request=json.loads(line)
  if request['type']=='stop': break
  emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'nodes':[],'topics':[]}})
 sys.exit(0)
if sys.argv[1]=='reset-run':
 if (root/'coordinator-refuses').exists(): print((root/'coordinator-refuses').read_text(),file=sys.stderr);sys.exit(1)
 evidence=pathlib.Path(sys.argv[-1]);(evidence/'harmonic').mkdir(parents=True)
 (evidence/'harmonic/worker.stderr').write_text('[Msg] fixture world loaded\n')
 if (root/'helper').exists():
  helper=evidence/'processes/rsp-g1';helper.mkdir(parents=True)
  (helper/'stdout.log').write_text('Robot initialized\n');(helper/'stderr.log').write_text('[WARN] urdf argument\n');(helper/'exit.json').write_text('{"returncode":0}')
 identity={'context_id':'fixture-simulation','context_generation':1,'run':{'id':'fixture','generation':1}}
 stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
 def emit(event): print(json.dumps({'stamp':stamp,'event':event}),flush=True)
 emit({'type':'ready','hello':{'major':1,'minor':0,'role':'reset_coordinator','identity':identity,'operations':['observe','start','pause','resume','reset'],'dependencies':{}}})
 selection={'runtime_prefix':str(root/'prefix'),'runtime_lock':str(root/'runtime.lock'),'overlays':[],'domain':98,'discovery':{'range':'SUBNET','static_peers':[]},'cwd':str(root/'workspace'),'context_generation':1,'run':None}
 connection={'identity':identity,'ros_selection':selection,'harmonic_prefix':str(root/'prefix'),'partition':'fixture','world':'lab','resource_paths':[str(root/'assets')]}
 started=False;paused=True;ns=0;programs_stopped=True
 for line in sys.stdin:
  request=json.loads(line)
  if request['type']=='stop': break
  deaf=root/'coordinator-deaf-after'
  deaf=deaf.exists() and request.get('operation')==deaf.read_text()
  if deaf: os.close(0)
  with (root/'coordinator-requests.jsonl').open('a') as log: log.write(json.dumps(request)+'\n')
  if request['type']=='program_stopped': programs_stopped=True;continue
  operation=request['operation']
  if operation=='start': started=True;paused=False;ns=1000;programs_stopped=False
  if operation=='pause': paused=True
  if operation=='resume': paused=False
  if operation=='reset': identity['run']['generation']+=1;started=False;paused=True;ns=0;programs_stopped=True
  world={'state':'paused' if paused else 'running','simulation_ns':ns,'last_clock_observed_ns':0}
  emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'identity':identity,'world':world,'programs_stopped':programs_stopped,'recording':{'active':started},'scene_connection':connection}})
  if deaf: time.sleep(10);sys.exit(0)
 sys.exit(0)
spec=json.loads(pathlib.Path(sys.argv[2]).read_text()) if pathlib.Path(sys.argv[2]).is_file() else {}
if spec.get('role')=='scene':
 identity=spec['identity'];stamp={'identity':identity,'origin':'scene','observed_ns':1,'simulation_ns':None}
 def emit(event): print(json.dumps({'stamp':stamp,'event':event}),flush=True)
 emit({'type':'ready','hello':{'major':1,'minor':0,'role':'scene','identity':identity,'operations':['frame','release','camera','scene'],'dependencies':{}}})
 scene={'entities':[],'sensors':[],'diagnostics':['pbr_visual: material pbr not rendered'],'sequence':0,'pose_messages':0}
 for line in sys.stdin:
  request=json.loads(line)
  if request['type']=='stop': break
  emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':scene if request['operation']=='scene' else {}})
 sys.exit(0)
launch=json.loads(sys.stdin.readline());directory=pathlib.Path(sys.argv[2]).parent
kind=json.loads((directory/'operation.json').read_text())['kind']
for name in ['stdout.log','stderr.log']: (directory/name).write_text('')
if kind=='build': (directory/'install').mkdir()
else:
 (root/'received-launch.json').write_text(json.dumps(launch))
 (directory/'stdout.log').write_text('program beside the simulation\n')
if kind!='build' and (root/'program-deaf').exists():
 os.close(0);(root/'program-deaf-closed').write_text('')
 while not (root/'program-exit').exists(): time.sleep(0.01)
 sys.exit(0)
def finish():
 temporary=directory/'exit.pending';temporary.write_text('{"returncode":0}');temporary.rename(directory/'exit.json')
waits=kind!='build' and (root/'program-waits').exists()
if not waits: finish()
for line in sys.stdin:
 if json.loads(line)['type']=='stop': break
if waits: finish()
"#).unwrap();
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(
        root.join("simulation.json"),
        r#"{"version":2,"world":"lab.sdf","scope_topics":["/clock"],"record_topics":["/clock"],"helpers":[{"name":"rsp","argv":["rsp"],"node":"/robot_state_publisher"}]}"#,
    )
    .unwrap();
    startup.harmonic_native = Some(root.join("harmonic-native"));
    (root, startup)
}

/// A coordinator that refuses the open before Ready, such as for a ROS
/// domain another simulation holds (#303), shows its reason in the banner
/// and the Workbench log, not only "Simulation context stopped".
#[test]
fn a_coordinator_refusal_before_ready_shows_its_reason() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::World;
    let (root, startup) = beside_simulation_fixture();
    let reason = "ROS domain 173 is in use by another open simulation; set another domain in the runtime selection /x/runtime.json";
    fs::write(root.join("coordinator-refuses"), reason).unwrap();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| state.preview.is_some());
    controller.send(Command::Simulation(root.join("simulation.json")));
    let state = wait_for_owned(&controller, |state| state.world == World::Stopped);
    assert_eq!(
        state.diagnostic.as_deref(),
        Some(format!("Simulation context stopped: {reason}").as_str())
    );
    assert!(state.log.iter().any(|line| line.text == reason));
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// Opening a simulation shows the Scene in the first pane, whichever view
/// was shown before (#355).
#[test]
fn opening_a_simulation_shows_the_scene() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::View;
    let (root, startup) = beside_simulation_fixture();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| state.preview.is_some());
    controller.send(Command::View(View::Runs));
    wait_for_owned(&controller, |state| state.view == View::Runs);
    controller.send(Command::Simulation(root.join("simulation.json")));
    let state = wait_for_owned(&controller, |state| state.simulation_open());
    assert_eq!(state.view, View::Scene);
    drop(controller);
    // A worker may still write its evidence after the drop; the cleanup is best effort.
    let _ = fs::remove_dir_all(root);
}

/// With a simulation open, Start program starts the built program through
/// the owned-run path under the coordinator's ROS context (#192, spec #181):
/// the launch spec carries the build overlay first on `AMENT_PREFIX_PATH`
/// and the coordinator's domain and discovery range, then the coordinator
/// receives `start` with no program. The program gets its own run record
/// and Runs row beside the simulation's, its lines are the Program source
/// and the world's the Simulation source, and the simulation stays live
/// after the program exits.
#[test]
fn start_program_beside_an_open_simulation_runs_under_the_coordinator_context_with_its_own_record()
{
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::{OutputSource, StartOperation, World};
    let (root, startup) = beside_simulation_fixture();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::Simulation(root.join("simulation.json")));
    let state = wait_for_owned(&controller, |state| {
        state.simulation_open() && state.start_program() == (StartOperation::Program, true)
    });
    assert_eq!(state.world, World::Paused);
    controller.send(Command::Start);
    let state = wait_for_owned(&controller, |state| {
        state.owned.display() == "run exited 0" && state.world == World::Running
    });
    // The launch spec: the build overlay, then the runtime prefix, on the
    // ament path; the coordinator's domain and range, not the workspace's.
    let launch: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("received-launch.json")).unwrap())
            .unwrap();
    let environment = &launch["environment"];
    let ament: Vec<&str> = environment["AMENT_PREFIX_PATH"]
        .as_str()
        .unwrap()
        .split(':')
        .collect();
    assert_eq!(ament.len(), 2, "{ament:?}");
    assert!(
        ament[0].starts_with(root.join("runs/build-").to_str().unwrap())
            && ament[0].ends_with("/install/"),
        "{ament:?}"
    );
    assert_eq!(ament[1], root.join("prefix/").to_str().unwrap());
    assert_eq!(environment["ROS_DOMAIN_ID"], "98");
    assert_eq!(environment["ROS_AUTOMATIC_DISCOVERY_RANGE"], "SUBNET");
    // The coordinator's start carries no program.
    let requests: Vec<serde_json::Value> =
        fs::read_to_string(root.join("coordinator-requests.jsonl"))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
    let start = requests
        .iter()
        .find(|request| request["operation"] == "start")
        .expect("the coordinator received start");
    assert_eq!(start["arguments"], serde_json::json!({}));
    // Two records, two rows: the simulation's and the program's.
    let kinds: Vec<&str> = state
        .runs
        .iter()
        .map(|record| record["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["run", "simulation", "build"], "{kinds:?}");
    let rows: Vec<String> = state
        .run_rows()
        .into_iter()
        .map(|row| format!("{}: {}", row.run, row.program))
        .collect();
    assert_eq!(
        rows,
        ["1: program", "simulation: simulation", "build: build"],
        "{rows:?}"
    );
    // Two output sources.
    let line = |source: OutputSource| {
        state
            .log
            .iter()
            .find(|line| line.source == source)
            .map(|line| line.text.clone())
    };
    assert_eq!(
        line(OutputSource::Stdout).as_deref(),
        Some("program beside the simulation")
    );
    assert_eq!(
        line(OutputSource::Simulation).as_deref(),
        Some("[Msg] fixture world loaded")
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// A helper of the simulation (#201, spec #182) is a process of the
/// simulation run: the Runs view lists it with its exit code when the
/// simulation record is opened, and its lines are the Simulation source
/// with the helper's label as the node.
#[test]
fn a_helper_is_listed_as_a_process_of_the_simulation_run_and_its_lines_are_simulation_output() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::OutputSource;
    let (root, startup) = beside_simulation_fixture();
    fs::write(root.join("helper"), "").unwrap();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| state.preview.is_some());
    controller.send(Command::Simulation(root.join("simulation.json")));
    // The two helper logs are read in separate polls; wait for both lines.
    let state = wait_for_owned(&controller, |state| {
        state.simulation_open()
            && state
                .log
                .iter()
                .filter(|line| line.source == OutputSource::Simulation && line.node == "rsp-g1")
                .count()
                >= 2
    });
    let helper_lines: Vec<String> = state
        .log
        .iter()
        .filter(|line| line.node == "rsp-g1")
        .map(|line| format!("{:?} {}", line.severity, line.text))
        .collect();
    assert_eq!(
        helper_lines,
        ["Info Robot initialized", "Warn [WARN] urdf argument"],
        "{helper_lines:?}"
    );
    // The helper's declared node is owned by the simulation (#182).
    assert_eq!(
        state.node_ownership("/robot_state_publisher"),
        "owned by the simulation, helper rsp"
    );
    let id = state
        .runs
        .iter()
        .find(|record| record["kind"] == "simulation")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    controller.send(Command::History(id.clone()));
    let state = wait_for_owned(&controller, |state| state.historical_output.is_some());
    let (shown, output) = state.historical_output.unwrap();
    assert_eq!(shown, id);
    // The record shows the helper logs and the world's own worker log; it
    // has no program log pair, so no missing-file line (#182, #203 C).
    assert_eq!(
        output,
        "rsp-g1, exit 0\ncoordinator/harmonic/worker.stderr:\n[Msg] fixture world loaded\n\n\
         coordinator/processes/rsp-g1/stdout.log:\nRobot initialized\n\n\
         coordinator/processes/rsp-g1/stderr.log:\n[WARN] urdf argument\n"
    );
    assert!(!output.contains("No such file"), "{output}");
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// Once the scene worker is gone (#182, #203 D), a click into the empty Scene
/// view is dropped: the window says so once, in the Workbench tab, and never
/// logs `Camera command not sent` per click.
#[test]
fn camera_commands_after_the_scene_worker_exited_are_dropped_with_one_line() {
    use rosm_workbench::backend::{Command, Controller, SCENE_COMMANDS_DROPPED};
    use rosm_workbench::state::View;
    let (root, mut startup) = beside_simulation_fixture();
    // The scene worker fails at once: the repository has no Harmonic lock.
    startup.scene_native = Some(root.join("scene-native"));
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| state.preview.is_some());
    controller.send(Command::Simulation(root.join("simulation.json")));
    wait_for_owned(&controller, |state| {
        state.simulation_open()
            && state
                .diagnostic
                .as_deref()
                .is_some_and(|text| text.starts_with("Scene disconnected: "))
    });
    for _ in 0..3 {
        controller.send(Command::Camera(rosm_scene::CameraCommand::Orbit {
            x: 1.0,
            y: 0.0,
        }));
    }
    controller.send(Command::View(View::Runs));
    let state = wait_for_owned(&controller, |state| state.view == View::Runs);
    let camera: Vec<&str> = state
        .log
        .iter()
        .map(|line| line.text.as_str())
        .filter(|text| text.contains("amera") || *text == SCENE_COMMANDS_DROPPED)
        .collect();
    assert_eq!(camera, [SCENE_COMMANDS_DROPPED], "{:?}", state.log);
    assert!(
        state
            .diagnostic
            .as_deref()
            .is_none_or(|text| !text.contains("Camera command")),
        "{:?}",
        state.diagnostic
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// The final run record keeps the scene worker's last diagnostics list
/// (#183): the simulation's close invalidates the scene before the record is
/// written, and `scene_diagnostics` is still the list, not null.
#[test]
fn the_final_simulation_record_stores_the_last_scene_diagnostics() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::View;
    let (root, mut startup) = beside_simulation_fixture();
    // The scene session reads the repository's Harmonic lock before it spawns.
    fs::create_dir_all(root.join("assets/runtime-inputs/harmonic")).unwrap();
    fs::write(
        root.join("assets/runtime-inputs/harmonic/pixi.lock"),
        "version: 7\n",
    )
    .unwrap();
    startup.scene_native = Some(root.join("scene-native"));
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| state.preview.is_some());
    controller.send(Command::View(View::Scene));
    controller.send(Command::Simulation(root.join("simulation.json")));
    let diagnostics = serde_json::json!(["pbr_visual: material pbr not rendered"]);
    wait_for_owned(&controller, |state| {
        state.simulation_open() && state.scene_diagnostics == diagnostics
    });
    controller.send(Command::Stop);
    let state = wait_for_owned(&controller, |state| {
        state.runs.first().is_some_and(|run| {
            run["kind"] == "simulation" && run["status"] == "stopped" && run["historical"] == true
        })
    });
    assert!(state.scene_identity.is_none());
    assert_eq!(state.runs[0]["scene_diagnostics"], diagnostics);
    let record: serde_json::Value = serde_json::from_reader(
        fs::File::open(
            PathBuf::from(state.runs[0]["evidence"].as_str().unwrap()).join("workbench-run.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(record["scene_diagnostics"], diagnostics);
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// The stdin lines the scripted coordinator received, in order.
fn coordinator_lines(root: &std::path::Path) -> Vec<serde_json::Value> {
    fs::read_to_string(root.join("coordinator-requests.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// A simulation open beside a built, waiting program: the fixture with
/// `program-waits`, built, the simulation opened and Start program enabled.
fn open_beside_a_waiting_program() -> (PathBuf, rosm_workbench::backend::Controller) {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::StartOperation;
    let (root, startup) = beside_simulation_fixture();
    fs::write(root.join("program-waits"), "").unwrap();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::Simulation(root.join("simulation.json")));
    wait_for_owned(&controller, |state| {
        state.simulation_open() && state.start_program() == (StartOperation::Program, true)
    });
    (root, controller)
}

/// Stop owned run beside a simulation stops the program alone (#193, spec
/// #181 stories 21, 24): Pause and Resume leave the program live; Stop ends
/// the program's record as stopped, sends the coordinator the
/// `program_stopped` notice, and leaves the world running and the simulation
/// row live, so Stop owned run stays and Close simulation does not show.
/// Build then works beside the running world.
#[test]
fn stop_owned_run_beside_a_simulation_stops_the_program_alone_and_pause_and_resume_leave_it_live() {
    use rosm_workbench::backend::Command;
    use rosm_workbench::state::{OwnedRun, World};
    let (root, controller) = open_beside_a_waiting_program();
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| {
        state.owned == OwnedRun::Running && state.world == World::Running
    });
    controller.send(Command::Pause);
    let state = wait_for_owned(&controller, |state| state.world == World::Paused);
    assert_eq!(state.owned, OwnedRun::Running);
    assert!(
        !state.can_close_simulation(),
        "a live program is a started run"
    );
    controller.send(Command::Resume);
    let state = wait_for_owned(&controller, |state| state.world == World::Running);
    assert_eq!(state.owned, OwnedRun::Running);
    controller.send(Command::Stop);
    let state = wait_for_owned(&controller, |state| state.owned.display() == "run stopped");
    assert_eq!(state.world, World::Running);
    assert!(state.simulation_open());
    assert_eq!(state.runs[0]["kind"], "run");
    assert_eq!(state.runs[0]["status"], "stopped");
    let simulation = state
        .runs
        .iter()
        .find(|record| record["kind"] == "simulation")
        .expect("the simulation row");
    assert_eq!(simulation["historical"], false, "{simulation}");
    // The program stopped, the simulation runs on: Close simulation (#259).
    assert!(!state.stop_owned_run_shown() && state.can_close_simulation());
    let deadline = Instant::now() + Duration::from_secs(4);
    let lines = loop {
        let lines = coordinator_lines(&root);
        if lines.iter().any(|line| line["type"] == "program_stopped") {
            break lines;
        }
        assert!(
            Instant::now() < deadline,
            "no program_stopped notice: {lines:?}"
        );
        thread::sleep(Duration::from_millis(5));
    };
    // The notice follows the resume, and no reset follows the notice: the
    // observe after it refreshes the programs-stopped fact (spec #181 story 21).
    let notice = lines
        .iter()
        .position(|line| line["type"] == "program_stopped")
        .unwrap();
    assert_eq!(lines[notice - 1]["operation"], "resume", "{lines:?}");
    assert!(lines.iter().all(|line| line["operation"] != "reset"));
    controller.send(Command::Build);
    let state = wait_for_owned(&controller, |state| {
        state.runs.iter().filter(|r| r["kind"] == "build").count() == 2 && state.build_ready
    });
    assert_eq!(state.owned.display(), "build exited 0");
    assert!(state.simulation_open() && state.world == World::Running);
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// Start program again after Stop owned run beside a simulation, without
/// Reset and without reopening (spec #181 stories 9, 21): the world keeps
/// running with its recording, Start program is enabled once the program's
/// record is written, the second run gets its own record and Runs row, the
/// simulation row stays live throughout, and the coordinator receives
/// `start` twice with no `reset` between.
#[test]
fn start_program_again_after_stop_owned_run_beside_a_simulation_without_reset() {
    use rosm_workbench::backend::Command;
    use rosm_workbench::state::{OwnedRun, StartOperation, World};
    let (root, controller) = open_beside_a_waiting_program();
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| {
        state.owned == OwnedRun::Running && state.world == World::Running
    });
    controller.send(Command::Stop);
    let state = wait_for_owned(&controller, |state| {
        state.owned.display() == "run stopped"
            && state.start_program() == (StartOperation::Program, true)
    });
    assert_eq!(state.world, World::Running);
    assert!(state.scene.as_ref().unwrap()["recording"]["active"] == true);
    assert!(state.can_close_simulation() && !state.can_start_simulation());
    controller.send(Command::Start);
    let state = wait_for_owned(&controller, |state| {
        state.owned == OwnedRun::Running && state.world == World::Running
    });
    assert_eq!(state.start_program(), (StartOperation::Program, false));
    controller.send(Command::Stop);
    let state = wait_for_owned(&controller, |state| {
        state.runs.iter().filter(|r| r["kind"] == "run").count() == 2
    });
    assert!(
        state
            .runs
            .iter()
            .filter(|r| r["kind"] == "run")
            .all(|r| r["status"] == "stopped")
    );
    let rows: Vec<String> = state
        .run_rows()
        .into_iter()
        .map(|row| format!("{}: {}", row.run, row.program))
        .collect();
    assert_eq!(
        rows,
        [
            "2: program",
            "simulation: simulation",
            "1: program",
            "build: build"
        ],
        "{rows:?}"
    );
    let simulation = state
        .runs
        .iter()
        .find(|record| record["kind"] == "simulation")
        .expect("the simulation row");
    assert_eq!(simulation["historical"], false, "{simulation}");
    assert!(state.simulation_open() && state.world == World::Running);
    let kinds: Vec<String> = coordinator_lines(&root)
        .iter()
        .map(|line| {
            line["operation"]
                .as_str()
                .unwrap_or(line["type"].as_str().unwrap())
                .to_owned()
        })
        .collect();
    assert_eq!(
        kinds.iter().filter(|k| *k == "start").count(),
        2,
        "{kinds:?}"
    );
    assert!(!kinds.iter().any(|k| k == "reset"), "{kinds:?}");
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// Reset beside a live program stops the program first, then resets (#193,
/// spec #181 stories 25, 26): the program's record reads stopped, the
/// coordinator received the notice before `reset`, the generation advanced
/// and the world is paused with programs stopped, so Start program is
/// enabled again; pressing it runs the program and sends a second `start`.
#[test]
fn reset_beside_a_live_program_stops_it_first_and_start_after_reset_runs_it_again() {
    use rosm_workbench::backend::Command;
    use rosm_workbench::state::{OwnedRun, StartOperation, World};
    let (root, controller) = open_beside_a_waiting_program();
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| {
        state.owned == OwnedRun::Running && state.world == World::Running
    });
    controller.send(Command::Reset);
    let state = wait_for_owned(&controller, |state| {
        state.world == World::Paused && state.owned.display() == "run stopped"
    });
    let scene = state.scene.as_ref().expect("a scene");
    assert_eq!(scene["identity"]["run"]["generation"], 2);
    assert_eq!(scene["programs_stopped"], true);
    let program = state
        .runs
        .iter()
        .find(|record| record["kind"] == "run")
        .unwrap();
    assert_eq!(program["status"], "stopped");
    assert!(state.can_start_simulation());
    assert_eq!(state.start_program(), (StartOperation::Program, true));
    assert!(state.can_close_simulation() && !state.stop_owned_run_shown());
    let kinds: Vec<String> = coordinator_lines(&root)
        .iter()
        .map(|line| {
            line["operation"]
                .as_str()
                .unwrap_or(line["type"].as_str().unwrap())
                .to_owned()
        })
        .collect();
    let notice = kinds
        .iter()
        .position(|k| k == "program_stopped")
        .expect("the notice");
    let reset = kinds.iter().position(|k| k == "reset").expect("the reset");
    assert!(notice < reset, "{kinds:?}");
    controller.send(Command::Start);
    let state = wait_for_owned(&controller, |state| {
        state.owned == OwnedRun::Running && state.world == World::Running
    });
    assert_eq!(
        state.runs.iter().filter(|r| r["kind"] == "run").count(),
        1,
        "one finished run, one live"
    );
    assert_eq!(
        coordinator_lines(&root)
            .iter()
            .filter(|line| line["operation"] == "start")
            .count(),
        2
    );
    controller.send(Command::Stop);
    wait_for_owned(&controller, |state| state.owned.display() == "run stopped");
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// A reset request the coordinator cannot take once the program it waited
/// for has ended (review of spec #181, #193): the owned run still finishes
/// as stopped, the world reads the failed reset and the diagnostic names the
/// failure, so nothing stays stopping forever.
#[test]
fn a_reset_request_refused_after_the_program_ended_finishes_the_owned_run_and_fails_the_world() {
    use rosm_workbench::backend::Command;
    use rosm_workbench::state::{OwnedRun, World, WorldOperation};
    let (root, controller) = open_beside_a_waiting_program();
    fs::write(root.join("coordinator-deaf-after"), "start").unwrap();
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| {
        state.owned == OwnedRun::Running && state.world == World::Running
    });
    controller.send(Command::Reset);
    let state = wait_for_owned(&controller, |state| state.owned.display() == "run stopped");
    assert!(
        matches!(
            state.world,
            World::Failed {
                operation: WorldOperation::Reset,
                ..
            }
        ),
        "{:?}",
        state.world
    );
    assert!(state.diagnostic.is_some());
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// A coordinator start that cannot be sent after the program launched
/// (review of spec #181, #192): the program is stopped through the owned
/// stop path, the diagnostic names the failure, the world stays as it was
/// and the coordinator never hears `start`.
#[test]
fn a_failed_coordinator_start_stops_the_launched_program_and_names_the_failure() {
    use rosm_workbench::backend::Command;
    use rosm_workbench::state::{StartOperation, World};
    let (root, controller) = open_beside_a_waiting_program();
    // The coordinator goes deaf answering the resume, so the start that
    // follows the program's launch is the first write it cannot take.
    fs::write(root.join("coordinator-deaf-after"), "resume").unwrap();
    controller.send(Command::Resume);
    let state = wait_for_owned(&controller, |state| state.world == World::Running);
    assert_eq!(state.start_program(), (StartOperation::Program, true));
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| state.owned.display() == "run stopped");
    // The run's end refreshes the previews; the diagnostic must outlive it (#261).
    thread::sleep(Duration::from_millis(300));
    let state = controller.snapshot();
    assert_eq!(state.world, World::Running);
    assert!(
        state
            .diagnostic
            .as_deref()
            .is_some_and(|d| d.contains("Simulation start failed")),
        "{:?}",
        state.diagnostic
    );
    assert!(
        coordinator_lines(&root)
            .iter()
            .all(|line| line["operation"] != "start")
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// Reset world… whose program stop cannot be sent (review of spec #181,
/// #193) arms no reset: when the program later ends by itself the
/// coordinator gets the notice and an observe, not a reset nobody
/// confirmed, and the world keeps running.
#[test]
fn a_reset_whose_program_stop_fails_arms_no_reset_for_the_programs_own_exit() {
    use rosm_workbench::backend::Command;
    use rosm_workbench::state::{OwnedRun, World};
    let (root, controller) = open_beside_a_waiting_program();
    fs::write(root.join("program-deaf"), "").unwrap();
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| {
        state.owned == OwnedRun::Running && state.world == World::Running
    });
    // Running is shown before the program closes its input; a stop sent
    // earlier would still be written (#261).
    let deadline = Instant::now() + Duration::from_secs(12);
    while !root.join("program-deaf-closed").exists() {
        assert!(
            Instant::now() < deadline,
            "the program never closed its input"
        );
        thread::sleep(Duration::from_millis(5));
    }
    controller.send(Command::Reset);
    // The stop is requested, failed or not, before the program's own exit.
    wait_for_owned(&controller, |state| {
        matches!(state.owned, OwnedRun::Stopping(_))
    });
    fs::write(root.join("program-exit"), "").unwrap();
    wait_for_owned(&controller, |state| state.owned.display() == "run stopped");
    let deadline = Instant::now() + Duration::from_secs(12);
    let (lines, notice) = loop {
        let lines = coordinator_lines(&root);
        let notice = lines
            .iter()
            .position(|line| line["type"] == "program_stopped");
        if let Some(notice) = notice
            && lines.len() > notice + 1
        {
            break (lines, notice);
        }
        assert!(Instant::now() < deadline, "{lines:?}");
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(lines[notice + 1]["operation"], "observe", "{lines:?}");
    let state = wait_for_owned(&controller, |state| state.world == World::Running);
    assert!(state.simulation_open());
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// Selecting another script with a simulation open fills its empty field
/// even though the backend still holds the text of the program being left
/// (review of spec #181, #194). The window then sends its field text when
/// that text differs from the text the backend published after the change
/// (#282).
#[test]
fn selecting_another_program_beside_a_simulation_fills_despite_the_text_left_by_the_previous_one() {
    use rosm_workbench::backend::Command;
    use rosm_workbench::state::USE_SIM_TIME_ARGUMENTS;
    let (root, controller) = open_beside_a_waiting_program();
    controller.send(Command::SetArguments("--token s3cret".into()));
    wait_for_owned(&controller, |state| {
        state.arguments.text == "--token s3cret"
    });
    fs::write(
        root.join("workspace/other.py"),
        "# protocol peer handles this fixture",
    )
    .unwrap();
    controller.send(Command::SelectProgram(root.join("workspace/other.py")));
    let state = wait_for_owned(&controller, |state| {
        state
            .entrypoint
            .as_deref()
            .is_some_and(|program| program.ends_with("other.py"))
    });
    assert_eq!(state.arguments.text, USE_SIM_TIME_ARGUMENTS);
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// The owned-operation rule with a simulation open (#193, spec #181 stories
/// 22, 23): Build runs beside an open simulation with no program live and
/// is refused with the existing words while the program is live; Install is
/// refused while the simulation is open; Open simulation is refused while
/// the program is live.
#[test]
fn build_runs_beside_an_open_simulation_and_the_owned_rule_refuses_the_rest() {
    use rosm_workbench::backend::Command;
    use rosm_workbench::state::{OWNED_OPERATION_ACTIVE, OwnedRun, World};
    let (root, controller) = open_beside_a_waiting_program();
    controller.send(Command::Install);
    wait_for_owned(&controller, |state| {
        state.diagnostic.as_deref() == Some(OWNED_OPERATION_ACTIVE)
    });
    controller.send(Command::Build);
    let state = wait_for_owned(&controller, |state| {
        state.runs.iter().filter(|r| r["kind"] == "build").count() == 2 && state.build_ready
    });
    assert_eq!(state.owned.display(), "build exited 0");
    assert!(state.simulation_open() && state.world == World::Paused);
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| {
        state.owned == OwnedRun::Running && state.world == World::Running
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| {
        state.diagnostic.as_deref() == Some(OWNED_OPERATION_ACTIVE)
    });
    controller.send(Command::Simulation(root.join("simulation.json")));
    wait_for_owned(&controller, |state| {
        state.diagnostic.as_deref() == Some("Stop the current run before opening a simulation")
    });
    controller.send(Command::Stop);
    wait_for_owned(&controller, |state| state.owned.display() == "run stopped");
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// With a simulation open and the arguments field empty, the field is filled
/// with `use_sim_time` once and Start sends that vector to the program
/// (#194, spec #181).
#[test]
fn start_beside_a_simulation_sends_the_prefilled_use_sim_time_arguments() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::{StartOperation, USE_SIM_TIME_ARGUMENTS};
    let (root, startup) = beside_simulation_fixture();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::Simulation(root.join("simulation.json")));
    let state = wait_for_owned(&controller, |state| {
        state.simulation_open() && state.start_program() == (StartOperation::Program, true)
    });
    assert_eq!(state.arguments.text, USE_SIM_TIME_ARGUMENTS);
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| state.owned.display() == "run exited 0");
    let launch: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("received-launch.json")).unwrap())
            .unwrap();
    let command: serde_json::Value = serde_json::from_str(
        launch["environment"]["ROSM_WORKSPACE_COMMAND"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        user_arguments(&command),
        ["--ros-args", "-p", "use_sim_time:=true"]
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// An edit of the prefilled field applies on the next Start (#279): the
/// program receives the edited vector, not the use_sim_time default.
#[test]
fn an_edit_of_the_prefilled_arguments_applies_on_the_next_start() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::{StartOperation, USE_SIM_TIME_ARGUMENTS};
    let (root, startup) = beside_simulation_fixture();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::Simulation(root.join("simulation.json")));
    wait_for_owned(&controller, |state| {
        state.arguments.text == USE_SIM_TIME_ARGUMENTS
            && state.start_program() == (StartOperation::Program, true)
    });
    controller.send(Command::SetArguments(format!(
        "{USE_SIM_TIME_ARGUMENTS} -p max_v:=4.0"
    )));
    let expected = ["--ros-args", "-p", "use_sim_time:=true", "-p", "max_v:=4.0"];
    wait_for_owned(&controller, |state| state.arguments.vector == expected);
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| state.owned.display() == "run exited 0");
    let launch: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("received-launch.json")).unwrap())
            .unwrap();
    let command: serde_json::Value = serde_json::from_str(
        launch["environment"]["ROSM_WORKSPACE_COMMAND"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(user_arguments(&command), expected);
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// The tail of a command's argument list after the worker, the context and
/// the program: the user vector as the program receives it.
fn user_arguments(command: &serde_json::Value) -> Vec<String> {
    let args = command["args"].as_array().expect("command args");
    args[rosm_workspace::PROGRAM_ARGUMENTS_START..]
        .iter()
        .map(|a| a.as_str().unwrap().to_owned())
        .collect()
}

/// Start sends the vector split from the field text: a quoted argument stays
/// one argument. The record's durable command metadata keeps the vector with
/// the existing redaction, which hides every user argument (#89).
#[test]
fn start_sends_the_split_vector_and_the_record_keeps_the_public_vector() {
    use rosm_workbench::backend::{Command, Controller};
    let (root, startup) = arguments_fixture();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::SetArguments(
        "--ros-args --remap 'turtle1/cmd_vel:=turtle2/cmd_vel' \"a b\" --token s3cret".into(),
    ));
    let expected = [
        "--ros-args",
        "--remap",
        "turtle1/cmd_vel:=turtle2/cmd_vel",
        "a b",
        "--token",
        "s3cret",
    ];
    // The vector and the preview are published one after the other, so wait
    // for the preview that carries it.
    let state = wait_for_owned(&controller, |state| {
        state.arguments.vector == expected
            && state.preview.as_ref().is_some_and(|preview| {
                preview["program"]["command"]["args"]
                    .as_array()
                    .is_some_and(|args| {
                        args.len() == rosm_workspace::PROGRAM_ARGUMENTS_START + expected.len()
                    })
            })
    });
    assert_eq!(state.arguments.error, None);
    assert_eq!(
        state.arguments.rows(),
        [
            "1: --ros-args",
            "2: --remap",
            "3: turtle1/cmd_vel:=turtle2/cmd_vel",
            "4: a b",
            "5: --token",
            "6: s3cret"
        ]
    );
    // The preview is the exact command, before anything durable is written.
    assert_eq!(
        user_arguments(&state.preview.as_ref().unwrap()["program"]["command"]),
        expected
    );
    assert!(state.can_start());
    controller.send(Command::Start);
    let state = wait_for_owned(&controller, |state| {
        state.owned.display() == "run exited 0"
            && state
                .runs
                .first()
                .is_some_and(|run| run["kind"] == "run" && run["historical"] == true)
    });
    // The supervisor received the private command with the vector as typed.
    let received: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("received-command.json")).unwrap())
            .unwrap();
    assert_eq!(user_arguments(&received), expected);
    // The record keeps the public vector: one entry per argument, each one
    // redacted by the existing rule for user arguments, unchanged here.
    let record = &state.runs[0];
    assert_eq!(
        record["command"]["args"][rosm_workspace::PROGRAM_ARGUMENTS_START - 1],
        root.join("workspace/program.py").to_str().unwrap()
    );
    assert_eq!(
        user_arguments(&record["command"]),
        vec!["<redacted>"; expected.len()]
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// A startup JSON `arguments` list, with no SetArguments sent, prefills the
/// field with the joined text and is the vector Start passes to the program
/// (#89, #91): the supervisor's private command holds the original vector
/// and the record keeps one redacted entry per argument.
#[test]
fn a_startup_arguments_list_prefills_the_field_and_is_the_vector_start_sends() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::join_arguments;
    let (root, mut startup) = arguments_fixture();
    let vector: Vec<String> = [
        "--ros-args",
        "--remap",
        "turtle1/cmd_vel:=turtle2/cmd_vel",
        "a b",
        "it's",
        "$HOME",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    startup.arguments = vector.clone();
    startup.program = None;
    let controller = Controller::start(startup);
    let state = wait_for_owned(&controller, |state| state.workspace.is_some());
    assert_eq!(state.arguments.text, join_arguments(&vector));
    assert_eq!(state.arguments.vector, vector);
    controller.send(Command::SelectProgram(root.join("workspace/program.py")));
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    let state = wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    assert_eq!(
        state.arguments.text,
        "--ros-args --remap turtle1/cmd_vel:=turtle2/cmd_vel 'a b' 'it'\\''s' $HOME"
    );
    assert_eq!(state.arguments.error, None);
    assert_eq!(
        user_arguments(&state.preview.as_ref().unwrap()["program"]["command"]),
        vector
    );
    assert!(state.can_start());
    controller.send(Command::Start);
    let state = wait_for_owned(&controller, |state| {
        state.owned.display() == "run exited 0"
            && state
                .runs
                .first()
                .is_some_and(|run| run["kind"] == "run" && run["historical"] == true)
    });
    let received: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("received-command.json")).unwrap())
            .unwrap();
    assert_eq!(user_arguments(&received), vector);
    let record = &state.runs[0];
    assert_eq!(
        user_arguments(&record["command"]),
        vec!["<redacted>"; vector.len()]
    );
    // The field is still the joined text: no edit took place.
    assert_eq!(state.arguments.text, join_arguments(&vector));
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// An unbalanced quote keeps Start disabled, and a Start sent anyway is
/// refused with the same words: no supervisor is launched and no run record
/// is created (#89).
#[test]
fn an_unbalanced_quote_never_sends_start() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::state::{ARGUMENTS_UNBALANCED_QUOTE, InputField};
    let (root, startup) = arguments_fixture();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::SetArguments("--remap 'turtle1/cmd_vel".into()));
    let state = wait_for_owned(&controller, |state| state.arguments.error.is_some());
    assert_eq!(
        state.arguments.error.as_deref(),
        Some(ARGUMENTS_UNBALANCED_QUOTE)
    );
    assert_eq!(state.arguments.text, "--remap 'turtle1/cmd_vel");
    assert_eq!(state.arguments.vector, Vec::<String>::new());
    assert!(!state.can_start());
    let records_before = state.runs.len();
    controller.send(Command::Start);
    let state = wait_for_owned(&controller, |state| {
        state.field_error(InputField::Arguments) == Some(ARGUMENTS_UNBALANCED_QUOTE)
    });
    // The refusal is shown at the arguments field, not in the banner (#139).
    assert_eq!(state.diagnostic, None);
    assert_eq!(state.owned.display(), "build exited 0");
    assert!(!state.is_busy());
    assert_eq!(state.runs.len(), records_before);
    assert!(!root.join("received-command.json").exists());
    // Fixing the text clears the way: the next Start goes through.
    controller.send(Command::SetArguments("--remap 'turtle1/cmd_vel'".into()));
    wait_for_owned(&controller, |state| state.can_start());
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| state.owned.display() == "run exited 0");
    let received: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("received-command.json")).unwrap())
            .unwrap();
    assert_eq!(user_arguments(&received), ["--remap", "turtle1/cmd_vel"]);
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// Typing while a run is active changes nothing in the running process: the
/// new vector shows in the state and applies to the next Start only (#89).
#[test]
fn arguments_typed_during_a_run_apply_to_the_next_start_only() {
    use rosm_workbench::backend::{Command, Controller};
    let (root, startup) = escalation_fixture("finished");
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::SetArguments("first".into()));
    wait_for_owned(&controller, |state| state.arguments.vector == ["first"]);
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| {
        state.owned.display() == "Owned program active" && state.graph.is_some()
    });
    controller.send(Command::SetArguments("second 'and third'".into()));
    let state = wait_for_owned(&controller, |state| {
        state.arguments.vector == ["second", "and third"]
    });
    assert_eq!(state.owned.display(), "Owned program active");
    assert!(state.live_build_record.is_some());
    assert!(!state.can_start());
    controller.send(Command::Stop);
    for marker in ["advance-terminate", "advance-kill", "advance-finish"] {
        fs::write(root.join(marker), "").unwrap();
    }
    let state = wait_for_owned(&controller, |state| {
        state.owned.display() == "run stopped" && state.can_start()
    });
    assert_eq!(state.arguments.vector, ["second", "and third"]);
    drop(controller);
}

/// A selected historical record shows its public argument vector in the Runs
/// view line: one entry per argument, each one as the record keeps it, so the
/// existing redaction of user arguments shows as `<redacted>` (#90). The
/// build record, which has no program arguments, reads `No arguments`.
#[test]
fn a_selected_historical_record_shows_its_public_arguments_line() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::run_record::{arguments_line, public_arguments};
    let (root, startup) = arguments_fixture();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::SetArguments("--ros-args --remap 'a b:=c'".into()));
    wait_for_owned(&controller, |state| {
        state.arguments.vector.len() == 3 && state.can_start()
    });
    controller.send(Command::Start);
    let state = wait_for_owned(&controller, |state| {
        state.owned.display() == "run exited 0"
            && state
                .runs
                .first()
                .is_some_and(|run| run["kind"] == "run" && run["historical"] == true)
    });
    let run_id = state.runs[0]["id"].as_str().unwrap().to_owned();
    let build_id = state
        .runs
        .iter()
        .find(|run| run["kind"] == "build")
        .and_then(|run| run["id"].as_str())
        .unwrap()
        .to_owned();
    controller.send(Command::History(run_id.clone()));
    let state = wait_for_owned(&controller, |state| {
        state.historical.as_deref() == Some(run_id.as_str())
    });
    let record = state.historical_record().expect("the selected record");
    assert_eq!(
        public_arguments(record),
        vec!["<redacted>", "<redacted>", "<redacted>"]
    );
    assert_eq!(
        arguments_line(&public_arguments(record)),
        "Arguments: <redacted> <redacted> <redacted>"
    );
    controller.send(Command::History(build_id.clone()));
    let state = wait_for_owned(&controller, |state| {
        state.historical.as_deref() == Some(build_id.as_str())
    });
    let record = state
        .historical_record()
        .expect("the selected build record");
    assert_eq!(arguments_line(&public_arguments(record)), "No arguments");
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// The window learns the selection from the published state, so the
/// settings entry the command line reads (#98) can follow it: a selected
/// runtime is published as its path, exactly as given.
#[test]
fn a_selected_runtime_is_published_as_its_selection_path() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    let root = fixture();
    let selection = root.join("selection.json");
    fs::write(
        &selection,
        serde_json::json!({
            "runtime_prefix": root.join("prefix"),
            "runtime_lock": root.join("runtime.lock"),
            "overlays": [],
            "domain": 86,
            "discovery": {"range": "LOCALHOST", "static_peers": []},
            "cwd": root,
            "context_generation": 1,
            "run": null
        })
        .to_string(),
    )
    .unwrap();
    let controller = Controller::start(Startup::default());
    let published = |expected: Option<&str>| {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let snapshot = controller.snapshot();
            if snapshot.selection_path.as_deref() == expected {
                return snapshot;
            }
            assert!(
                Instant::now() < deadline,
                "selection_path stayed {:?}, diagnostic {:?}",
                snapshot.selection_path,
                snapshot.diagnostic
            );
            thread::sleep(Duration::from_millis(10));
        }
    };
    published(None);
    controller.send(Command::SelectRuntime(selection.clone()));
    published(Some(&selection.display().to_string()));
    let second = root.join("second.json");
    fs::copy(&selection, &second).unwrap();
    controller.send(Command::SelectRuntime(second.clone()));
    published(Some(&second.display().to_string()));
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// A `runtime.json` with relative paths (#188): the window reads the prefix
/// against the file's folder, so the runtime line shows the absolute path.
#[test]
fn a_relative_selection_shows_the_resolved_absolute_prefix_in_the_runtime_line() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    let root = fixture();
    let selection = root.join("runtime.json");
    fs::write(
        &selection,
        serde_json::json!({
            "runtime_prefix": ".pixi/envs/default",
            "runtime_lock": "pixi.lock",
            "overlays": [],
            "domain": 86,
            "discovery": {"range": "LOCALHOST", "static_peers": []},
            "cwd": ".",
            "context_generation": 1,
            "run": null
        })
        .to_string(),
    )
    .unwrap();
    let controller = Controller::start(Startup::default());
    controller.send(Command::SelectRuntime(selection));
    let deadline = Instant::now() + Duration::from_secs(5);
    let line = loop {
        let snapshot = controller.snapshot();
        if let Some(line) = snapshot.runtime_line() {
            break line;
        }
        assert!(
            Instant::now() < deadline,
            "no runtime line, diagnostic {:?}",
            snapshot.diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(
        line,
        format!(
            "{}, Not installed yet",
            root.join(".pixi/envs/default").display()
        )
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// True while the process is alive (signal 0 is a probe).
fn alive(pid: i32) -> bool {
    // SAFETY: kill with signal 0 only checks that the pid exists.
    unsafe { libc::kill(pid, 0) == 0 }
}

/// The console session of the Terminal tab under the scripted supervisor
/// (#100): the real worker attaches the login shell to the test's terminal,
/// Stop owned run leaves it alone, and Close sends the hangup, the
/// interrupt, the terminate and the kill in that order.
#[test]
fn console_session_survives_stop_owned_run_and_close_escalates_hangup_first() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::console::{Pty, Session};
    use rosm_workbench::state::{CONSOLE_SESSION_OPEN, ConsoleSession, StopPhase};
    let (root, startup) = escalation_fixture("finished");
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    let pty = Pty::open(80, 24).unwrap();
    let replica = pty.replica_path().to_owned();
    let mut session = Session::new(pty).unwrap();
    let output = session.take_output().unwrap();
    controller.send(Command::OpenConsole {
        replica: replica.clone(),
        output: output.clone(),
    });
    let state = wait_for_owned(&controller, |state| state.console == ConsoleSession::Live);
    let id = state.console_id.clone().expect("console record id");
    assert!(id.starts_with("console-"), "{id}");
    assert_eq!(
        state.owned.display(),
        "No owned run",
        "a console is not an owned run"
    );
    assert!(!state.is_busy());
    let evidence = root.join("runs").join(&id);
    let deadline = Instant::now() + Duration::from_secs(5);
    let shell_pid = loop {
        // The worker writes the file in place, so a read may see it empty.
        if let Ok(text) = fs::read_to_string(evidence.join("program.json"))
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
        {
            break value["pid"].as_i64().unwrap() as i32;
        }
        assert!(
            Instant::now() < deadline,
            "the launcher never attached a shell"
        );
        thread::sleep(Duration::from_millis(10));
    };
    assert!(alive(shell_pid));
    // The shell is on the test's terminal: typed input is answered.
    session.write(b"echo rosm2-$((20+22))\r");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !session
        .snapshot()
        .lines()
        .iter()
        .any(|l| l.trim_end().ends_with("rosm2-42"))
    {
        assert!(
            Instant::now() < deadline,
            "no shell output:\n{}\n{:?}",
            session.snapshot().text(),
            fs::read_to_string(evidence.join("launcher.stderr"))
        );
        thread::sleep(Duration::from_millis(20));
    }
    // The context is first on PATH in the login shell (#94): for zsh the
    // startup shim puts it back in front of what /etc/zprofile's
    // path_helper and the user's own profile prepended.
    if std::env::var("SHELL").is_ok_and(|shell| shell.ends_with("zsh")) {
        assert!(root.join("runs/zdotdir/.zlogin").is_file());
        // The shell compares, so the long path never wraps in the grid.
        session.write(
            format!(
                "[[ \"${{path[1]}}:${{path[2]}}:${{path[3]}}\" == \"{}:/usr/bin:/bin\" ]] && echo P=context-first || echo P=context-behind\r",
                root.join("prefix/bin").display()
            )
            .as_bytes(),
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        while !session
            .snapshot()
            .lines()
            .iter()
            .any(|l| l.trim_end() == "P=context-first")
        {
            assert!(
                Instant::now() < deadline,
                "the context is not first on PATH:\n{}",
                session.snapshot().text()
            );
            thread::sleep(Duration::from_millis(20));
        }
    }
    // A second open is refused while the session is live.
    controller.send(Command::OpenConsole { replica, output });
    wait_for_owned(&controller, |state| {
        state.diagnostic.as_deref() == Some(CONSOLE_SESSION_OPEN)
    });
    // Stop owned run runs the program's escalation and leaves the console.
    start_and_stop_program(&controller);
    for marker in ["advance-terminate", "advance-kill", "advance-finish"] {
        fs::write(root.join(marker), "").unwrap();
    }
    let state = wait_for_owned(&controller, |state| state.owned.display() == "run stopped");
    assert_eq!(state.console, ConsoleSession::Live);
    assert_eq!(state.console_id.as_deref(), Some(id.as_str()));
    assert!(alive(shell_pid), "Stop owned run reached the console shell");
    assert!(
        !fs::read_to_string(root.join("console-signals.log")).is_ok_and(|s| !s.is_empty()),
        "Stop owned run signalled the console"
    );
    // Close: hangup and interrupt at once, then the phases on the markers.
    controller.send(Command::CloseConsole);
    wait_for_owned(&controller, |state| {
        state.console == ConsoleSession::Closing(StopPhase::Graceful)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while fs::read_to_string(root.join("console-signals.log")).unwrap_or_default() != "HUP\nINT\n" {
        assert!(Instant::now() < deadline, "graceful signals not sent");
        thread::sleep(Duration::from_millis(10));
    }
    // The hangup ends the shell and the launcher records its status before
    // the chain's five second grace would send the terminate.
    let deadline = Instant::now() + Duration::from_secs(5);
    while !evidence.join("exit.json").is_file() {
        assert!(
            Instant::now() < deadline,
            "the hangup did not end the shell"
        );
        thread::sleep(Duration::from_millis(10));
    }
    fs::write(root.join("console-terminate"), "").unwrap();
    wait_for_owned(&controller, |state| {
        state.console == ConsoleSession::Closing(StopPhase::Terminate)
    });
    fs::write(root.join("console-kill"), "").unwrap();
    wait_for_owned(&controller, |state| {
        state.console == ConsoleSession::Closing(StopPhase::Kill)
    });
    fs::write(root.join("console-finish"), "").unwrap();
    let state = wait_for_owned(&controller, |state| {
        matches!(state.console, ConsoleSession::Exited { .. })
    });
    assert_eq!(
        fs::read_to_string(root.join("console-signals.log")).unwrap(),
        "HUP\nINT\nTERM\nKILL\n"
    );
    assert!(!alive(shell_pid), "the shell survived the close");
    // The hangup ended the shell: zsh exits with status 1 on a hangup,
    // bash with 129, neither cleanly, and the launcher recorded it.
    let ConsoleSession::Exited { exit: Some(exit) } = state.console else {
        panic!("{:?}", state.console);
    };
    assert_ne!(exit, 0);
    assert_eq!(
        state.console.display(),
        rosm_workbench::state::console_exit_status(Some(exit))
    );
    assert_eq!(state.console_id.as_deref(), Some(id.as_str()));
    assert!(
        state.runs.iter().any(|run| run["id"] == id.as_str()
            && run["kind"] == "console"
            && run["status"] == "stopped"
            && run["historical"] == true),
        "{:?}",
        state.runs
    );
    // A new session can follow an exited one.
    assert_eq!(
        state
            .console
            .clone()
            .apply(rosm_workbench::state::ConsoleInput::OpenRequested),
        Ok(ConsoleSession::Starting)
    );
    drop(session);
    drop(controller);
}

/// Without a selected runtime there is no context to export, so the open
/// is refused with one diagnostic.
#[test]
fn a_console_session_needs_a_selected_runtime() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use rosm_workbench::console::{Pty, Session};
    use rosm_workbench::state::{CONSOLE_NEEDS_RUNTIME, ConsoleSession};
    let controller = Controller::start(Startup::default());
    let pty = Pty::open(80, 24).unwrap();
    let replica = pty.replica_path().to_owned();
    let mut session = Session::new(pty).unwrap();
    controller.send(Command::OpenConsole {
        replica,
        output: session.take_output().unwrap(),
    });
    let state = wait_for_owned(&controller, |state| {
        state.diagnostic.as_deref() == Some(CONSOLE_NEEDS_RUNTIME)
    });
    assert_eq!(state.console, ConsoleSession::Absent);
    assert_eq!(state.console_id, None);
}

/// A console session is recorded (#101, ADR 0004): the raw output and its
/// index land in the record while the session runs, the live record refuses
/// deletion, the record closes with the shell's exit status and no command
/// metadata when the shell exits on its own, and it can be deleted once it
/// is historical and compressed.
#[test]
fn a_console_session_is_recorded_and_its_record_is_deleted_only_after_it_ends() {
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::console::{
        CONSOLE_INDEX_FILE, CONSOLE_LOG_FILE, IndexEntry, Pty, Session, strip_escapes,
    };
    use rosm_workbench::run_record::{self, LIVE_RUN_CANNOT_BE_DELETED};
    use rosm_workbench::state::ConsoleSession;
    use serde_json::json;
    let (root, startup) = escalation_fixture("finished");
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    let pty = Pty::open(80, 24).unwrap();
    let replica = pty.replica_path().to_owned();
    let mut session = Session::new(pty).unwrap();
    let output = session
        .take_output()
        .expect("a new session gives its output once");
    assert!(session.take_output().is_none());
    controller.send(Command::OpenConsole { replica, output });
    let state = wait_for_owned(&controller, |state| state.console == ConsoleSession::Live);
    let id = state.console_id.clone().expect("console record id");
    let evidence = root.join("runs").join(&id);
    session.write(b"echo rosm2-$((40+2))\r");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !session
        .snapshot()
        .lines()
        .iter()
        .any(|l| l.trim_end().ends_with("rosm2-42"))
    {
        assert!(Instant::now() < deadline, "no shell output");
        thread::sleep(Duration::from_millis(20));
    }
    // The live record refuses deletion.
    controller.send(Command::DeleteRecord(id.clone()));
    wait_for_owned(&controller, |state| {
        state.delete_failure == Some((id.clone(), LIVE_RUN_CANNOT_BE_DELETED.into()))
    });
    assert!(evidence.is_dir());
    // The output bytes reach the record while the session runs.
    let deadline = Instant::now() + Duration::from_secs(5);
    let log = loop {
        let log = fs::read(evidence.join(CONSOLE_LOG_FILE)).unwrap_or_default();
        if strip_escapes(&log).contains("rosm2-42") {
            break log;
        }
        assert!(
            Instant::now() < deadline,
            "the output never reached the record"
        );
        thread::sleep(Duration::from_millis(20));
    };
    // The index covers the log: contiguous entries from offset zero, in
    // sequence, with a monotonic time each.
    let entries: Vec<IndexEntry> = fs::read_to_string(evidence.join(CONSOLE_INDEX_FILE))
        .unwrap()
        .lines()
        .map(|line| IndexEntry::parse(line).unwrap())
        .collect();
    assert!(!entries.is_empty());
    let mut offset = 0;
    for (i, entry) in entries.iter().enumerate() {
        assert_eq!(entry.sequence, i as u64);
        assert_eq!(entry.offset, offset);
        assert!(entry.length > 0);
        assert!(entry.monotonic_ns > 0);
        offset += entry.length;
    }
    assert!(offset <= log.len() as u64, "{offset} > {}", log.len());
    // The shell exits on its own with a status; the launcher records it,
    // the chain is stopped and the markers let the scripted phases pass.
    session.write(b"exit 3\r");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !evidence.join("exit.json").is_file() {
        assert!(Instant::now() < deadline, "the shell did not exit");
        thread::sleep(Duration::from_millis(10));
    }
    for marker in ["console-terminate", "console-kill", "console-finish"] {
        fs::write(root.join(marker), "").unwrap();
    }
    let state = wait_for_owned(&controller, |state| {
        state.console == ConsoleSession::Exited { exit: Some(3) }
    });
    assert_eq!(state.console.display(), "Shell exited with status 3");
    let record = state
        .runs
        .iter()
        .find(|run| run["id"] == id.as_str())
        .unwrap_or_else(|| panic!("{:?}", state.runs))
        .clone();
    assert_eq!(record["kind"], "console");
    assert_eq!(record["status"], "exited 3");
    assert_eq!(record["historical"], true);
    assert!(record.get("command").is_none(), "{record}");
    assert_eq!(record["output"], json!(evidence.join(CONSOLE_LOG_FILE)));
    assert_eq!(record["index"], json!(evidence.join(CONSOLE_INDEX_FILE)));
    assert_eq!(
        record["context_record"],
        json!(evidence.join("operation.json"))
    );
    assert_eq!(
        run_record::run_row(&record),
        format!(
            "{id}, console, exited 3, {}",
            run_record::size_label(&record)
        )
    );
    assert!(run_record::public_arguments(&record).is_empty());
    let on_disk: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(evidence.join("workbench-run.json")).unwrap())
            .unwrap();
    assert_eq!(on_disk["status"], "exited 3");
    assert!(on_disk.get("command").is_none(), "{on_disk}");
    // The record is compressed once like every record: the log and its
    // index are read back through the record reader, escapes stripped for
    // the preview.
    wait_for_owned(&controller, |state| {
        state
            .runs
            .iter()
            .any(|run| run["id"] == id.as_str() && run["compression"]["state"] == "complete")
    });
    assert!(evidence.join("console.log.zst").is_file());
    assert!(!evidence.join(CONSOLE_LOG_FILE).exists());
    let text = run_record::read_text(&evidence.join(CONSOLE_LOG_FILE)).unwrap();
    assert!(strip_escapes(text.as_bytes()).contains("rosm2-42"));
    assert!(
        run_record::read_text(&evidence.join(CONSOLE_INDEX_FILE))
            .unwrap()
            .lines()
            .all(|line| IndexEntry::parse(line).is_some())
    );
    controller.send(Command::History(id.clone()));
    let state = wait_for_owned(&controller, |state| {
        state
            .historical_output
            .as_ref()
            .is_some_and(|(selected, _)| selected == &id)
    });
    let (_, preview) = state.historical_output.clone().unwrap();
    assert!(preview.starts_with("console.log"), "{preview}");
    assert!(preview.contains("rosm2-42"), "{preview}");
    assert!(!preview.contains('\u{1b}'), "{preview}");
    assert!(!preview.contains('\r'), "{preview}");
    // Historical and compressed: the delete goes through.
    controller.send(Command::DeleteRecord(id.clone()));
    wait_for_owned(&controller, |state| {
        state.runs.iter().all(|run| run["id"] != id.as_str()) && state.delete_failure.is_none()
    });
    assert!(!evidence.exists());
    drop(session);
    drop(controller);
}

// The install operation (#121): `pixi install` as an owned operation with a
// record of kind `install`, proven with the scripted supervisor standing in
// for pixi.
mod install_operation {
    use super::{escalation_fixture, wait_for_owned};
    use rosm_workbench::backend::{Command, Controller};
    use rosm_workbench::run_record::run_row;
    use rosm_workbench::state::{OWNED_OPERATION_ACTIVE, View};
    use std::fs;

    const RUNTIME_CHANGED: &str = "Runtime changed; connect graph explicitly";

    #[test]
    fn an_install_runs_in_the_manifest_folder_and_leaves_a_record_of_kind_install() {
        let (root, startup) = escalation_fixture("finished");
        let controller = Controller::start(startup);
        wait_for_owned(&controller, |state| state.preview.is_some());
        fs::write(root.join("install-finish"), "").unwrap();
        controller.send(Command::Install);
        wait_for_owned(&controller, |state| {
            state.owned.display() == "install exited 0"
        });
        // Commands are handled in order: once the view changed, the end of
        // the install, banner or not, has been handled in full.
        controller.send(Command::View(View::Runs));
        let state = wait_for_owned(&controller, |state| state.view == View::Runs);
        let run = &state.runs[0];
        let row = run_row(run);
        assert!(row.starts_with("install-"), "{row}");
        assert!(row.contains(", exited 0, "), "{row}");
        assert!(!row.ends_with("size unknown"), "{row}");
        let folder = root.join("runs").join(run["id"].as_str().unwrap());
        let record: serde_json::Value =
            serde_json::from_slice(&fs::read(folder.join("workbench-run.json")).unwrap()).unwrap();
        assert_eq!(record["kind"], "install");
        assert_eq!(record["status"], "exited 0");
        assert_eq!(record["command"]["cwd"], root.to_string_lossy().as_ref());
        assert_eq!(
            record["command"]["executable"],
            root.join("pixi").to_string_lossy().as_ref()
        );
        assert_eq!(record["command"]["args"][0], "install");
        assert_eq!(
            record["manifest"],
            root.join("pixi.toml").to_string_lossy().as_ref()
        );
        assert_eq!(run["manifest"], record["manifest"]);
        assert!(
            folder.join("stdout.log").is_file() || folder.join("stdout.log.zst").is_file(),
            "the record holds the pixi output"
        );
        assert!(
            state
                .log
                .iter()
                .any(|line| line.text == format!("Install evidence: {}", folder.display())),
            "{:?}",
            state.log
        );
        assert_ne!(state.diagnostic.as_deref(), Some(RUNTIME_CHANGED));
        assert!(
            state.preview.is_some(),
            "an unchanged lock keeps the prepared workspace"
        );
    }

    #[test]
    fn an_install_with_no_prefix_yet_runs_with_no_context_and_prepares_the_workspace() {
        // The first install (#140): the selection names a prefix that does
        // not exist, so nothing is prepared, and Install still runs pixi.
        // The fake pixi moves the solved prefix into place (#141).
        let (root, startup) = escalation_fixture("install-creates-prefix");
        fs::rename(root.join("prefix"), root.join("prefix-solved")).unwrap();
        let controller = Controller::start(startup);
        let state = wait_for_owned(&controller, |state| state.install_button().is_some());
        assert!(state.preview.is_none(), "nothing is prepared");
        assert_eq!(
            state.runtime_line(),
            Some(format!(
                "{}, Not installed yet",
                root.join("prefix").display()
            ))
        );
        let button = state.install_button().unwrap();
        assert_eq!(button.label, "Install packages");
        assert!(button.enabled);
        fs::write(root.join("install-finish"), "").unwrap();
        controller.send(Command::Install);
        // After the install the window prepares the workspace by itself: the
        // runtime line names the lock, the Packages view lists the packages
        // and Build is available (#141).
        let state = wait_for_owned(&controller, |state| {
            state.owned.display() == "install exited 0" && state.preview.is_some()
        });
        assert_eq!(
            state.runtime_line(),
            Some(format!("{}, runtime.lock", root.join("prefix").display()))
        );
        assert_eq!(
            state.workspace.as_ref().unwrap()["packages"][0]["name"],
            "fixture"
        );
        controller.send(Command::View(View::Runs));
        let state = wait_for_owned(&controller, |state| state.view == View::Runs);
        // The Run output tab shows pixi's own output.
        let manifest = root.join("pixi.toml");
        assert!(
            state.log.iter().any(|line| line.text
                == format!(
                    "[pixi] solved install --manifest-path {}",
                    manifest.display()
                )),
            "{:?}",
            state.log
        );
        let run = &state.runs[0];
        let folder = root.join("runs").join(run["id"].as_str().unwrap());
        let record: serde_json::Value =
            serde_json::from_slice(&fs::read(folder.join("workbench-run.json")).unwrap()).unwrap();
        assert_eq!(record["kind"], "install");
        assert_eq!(record["status"], "exited 0");
        assert_eq!(record["manifest"], manifest.to_string_lossy().as_ref());
        assert_eq!(record["identity"]["context_id"], "no context");
        drop(controller);
    }

    #[test]
    fn a_changed_lock_after_a_successful_install_shows_the_runtime_changed_banner() {
        let (root, startup) = escalation_fixture("install-changes-lock");
        let controller = Controller::start(startup);
        wait_for_owned(&controller, |state| state.preview.is_some());
        fs::write(root.join("install-finish"), "").unwrap();
        controller.send(Command::Install);
        let state = wait_for_owned(&controller, |state| {
            state.diagnostic.as_deref() == Some(RUNTIME_CHANGED)
        });
        assert_eq!(state.owned.display(), "install exited 0");
        assert!(state.context.is_none());
        assert!(
            state.preview.is_some(),
            "the workspace is prepared again on the new lock"
        );
    }

    #[test]
    fn an_install_is_refused_while_an_owned_operation_is_live() {
        let (root, startup) = escalation_fixture("finished");
        let controller = Controller::start(startup);
        wait_for_owned(&controller, |state| state.preview.is_some());
        controller.send(Command::Install);
        wait_for_owned(&controller, |state| {
            state.owned.display() == "Installing packages…"
        });
        controller.send(Command::Install);
        wait_for_owned(&controller, |state| {
            state.diagnostic.as_deref() == Some(OWNED_OPERATION_ACTIVE)
        });
        controller.send(Command::Build);
        wait_for_owned(&controller, |state| {
            state.diagnostic.as_deref() == Some(OWNED_OPERATION_ACTIVE)
        });
        fs::write(root.join("install-finish"), "").unwrap();
        wait_for_owned(&controller, |state| {
            state.owned.display() == "install exited 0"
        });
    }

    #[test]
    fn the_packages_header_shows_the_runtime_line_and_the_button_follows_pixi_and_the_manifest() {
        let (root, startup) = escalation_fixture("finished");
        let controller = Controller::start(startup);
        let state = wait_for_owned(&controller, |state| state.preview.is_some());
        assert_eq!(
            state.runtime_line().as_deref(),
            Some(format!("{}, runtime.lock", root.join("prefix").display()).as_str())
        );
        let button = state
            .install_button()
            .expect("a manifest beside the selection");
        assert_eq!(button.label, "Install packages");
        assert!(button.enabled);

        let (root, mut startup) = escalation_fixture("finished");
        startup.pixi = Some(root.join("missing-pixi"));
        let controller = Controller::start(startup);
        let state = wait_for_owned(&controller, |state| state.preview.is_some());
        let button = state
            .install_button()
            .expect("a manifest beside the selection");
        assert_eq!(button.label, "Install packages, pixi not found on the path");
        assert!(!button.enabled);

        let (root, startup) = escalation_fixture("finished");
        fs::remove_file(root.join("pixi.toml")).unwrap();
        let controller = Controller::start(startup);
        let state = wait_for_owned(&controller, |state| state.preview.is_some());
        assert!(state.runtime_line().is_some());
        assert_eq!(state.install_button(), None);
    }

    #[test]
    fn an_absent_pixi_or_manifest_refuses_the_install_with_its_diagnostic() {
        let (root, mut startup) = escalation_fixture("finished");
        startup.pixi = Some(root.join("missing-pixi"));
        let controller = Controller::start(startup);
        wait_for_owned(&controller, |state| state.preview.is_some());
        controller.send(Command::Install);
        let state = wait_for_owned(&controller, |state| {
            state.diagnostic.as_deref() == Some("pixi not found on the path")
        });
        assert_eq!(state.owned.display(), "No owned run");
        assert!(state.runs.is_empty());

        let (root, startup) = escalation_fixture("finished");
        fs::remove_file(root.join("pixi.toml")).unwrap();
        let controller = Controller::start(startup);
        wait_for_owned(&controller, |state| state.preview.is_some());
        controller.send(Command::Install);
        wait_for_owned(&controller, |state| {
            state.diagnostic.as_deref() == Some("No pixi.toml beside the selected runtime")
        });
    }
}

/// Typing sends the field text once per keystroke. Every keystroke reaches
/// the backend, and the argument rows follow the last one at once, so a row
/// never shows part of an argument the field holds in full (#106).
#[test]
fn typed_arguments_reach_the_rows_without_lag_or_loss() {
    use rosm_workbench::backend::{Command, Controller};
    let (root, startup) = arguments_fixture();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait_for_owned(&controller, |state| !state.is_busy() && state.build_ready);
    let text = "--ros-args -p use_sim_time:=true";
    for end in 1..=text.len() {
        controller.send(Command::SetArguments(text[..end].into()));
        thread::sleep(Duration::from_millis(1));
    }
    let typed = Instant::now();
    let state = wait_for_owned(&controller, |state| {
        state.arguments.rows().last().map(String::as_str) == Some("3: use_sim_time:=true")
    });
    assert!(
        typed.elapsed() < Duration::from_millis(100),
        "the rows lagged the field by {:?}",
        typed.elapsed()
    );
    assert_eq!(
        state.arguments.rows(),
        ["1: --ros-args", "2: -p", "3: use_sim_time:=true"]
    );
    assert_eq!(state.diagnostic, None);
    fs::remove_dir_all(root).unwrap();
}

/// The inspector's command preview (#149) is the executable and the
/// argument vector the supervisor receives when Start runs the program.
#[test]
fn the_command_preview_is_the_vector_the_backend_runs() {
    use rosm_workbench::backend::{Command, Controller};
    let (root, startup) = arguments_fixture();
    let controller = Controller::start(startup);
    wait_for_owned(&controller, |state| {
        state.preview.is_some() && state.entrypoint.is_some()
    });
    controller.send(Command::Build);
    let state = wait_for_owned(&controller, |state| {
        !state.is_busy() && state.build_ready && state.program_command().is_some()
    });
    let preview = state.program_command().unwrap();
    controller.send(Command::Start);
    wait_for_owned(&controller, |state| state.owned.display() == "run exited 0");
    let received: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("received-command.json")).unwrap())
            .unwrap();
    let ran: Vec<String> = std::iter::once(&received["executable"])
        .chain(received["args"].as_array().unwrap())
        .map(|a| a.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(preview, ran);
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// A live preview is sampled again after each message, so the selected
/// topic's rate keeps updating; a retained snapshot is taken once (#157).
#[test]
fn a_live_preview_is_sampled_again_and_a_retained_one_once() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(&script, r#"#!/usr/bin/python3
import sys,json,pathlib
root=pathlib.Path(__file__).parent
identity={'context_id':'fixture','context_generation':1,'run':{'id':'simulation','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): print(json.dumps({'stamp':stamp,'event':e}),flush=True)
def done(r,d): emit({'type':'completed','request_id':r['request_id'],'outcome':'success','detail':d})
pathlib.Path(sys.argv[-1]).mkdir()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','graph','sample'],'dependencies':{}}})
counts={}
for line in sys.stdin:
 r=json.loads(line)
 if r['type']=='stop': break
 if r['operation']=='observe':
  selection={'runtime_prefix':'/fixture','runtime_lock':'/fixture/lock','overlays':[],'domain':98,'discovery':{'range':'LOCALHOST','static_peers':[]},'cwd':'/fixture','context_generation':1,'run':None}
  done(r,{'identity':identity,'world':{'state':'running'},'scene_connection':{'identity':identity,'ros_selection':selection}})
 elif r['operation']=='graph': done(r,{'nodes':[],'topics':[]})
 elif r['operation']=='sample':
  topic=r['arguments']['topic']; counts[topic]=counts.get(topic,0)+1
  (root/('count'+topic.replace('/','-'))).write_text(str(counts[topic]))
  durability='transient_local' if topic=='/kept' else 'volatile'
  done(r,{'topic':topic,'type':r['arguments']['type'],'value':counts[topic],'preview_qos':{'durability':durability},
          'rate':{'hz':5.0,'clock':'wall','preview_hz':5.0}})
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let c = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(6);
    while c.snapshot().graph.is_none() {
        assert!(Instant::now() < deadline, "{:?}", c.snapshot().diagnostic);
        thread::sleep(Duration::from_millis(10));
    }
    let count = |topic: &str| -> u32 {
        fs::read_to_string(root.join(format!("count-{topic}")))
            .unwrap_or_default()
            .parse()
            .unwrap_or(0)
    };
    c.send(Command::Sample {
        name: "/live".into(),
        kind: "fixture/msg/Value".into(),
    });
    while count("live") < 3 {
        assert!(
            Instant::now() < deadline,
            "live preview not sampled again: {:?}",
            c.snapshot().diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    }
    c.send(Command::Sample {
        name: "/kept".into(),
        kind: "fixture/msg/Value".into(),
    });
    while c
        .snapshot()
        .sample
        .is_none_or(|sample| sample["topic"] != "/kept")
    {
        assert!(Instant::now() < deadline, "{:?}", c.snapshot().diagnostic);
        thread::sleep(Duration::from_millis(10));
    }
    let live = count("live");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(count("kept"), 1, "a retained snapshot was sampled again");
    assert_eq!(count("live"), live, "the previous selection kept sampling");
}

/// #155: a simulator backend that fails to open leaves its stderr in the
/// capture file; the window shows each line in the Simulation tab under the
/// simulation's run, and the capture file is left as the backend wrote it.
#[test]
fn a_backend_that_fails_to_open_shows_its_stderr_in_the_simulation_tab() {
    use rosm_workbench::backend::{Controller, Startup};
    use rosm_workbench::layout::OutputTab;
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(
        &script,
        r#"#!/usr/bin/python3
import sys,pathlib
coordinator=pathlib.Path(sys.argv[-1])
(coordinator/'harmonic').mkdir(parents=True)
# The last line has no newline: the backend died mid-write.
(coordinator/'harmonic'/'worker.stderr').write_bytes(b'[Err] render engine failed to initialize: no display\n[Msg] shutting down, 0 iterations')
sys.exit(1)
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let controller = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection.clone()),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let lines = loop {
        let state = controller.snapshot();
        let lines: Vec<(String, String, Option<String>)> = state
            .journal(OutputTab::Simulation, "")
            .into_iter()
            .map(|line| {
                (
                    line.severity.word().to_owned(),
                    line.text.clone(),
                    line.run.clone(),
                )
            })
            .collect();
        if lines.len() >= 2 {
            break lines;
        }
        assert!(
            Instant::now() < deadline,
            "{lines:?} / {:?}",
            state.diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    };
    let simulation = fs::read_dir(root.join("runs"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("simulation-")
        })
        .unwrap();
    let run = Some(
        simulation
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
    );
    assert_eq!(
        lines,
        [
            (
                "ERROR".into(),
                "[Err] render engine failed to initialize: no display".into(),
                run.clone()
            ),
            (
                "INFO".into(),
                "[Msg] shutting down, 0 iterations".into(),
                run
            ),
        ]
    );
    assert_eq!(
        fs::read(simulation.join("coordinator/harmonic/worker.stderr")).unwrap(),
        b"[Err] render engine failed to initialize: no display\n[Msg] shutting down, 0 iterations"
    );
    // #158: the window names ROSM-2 as the owner, with the backend's exit.
    let failures = controller.snapshot().failures();
    let case = failures
        .iter()
        .find(|case| case.title == "Simulation failed to open")
        .unwrap_or_else(|| panic!("{failures:?}"));
    assert_eq!(case.owner, "Owner: ROSM-2");
    assert!(
        case.evidence[0]
            .1
            .starts_with("backend exited, code 1, at wall ")
    );
    assert_eq!(case.verbatim.as_ref().unwrap().1.len(), 2);
    assert_eq!(
        case.actions[0],
        rosm_workbench::state::FailureAction::RetryOpen(selection.display().to_string()),
        "Retry open reopens the configuration the record names"
    );
    drop(controller);
}

/// #158: a real coordinator reports `invalidated` and `stopped` before its
/// process exits, so the world is already stopped when the exit is seen; the
/// window still names ROSM-2 as the owner of the failed open, with the exit.
#[test]
fn a_backend_that_reports_its_stop_before_it_exits_shows_a_failed_open() {
    use rosm_workbench::backend::{Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let script = root.join("supervisor");
    fs::write(
        &script,
        r#"#!/usr/bin/python3
import sys,json,pathlib
identity={'context_id':'protocol-fixture','context_generation':1,'run':{'id':'fixture','generation':1}}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
def emit(e): return json.dumps({'stamp':stamp,'event':e})+'\n'
coordinator=pathlib.Path(sys.argv[-1])
(coordinator/'harmonic').mkdir(parents=True)
(coordinator/'harmonic'/'worker.stderr').write_bytes(b'[Err] render engine failed to initialize: no display\n')
sys.stdout.write(emit({'type':'invalidated','identity':identity,'reason':'worker exited'})+emit({'type':'stopped','successful':False,'reason':'worker exited'}));sys.stdout.flush()
sys.exit(3)
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let selection = root.join("simulation.json");
    fs::write(&selection, "{}").unwrap();
    let controller = Controller::start(Startup {
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(selection),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let state = controller.snapshot();
        let failures = state.failures();
        if let Some(case) = failures
            .iter()
            .find(|case| case.title == "Simulation failed to open")
            && case.evidence[0].1.contains("code 3")
            && case
                .verbatim
                .as_ref()
                .is_some_and(|(_, lines)| !lines.is_empty())
        {
            assert_eq!(case.owner, "Owner: ROSM-2");
            break;
        }
        assert!(
            Instant::now() < deadline,
            "{failures:?} / {:?} / {:?}",
            state.world,
            state.diagnostic
        );
        thread::sleep(Duration::from_millis(10));
    }
    drop(controller);
}

/// The workbench document names the startup's `harmonic_native` and the
/// Open simulation refusals (#189, #191); `bridge_mappings` left the startup
/// (#191).
#[test]
fn the_workbench_document_names_the_harmonic_binary_and_the_open_simulation_refusals() {
    use rosm_workbench::backend::{
        BRIDGE_NATIVE_REQUIRED, HARMONIC_NATIVE_REQUIRED, SELECT_RUNTIME_FIRST,
    };
    let document = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md"),
    )
    .unwrap();
    assert!(document.contains(r#""harmonic_native": "/absolute/harmonic-native","#));
    assert!(!document.contains("bridge_mappings"));
    let section = document.split("## Native scene").nth(1).unwrap();
    for text in [
        SELECT_RUNTIME_FIRST,
        HARMONIC_NATIVE_REQUIRED,
        BRIDGE_NATIVE_REQUIRED,
    ] {
        assert!(section.contains(&format!("\"{text}\"")), "{text}");
    }
    assert!(section.contains("\"Bridge mappings refused: {reason}\""));
    // Open leaves the world paused; Stop owned run leaves it running (#193).
    assert!(section.contains("leaves the world paused with no program and no recording"));
    assert!(section.contains("leaves the world\nrunning"));
}

/// The mapping set moved into the configuration's `bridge` field (#191): a
/// startup that still names `bridge_mappings` is refused as unknown.
#[test]
fn a_startup_with_bridge_mappings_is_refused_as_an_unknown_field() {
    let error = serde_json::from_str::<rosm_workbench::backend::Startup>(
        r#"{"bridge_mappings":"/absolute/mappings.json"}"#,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("unknown field `bridge_mappings`"), "{error}");
}

/// A clock-only mapping set, valid for the bridge crate.
fn clock_bridge() -> serde_json::Value {
    serde_json::json!({"version":1,"mappings":[{"id":"clock","kind":"clock","gz_topic":"/world/lab/clock",
        "ros_topic":"/clock","frame_id":null,"entity":null,"qos":{"reliability":"best_effort","depth":16}}]})
}

/// Opens `configuration` with a startup whose supervisor is absent, and returns
/// the diagnostic of the refused open; no run record is written.
fn refused_open(
    root: &std::path::Path,
    configuration: &serde_json::Value,
    bridge_native: Option<PathBuf>,
) -> String {
    use rosm_workbench::backend::{Controller, Startup};
    let selection = root.join("simulation.json");
    fs::write(&selection, configuration.to_string()).unwrap();
    let controller = Controller::start(Startup {
        supervisor: Some(root.join("absent-supervisor")),
        evidence_root: Some(root.join("runs")),
        selection: Some(runtime(root)),
        harmonic_native: Some(root.join("harmonic-native")),
        bridge_native,
        start_simulation: Some(selection),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    // The inert runtime selection reports "Runtime changed" first; the open's
    // refusal replaces it.
    let diagnostic = loop {
        if let Some(diagnostic) = controller.snapshot().diagnostic
            && !diagnostic.starts_with("Runtime changed")
        {
            break diagnostic;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    };
    assert!(
        !root.join("runs").exists(),
        "no run record for a refused open"
    );
    drop(controller);
    diagnostic
}

#[test]
fn a_configuration_with_a_bridge_and_no_bridge_native_is_refused_naming_both() {
    let root = fixture();
    let mut configuration = serde_json::json!({"version":2,"world":"lab.sdf","scope_topics":["/clock"],"record_topics":[]});
    configuration["bridge"] = clock_bridge();
    assert_eq!(
        refused_open(&root, &configuration, None),
        "The configuration declares a bridge; set bridge_native in the startup configuration"
    );
}

/// The inline set passes through the bridge crate's validation at open, with
/// its refusal text.
#[test]
fn an_invalid_inline_bridge_mapping_set_is_refused_with_the_bridge_crate_s_text() {
    let root = fixture();
    let mut configuration = serde_json::json!({"version":2,"world":"lab.sdf","scope_topics":["/clock"],"record_topics":[]});
    configuration["bridge"] = serde_json::json!({"version":1,"mappings":[]});
    assert_eq!(
        refused_open(&root, &configuration, Some(root.join("bridge-native"))),
        format!(
            "Bridge mappings refused: unsupported mapping version or count (1..{})",
            rosm_bridge::MAX_MAPPINGS
        )
    );
    let mut invalid = clock_bridge();
    invalid["mappings"][0]["kind"] = serde_json::json!("point_cloud");
    configuration["bridge"] = invalid;
    assert!(
        refused_open(&root, &configuration, Some(root.join("bridge-native")))
            .starts_with("Bridge mappings refused: unknown variant `point_cloud`"),
    );
}

/// An inert runtime prefix the bridge resolves its ROS identity from, and a
/// repository with the Harmonic lock the session digests (#191).
fn bridge_fixture() -> (PathBuf, rosm_runtime::protocol::Identity) {
    use rosm_runtime::context::{Discovery, Selection, resolve};
    use rosm_runtime::protocol::RunIdentity;
    let root = fs::canonicalize(fixture()).unwrap();
    for path in [
        "prefix/bin",
        "prefix/conda-meta",
        "prefix/lib/python3.12/site-packages/rclpy",
        "assets/workers",
        "assets/scripts",
        "assets/runtime-inputs/harmonic",
    ] {
        fs::create_dir_all(root.join(path)).unwrap();
    }
    fs::write(
        root.join("prefix/bin/python"),
        "inert fixture, never executed",
    )
    .unwrap();
    fs::write(
        root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        "inert fixture, never loaded",
    )
    .unwrap();
    fs::write(root.join("prefix/pixi.lock"), "version: 7\n").unwrap();
    fs::write(
        root.join("assets/runtime-inputs/harmonic/pixi.lock"),
        "version: 7\n",
    )
    .unwrap();
    let identity = resolve(Selection {
        runtime_prefix: root.join("prefix"),
        runtime_lock: root.join("prefix/pixi.lock"),
        overlays: vec![],
        domain: 173,
        discovery: Discovery {
            range: "LOCALHOST".into(),
            static_peers: vec![],
        },
        cwd: root.clone(),
        context_generation: 1,
        run: Some(RunIdentity {
            id: "fixture".into(),
            generation: 1,
        }),
    })
    .unwrap()
    .identity;
    fs::write(
        root.join("identity.json"),
        serde_json::to_string(&identity).unwrap(),
    )
    .unwrap();
    (root, identity)
}
/// An opened configuration with `bridge` starts the bridge session with the
/// inline set: the written `bridge.json` the two adapters read holds it, and
/// the status reaches `connected` against the scripted adapters (#191).
#[test]
fn an_opened_configuration_with_a_bridge_starts_the_bridge_with_its_mappings() {
    use rosm_workbench::backend::{Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let (root, identity) = bridge_fixture();
    // The scripted supervisor plays the coordinator, whose scene connection
    // names the resolved identity and the runtime selection, and each bridge
    // adapter, which answers every exchange with no packets and confirms
    // its cleanup on stop.
    let script = root.join("supervisor");
    fs::write(&script,r#"#!/usr/bin/python3
import json,pathlib,sys
root=pathlib.Path(__file__).parent
def emit(stamp,event): print(json.dumps({'stamp':stamp,'event':event}),flush=True)
if sys.argv[1]=='run':
 launch=json.loads(pathlib.Path(sys.argv[2]).read_text());supervision=pathlib.Path(sys.argv[3]);supervision.mkdir()
 stamp={'identity':launch['identity'],'origin':'fixture','observed_ns':1,'simulation_ns':None}
 emit(stamp,{'type':'ready','hello':{'major':1,'minor':0,'role':launch['role'],'identity':launch['identity'],'operations':['exchange'],'dependencies':{}}})
 for line in sys.stdin:
  request=json.loads(line)
  if request['type']=='stop': break
  emit(stamp,{'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'packets':[]}})
 (supervision/'cleanup.json').write_text('{"complete":true}')
 emit(stamp,{'type':'stopped','successful':True,'reason':'owner stop'})
 sys.exit(0)
pathlib.Path(sys.argv[-1]).mkdir()
identity=json.loads((root/'identity.json').read_text())
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
emit(stamp,{'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['observe','graph'],'dependencies':{}}})
selection=json.loads((root/'runtime.json').read_text())
connection={'identity':identity,'ros_selection':selection,'harmonic_prefix':str(root/'prefix'),'partition':'fixture','world':'lab'}
for line in sys.stdin:
 request=json.loads(line)
 if request['type']=='stop': break
 detail={'nodes':[],'topics':[]} if request['operation']=='graph' else {'identity':identity,'world':{'state':'running'},'scene_connection':connection}
 emit(stamp,{'type':'completed','request_id':request['request_id'],'outcome':'success','detail':detail})
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let mut configuration = serde_json::json!({"version":2,"world":"lab.sdf","scope_topics":["/clock"],"record_topics":[]});
    configuration["bridge"] = clock_bridge();
    fs::write(root.join("simulation.json"), configuration.to_string()).unwrap();
    let controller = Controller::start(Startup {
        repository: Some(root.join("assets")),
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(root.join("simulation.json")),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        bridge_native: Some(root.join("bridge-native")),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(8);
    let snapshot = loop {
        let s = controller.snapshot();
        if s.bridge.as_ref().is_some_and(|b| b.state == "connected") {
            break s;
        }
        assert!(
            Instant::now() < deadline,
            "{:?} {:?}",
            s.diagnostic,
            s.bridge
        );
        thread::sleep(Duration::from_millis(10));
    };
    let written: serde_json::Value = serde_json::from_reader(
        fs::File::open(PathBuf::from(snapshot.bridge_evidence.unwrap()).join("bridge.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(written["config"]["mappings"], configuration["bridge"]);
    assert_eq!(
        written["config"]["native"],
        serde_json::json!(root.join("bridge-native"))
    );
    assert_eq!(snapshot.bridge.unwrap().identity, identity);
    drop(controller);
}

/// After Reset the bridge is stopped; Resume world brings it back for the
/// new generation, as Start does (#220): the session for generation 2
/// starts with the completion's identity in a second evidence folder, and
/// Start after a further Reset still starts generation 3's.
#[test]
fn resume_after_reset_restarts_the_bridge_for_the_new_generation_as_start_does() {
    use rosm_workbench::backend::{Command, Controller, Startup};
    use std::os::unix::fs::PermissionsExt;
    let (root, _) = bridge_fixture();
    // The coordinator opens paused, advances the generation on reset and
    // runs on resume or start; the bridge adapters answer every exchange
    // with no packets and confirm their cleanup on stop.
    let script = root.join("supervisor");
    fs::write(&script,r#"#!/usr/bin/python3
import json,pathlib,sys
root=pathlib.Path(__file__).parent
def emit(stamp,event): print(json.dumps({'stamp':stamp,'event':event}),flush=True)
if sys.argv[1]=='run':
 launch=json.loads(pathlib.Path(sys.argv[2]).read_text());supervision=pathlib.Path(sys.argv[3]);supervision.mkdir()
 stamp={'identity':launch['identity'],'origin':'fixture','observed_ns':1,'simulation_ns':None}
 emit(stamp,{'type':'ready','hello':{'major':1,'minor':0,'role':launch['role'],'identity':launch['identity'],'operations':['exchange'],'dependencies':{}}})
 for line in sys.stdin:
  request=json.loads(line)
  if request['type']=='stop': break
  emit(stamp,{'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'packets':[]}})
 (supervision/'cleanup.json').write_text('{"complete":true}')
 emit(stamp,{'type':'stopped','successful':True,'reason':'owner stop'})
 sys.exit(0)
pathlib.Path(sys.argv[-1]).mkdir()
identity=json.loads((root/'identity.json').read_text())
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
emit(stamp,{'type':'ready','hello':{'major':1,'minor':0,'role':'reset_coordinator','identity':identity,'operations':['observe','start','pause','resume','reset'],'dependencies':{}}})
selection=json.loads((root/'runtime.json').read_text())
connection={'identity':identity,'ros_selection':selection,'harmonic_prefix':str(root/'prefix'),'partition':'fixture','world':'lab'}
paused=True;ns=0
for line in sys.stdin:
 request=json.loads(line)
 if request['type']=='stop': break
 if request['type']=='program_stopped': continue
 operation=request['operation']
 if operation in ('start','resume'): paused=False;ns=1000
 if operation=='pause': paused=True
 if operation=='reset': identity['run']['generation']+=1;paused=True;ns=0
 world={'state':'paused' if paused else 'running','simulation_ns':ns,'last_clock_observed_ns':0}
 emit(stamp,{'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'identity':identity,'world':world,'programs_stopped':True,'recording':{'active':False},'scene_connection':connection}})
"#).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let mut configuration = serde_json::json!({"version":2,"world":"lab.sdf","scope_topics":["/clock"],"record_topics":[]});
    configuration["bridge"] = clock_bridge();
    fs::write(root.join("simulation.json"), configuration.to_string()).unwrap();
    let controller = Controller::start(Startup {
        repository: Some(root.join("assets")),
        supervisor: Some(script),
        evidence_root: Some(root.join("runs")),
        start_simulation: Some(root.join("simulation.json")),
        selection: Some(runtime(&root)),
        harmonic_native: Some(root.join("harmonic-native")),
        bridge_native: Some(root.join("bridge-native")),
        ..Default::default()
    });
    let connected = |generation: u64| {
        wait_for_owned(&controller, |state| {
            state.bridge.as_ref().is_some_and(|bridge| {
                bridge.state == "connected"
                    && bridge.identity.run.as_ref().map(|run| run.generation) == Some(generation)
            })
        })
        .bridge_evidence
        .unwrap()
    };
    let first = connected(1);
    assert!(PathBuf::from(&first).join("bridge.json").is_file());
    controller.send(Command::Reset);
    wait_for_owned(&controller, |state| {
        state.world == rosm_workbench::state::World::Paused
            && state
                .bridge
                .as_ref()
                .is_none_or(|bridge| bridge.state != "connected")
    });
    controller.send(Command::Resume);
    let second = connected(2);
    assert_ne!(second, first, "Resume after Reset starts a second session");
    assert!(PathBuf::from(&second).join("bridge.json").is_file());
    controller.send(Command::Reset);
    wait_for_owned(&controller, |state| {
        state.world == rosm_workbench::state::World::Paused
            && state
                .bridge
                .as_ref()
                .is_none_or(|bridge| bridge.state != "connected")
    });
    controller.send(Command::StartSimulation);
    let third = connected(3);
    assert_ne!(third, second, "Start after Reset still starts a session");
    drop(controller);
}
