//! The supervision chain relays a request without a timer in the way (#218):
//! owner → supervisor → guardian → worker and back answers in a few
//! milliseconds when the worker answers at once, so the bridge exchange and
//! the scene's frames are not paced by the relay's periodic checks.
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const WORKER: &str = r#"import json,sys,threading,time
spec=json.loads(open(sys.argv[1]).read());identity=spec['identity'];started=time.monotonic_ns();lock=threading.Lock()
def emit(v):
    with lock: sys.stdout.write(json.dumps(v)+'\n');sys.stdout.flush()
def stamp(): return {'identity':identity,'origin':'fixture','observed_ns':time.monotonic_ns()-started,'simulation_ns':None}
emit({'type':'hello','major':1,'minor':0,'role':'fixture','identity':identity,'operations':['ping'],'dependencies':{'runtime_lock_sha256':'a'*64}})
def beat():
    while True: time.sleep(1);emit({'type':'heartbeat','stamp':stamp()})
threading.Thread(target=beat,daemon=True).start()
for line in sys.stdin:
    m=json.loads(line)
    if m['type']=='request': emit({'type':'complete','request_id':m['request_id'],'stamp':stamp(),'outcome':'success','detail':{},'fatal':False})
"#;

/// Wall-clock and /usr/bin/python3: `cargo test --locked -p rosm-runtime --test relay_latency -- --ignored`.
#[test]
#[ignore]
fn a_request_through_the_chain_answers_in_a_few_milliseconds_when_the_worker_answers_at_once() {
    let root = std::env::temp_dir().join(format!(
        "rosm-relay-latency-{}-{}",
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
        serde_json::json!({"context_id":"relay-fixture","context_generation":1,"run":null});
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
    let mut events = BufReader::new(supervisor.stdout.take().unwrap()).lines();
    let mut next = || -> serde_json::Value {
        let line = events.next().expect("owner channel ended").unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()["event"].take()
    };
    while next()["type"] != "ready" {}
    let mut trips = Vec::new();
    for id in 1..=60 {
        let rid = id.to_string();
        let started = Instant::now();
        writeln!(
            input,
            "{}",
            serde_json::json!({"type":"request","request_id":rid,"identity":identity,"operation":"ping","arguments":{},"timeout_ms":2000})
        )
        .unwrap();
        input.flush().unwrap();
        loop {
            let event = next();
            if event["request_id"] == rid.as_str() {
                assert_eq!(event["type"], "completed", "{event}");
                assert_eq!(event["outcome"], "success", "{event}");
                break;
            }
        }
        trips.push(started.elapsed());
    }
    writeln!(input, "{{\"type\":\"stop\"}}").unwrap();
    drop(input);
    assert!(supervisor.wait().unwrap().success());
    trips.sort();
    let median = trips[trips.len() / 2];
    // Four 5 ms sleep polls (down and up through two relays) cost ~20 ms;
    // a relay that wakes on the message answers in a few milliseconds.
    assert!(
        median < Duration::from_millis(10),
        "median round trip {median:?}; all: {trips:?}"
    );
}
