//! Adversarial protocol peers exercise public ownership boundaries, not ROS data.
use rosm_workbench::client::Client;
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
fn fixture() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "rosm-lifecycle-{}-{}",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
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
pathlib.Path(sys.argv[3]).mkdir()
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
output=pathlib.Path(sys.argv[3]);output.mkdir();os.mkfifo(output.parent/'presentation.json')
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
pathlib.Path(sys.argv[3]).mkdir()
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
pathlib.Path(sys.argv[3]).mkdir()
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
    fs::write(&script,"#!/usr/bin/python3\nimport sys,pathlib\npathlib.Path(sys.argv[3]).mkdir()\nfor line in sys.stdin: pass\n").unwrap();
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
pathlib.Path(sys.argv[3]).mkdir()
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
pathlib.Path(sys.argv[3]).mkdir()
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
pathlib.Path(sys.argv[3]).mkdir()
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
    assert!(controller.snapshot().is_busy());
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
pathlib.Path(sys.argv[3]).mkdir()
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
    assert_eq!(state.diagnostic.as_deref(), Some(reason));
    assert!(
        state
            .log
            .iter()
            .any(|line| line == &format!("reset failed: {reason}")),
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
