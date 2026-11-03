//! The worker's /clock stamp reaches the owner (#260): an event relayed
//! through the supervisor and the guardian carries the `simulation_ns` the
//! worker stamped its message with, so the window's launch bar can follow it.
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

const WORKER: &str = r#"import json,sys,time
spec=json.loads(open(sys.argv[1]).read());identity=spec['identity'];started=time.monotonic_ns()
def emit(v): sys.stdout.write(json.dumps(v)+'\n');sys.stdout.flush()
def stamp(): return {'identity':identity,'origin':'fixture','observed_ns':time.monotonic_ns()-started,'simulation_ns':42_000_000_000}
emit({'type':'hello','major':1,'minor':0,'role':'fixture','identity':identity,'operations':['ping'],'dependencies':{'runtime_lock_sha256':'a'*64}})
for line in sys.stdin:
    m=json.loads(line)
    if m['type']=='request': emit({'type':'complete','request_id':m['request_id'],'stamp':stamp(),'outcome':'success','detail':{},'fatal':False})
"#;

#[test]
fn a_relayed_completion_carries_the_worker_s_simulation_time() {
    let root = std::env::temp_dir().join(format!(
        "rosm-clock-stamp-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("worker.py"), WORKER).unwrap();
    let identity =
        serde_json::json!({"context_id":"clock-fixture","context_generation":1,"run":null});
    let spec = serde_json::json!({
        "identity": identity, "role": "fixture", "required_operations": ["ping"],
        "executable": "/usr/bin/python3",
        "args": ["-I", "-B", root.join("worker.py"), root.join("launch.json")],
        "cwd": root, "environment": {"PATH": "/usr/bin:/bin"},
        "runtime_lock_sha256": "a".repeat(64), "closure": "infrastructure"
    });
    fs::write(root.join("launch.json"), spec.to_string()).unwrap();
    let mut supervisor = Command::new(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("run")
        .arg(root.join("launch.json"))
        .arg(root.join("supervision"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(fs::File::create(root.join("supervisor.stderr")).unwrap())
        .spawn()
        .unwrap();
    let mut input = supervisor.stdin.take().unwrap();
    let mut envelopes = BufReader::new(supervisor.stdout.take().unwrap()).lines();
    let mut next = || -> serde_json::Value {
        let line = envelopes.next().expect("owner channel ended").unwrap();
        serde_json::from_str(&line).unwrap()
    };
    while next()["event"]["type"] != "ready" {}
    writeln!(
        input,
        "{}",
        serde_json::json!({"type":"request","request_id":"1","identity":identity,"operation":"ping","arguments":{},"timeout_ms":2000})
    )
    .unwrap();
    input.flush().unwrap();
    let completed = loop {
        let envelope = next();
        if envelope["event"]["request_id"] == "1" && envelope["event"]["type"] == "completed" {
            break envelope;
        }
    };
    assert_eq!(
        completed["stamp"]["simulation_ns"], 42_000_000_000u64,
        "{completed}"
    );
    writeln!(input, "{{\"type\":\"stop\"}}").unwrap();
    drop(input);
    assert!(supervisor.wait().unwrap().success());
}
