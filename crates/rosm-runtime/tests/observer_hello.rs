//! The coordinator's observer wait and the supervisor's Hello budget agree
//! (#302): the supervisor's 12 s budget governs a slow observer's Hello, and
//! the coordinator's wait adds only the context resolution before the spawn.
use rosm_runtime::{
    protocol::STARTUP_BUDGET,
    reset::{CONTEXT_RESOLUTION, OBSERVER_READY},
};
use std::{fs, path::Path, time::Instant};

const OBSERVER: &str = r#"import json,sys,threading,time
spec=json.loads(open(sys.argv[1]).read());identity=spec['identity'];started=time.monotonic_ns()
time.sleep(5)
def emit(v): sys.stdout.write(json.dumps(v)+'\n');sys.stdout.flush()
emit({'type':'hello','major':1,'minor':0,'role':'ros_observer','identity':identity,'operations':['graph'],'dependencies':{'runtime_lock_sha256':'a'*64}})
def beat():
    while True: time.sleep(0.5);emit({'type':'heartbeat','stamp':{'identity':identity,'origin':'fixture','observed_ns':time.monotonic_ns()-started,'simulation_ns':None}})
threading.Thread(target=beat,daemon=True).start()
for line in sys.stdin: pass
"#;

#[test]
fn the_coordinator_waits_longer_than_the_observer_s_hello_budget_after_resolution() {
    assert!(OBSERVER_READY > CONTEXT_RESOLUTION + STARTUP_BUDGET);
}

#[test]
fn a_slow_observer_hello_inside_the_startup_budget_is_ready() {
    let root = std::env::temp_dir().join(format!("rosm-observer-hello-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("observer.py"), OBSERVER).unwrap();
    let spec = serde_json::from_value(serde_json::json!({
        "identity": {"context_id":"hello-fixture","context_generation":1,"run":null},
        "role": "ros_observer", "required_operations": ["graph"],
        "executable": "/usr/bin/python3",
        "args": ["-I", "-B", root.join("observer.py"), root.join("run/launch.json")],
        "cwd": root, "environment": {"PATH": "/usr/bin:/bin"},
        "runtime_lock_sha256": "a".repeat(64), "closure": "infrastructure"
    }))
    .unwrap();
    let supervisor = Path::new(env!("CARGO_BIN_EXE_rosm-supervisor"));
    let started = Instant::now();
    // Hello after 5 s: past the 3 s heartbeat limit, inside the 12 s budget.
    let worker = rosm_runtime::worker::Worker::start(supervisor, spec, &root.join("run"));
    let elapsed = started.elapsed();
    let mut worker = worker.unwrap();
    assert!(elapsed.as_secs() >= 5, "{elapsed:?}");
    let _ = worker.stop();
    let _ = fs::remove_dir_all(&root);
}
