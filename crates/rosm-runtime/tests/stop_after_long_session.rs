//! A stop after a long session ends as fast as a stop after a short one
//! (#219): nothing on the clean stop path may grow with the guardian's
//! journal, which a 35-minute bridge session grows to 170 MB.
use std::{
    fs::{self, OpenOptions},
    io::{BufWriter, Write},
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const WORKER: &str = r#"import json,sys,threading,time
spec=json.loads(open(sys.argv[1]).read());identity=spec['identity'];started=time.monotonic_ns();lock=threading.Lock()
def emit(v):
    with lock: sys.stdout.write(json.dumps(v)+'\n');sys.stdout.flush()
def stamp(): return {'identity':identity,'origin':'fixture','observed_ns':time.monotonic_ns()-started,'simulation_ns':None}
emit({'type':'hello','major':1,'minor':0,'role':'fixture','identity':identity,'operations':['exchange'],'dependencies':{'runtime_lock_sha256':'a'*64}})
def beat():
    while True: time.sleep(1);emit({'type':'heartbeat','stamp':stamp()})
threading.Thread(target=beat,daemon=True).start()
for line in sys.stdin:
    m=json.loads(line)
    if m['type']=='request': emit({'type':'complete','request_id':m['request_id'],'stamp':stamp(),'outcome':'success','detail':m['arguments'],'fatal':False})
"#;

/// The journal written for the stop, in MB: the unfixed reaper's scan cost
/// 37 ms per MB on this Mac (170 MB, 6.49 s; 40 MB, 1.48 s against the 1 s
/// bound), and the fixed stop takes about 130 ms at this size.
const JOURNAL_MB: usize = 40;

/// Removes the temporary root on any exit, a panic included. The reaper
/// still writes its last records after the stop returns, so a removal that
/// races it is retried.
struct TempRoot(std::path::PathBuf);
impl Drop for TempRoot {
    fn drop(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while let Err(e) = fs::remove_dir_all(&self.0) {
            if Instant::now() > deadline {
                eprintln!("{} not removed: {e}", self.0.display());
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Wall-clock and /usr/bin/python3, like the other supervision tests. The
/// chain itself journals under 4 MB a second, so a session's journal is
/// written directly: completed-exchange records of the shape the 35-minute
/// session that first showed the fault left (170 MB), appended while the
/// worker is idle (the guardian records nothing for a heartbeat).
#[test]
fn a_stop_after_a_long_session_records_the_worker_s_termination_within_a_second() {
    let root = std::env::temp_dir().join(format!(
        "rosm-long-session-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    let guard = TempRoot(fs::canonicalize(root).unwrap());
    let root = &guard.0;
    fs::write(root.join("worker.py"), WORKER).unwrap();
    let identity =
        serde_json::json!({"context_id":"long-session-fixture","context_generation":1,"run":null});
    let spec = serde_json::from_value(serde_json::json!({
        "identity": identity, "role": "fixture", "required_operations": ["exchange"],
        "executable": "/usr/bin/python3",
        "args": ["-I", "-B", root.join("worker.py"), root.join("run/launch.json")],
        "cwd": root, "environment": {"PATH": "/usr/bin:/bin"},
        "runtime_lock_sha256": "a".repeat(64), "closure": "infrastructure"
    }))
    .unwrap();
    let supervisor = Path::new(env!("CARGO_BIN_EXE_rosm-supervisor"));
    let mut worker =
        rosm_runtime::worker::Worker::start(supervisor, spec, &root.join("run")).unwrap();
    let counters: serde_json::Map<_, _> = ["clock", "odom", "tf", "scan", "joint_state", "pose", "cmd_vel"]
        .iter()
        .map(|kind| (kind.to_string(), serde_json::json!({"received":1,"published":2,"dropped":0,"pending":0,"capacity":4,"reliability":"best_effort"})))
        .collect();
    let detail = serde_json::json!({"packets":[],"counters":counters,"state":"connected"});
    let streamed = Instant::now();
    let mut exchanges = 0;
    while streamed.elapsed() < Duration::from_secs(1) {
        worker.request("exchange", detail.clone()).unwrap();
        exchanges += 1;
    }
    let journal_path = root.join("run/supervision/guardian.jsonl");
    let record = format!(
        "{}\n",
        serde_json::json!({"elapsed_ns":1,"monotonic_ns":1,"kind":"event","value":{
            "stamp":{"identity":identity,"origin":"guardian","observed_ns":1,"simulation_ns":null},
            "event":{"type":"completed","request_id":"0","outcome":"success","detail":detail,"fatal":false}}})
    );
    let mut journal = BufWriter::new(OpenOptions::new().append(true).open(&journal_path).unwrap());
    for _ in 0..JOURNAL_MB * 1_000_000 / record.len() {
        journal.write_all(record.as_bytes()).unwrap();
    }
    // Flushed to disk before the stop is timed: the reaper ends with a full
    // fsync of its own journal, which would otherwise wait on these pages.
    journal.flush().unwrap();
    journal.into_inner().unwrap().sync_all().unwrap();
    let stopping = Instant::now();
    let stopped = worker.stop();
    let stop = stopping.elapsed();
    println!("stop {stop:?} after {exchanges} exchanges and a {JOURNAL_MB} MB journal");
    let recorded = fs::read_to_string(&journal_path)
        .unwrap()
        .contains("\"kind\":\"worker_termination\"");
    stopped.unwrap();
    assert!(recorded, "the guardian records the worker's termination");
    assert!(
        stop < Duration::from_secs(1),
        "stop took {stop:?} after {exchanges} exchanges and a {JOURNAL_MB} MB journal"
    );
}
