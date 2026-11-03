//! A request that misses its deadline says the possible cause in words, its
//! budget, how long the owner waited, which request it was and where the
//! journal is (#258): the window's bridge banner shows this text.
use std::{fs, path::Path};

const WORKER: &str = r#"import json,sys,threading,time
spec=json.loads(open(sys.argv[1]).read());identity=spec['identity'];started=time.monotonic_ns();lock=threading.Lock()
def emit(v):
    with lock: sys.stdout.write(json.dumps(v)+'\n');sys.stdout.flush()
def stamp(): return {'identity':identity,'origin':'fixture','observed_ns':time.monotonic_ns()-started,'simulation_ns':None}
emit({'type':'hello','major':1,'minor':0,'role':'fixture','identity':identity,'operations':['exchange'],'dependencies':{'runtime_lock_sha256':'a'*64}})
def beat():
    while True: time.sleep(0.5);emit({'type':'heartbeat','stamp':stamp()})
threading.Thread(target=beat,daemon=True).start()
for line in sys.stdin:
    m=json.loads(line)
    if m['type']=='request' and not m['arguments'].get('hang'): emit({'type':'complete','request_id':m['request_id'],'stamp':stamp(),'outcome':'success','detail':{},'fatal':False})
"#;

#[test]
fn a_missed_deadline_names_the_request_its_budget_the_wait_and_the_journal() {
    let root = std::env::temp_dir().join(format!("rosm-worker-deadline-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("worker.py"), WORKER).unwrap();
    let spec = serde_json::from_value(serde_json::json!({
        "identity": {"context_id":"deadline-fixture","context_generation":1,"run":null},
        "role": "fixture", "required_operations": ["exchange"],
        "executable": "/usr/bin/python3",
        "args": ["-I", "-B", root.join("worker.py"), root.join("run/launch.json")],
        "cwd": root, "environment": {"PATH": "/usr/bin:/bin"},
        "runtime_lock_sha256": "a".repeat(64), "closure": "infrastructure"
    }))
    .unwrap();
    let supervisor = Path::new(env!("CARGO_BIN_EXE_rosm-supervisor"));
    let mut worker =
        rosm_runtime::worker::Worker::start(supervisor, spec, &root.join("run")).unwrap();
    // The first request has the 10 s start budget; the second the 2 s one.
    worker.request("exchange", serde_json::json!({})).unwrap();
    let error = worker
        .request("exchange", serde_json::json!({"hang": true}))
        .unwrap_err()
        .to_string();
    let _ = worker.stop();
    let _ = fs::remove_dir_all(&root);
    let journal = root.join("run/supervision/supervisor.jsonl");
    for expected in [
        "fixture exchange did not complete in its 2000 ms deadline (no answer after ",
        "The machine is possibly overloaded: stop other work or record fewer topics.",
        "observed completion deadline exceeded; state is unknown",
        "(request 2, journal ",
        journal.to_str().unwrap(),
    ] {
        assert!(
            error.contains(expected),
            "{expected:?} missing from {error}"
        );
    }
}
