//! Adversarial protocol peers exercise public ownership boundaries, not ROS data.
use rosm_workbench::client::Client;
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
fn fixture() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "rosm-lifecycle-{}",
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
    fs::remove_dir_all(root).unwrap();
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
        if !s.runs.is_empty() && !s.owned_active {
            break s;
        }
        assert!(Instant::now() < deadline, "{:?}", s.diagnostic);
        thread::sleep(Duration::from_millis(20));
    };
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
    drop(c);
    fs::remove_dir_all(root).unwrap();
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
output=pathlib.Path(sys.argv[3]);output.mkdir();os.mkfifo(output/'presentation.json')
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
    fs::remove_dir_all(root).unwrap();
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
        if state.world_state == "Invalidated" {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "late success replaced invalidation: {}",
            state.world_state
        );
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(100));
    let state = controller.snapshot();
    assert_eq!(state.world_state, "Invalidated");
    assert!(state.scene.is_none() && state.scene_identity.is_none() && state.context.is_none());
    assert!(
        state.runs.is_empty(),
        "invalidated observation became live history"
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}
