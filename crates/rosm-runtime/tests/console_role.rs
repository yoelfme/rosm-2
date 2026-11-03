//! The real supervisor chain stops a console-role launcher with a hangup
//! first, then the interrupt, terminate and kill steps every role gets, on
//! the existing timings (#100, ADR 0004).
use rosm_runtime::supervision::{CONSOLE_ROLE, graceful_signals};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[test]
fn the_console_role_hangs_up_before_the_interrupt_and_other_roles_only_interrupt() {
    assert_eq!(graceful_signals(CONSOLE_ROLE), [libc::SIGHUP, libc::SIGINT]);
    assert_eq!(graceful_signals("workspace_operation"), [libc::SIGINT]);
    assert_eq!(graceful_signals("ros_observer"), [libc::SIGINT]);
}

fn fixture() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "rosm-console-role-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    fs::canonicalize(root).unwrap()
}

/// A console-role launcher that records every signal it receives and ends
/// on SIGTERM, so the test sees the hangup, the interrupt and the terminate
/// step without waiting for the kill.
#[test]
fn stop_sends_hangup_then_interrupt_then_terminate_to_a_console_launcher() {
    let root = fixture();
    let worker = root.join("launcher.py");
    fs::write(&worker, r#"import json,os,signal,sys,time
# a raw fd: the interrupt lands inside the hangup handler, and buffered io is not reentrant
log=os.open(sys.argv[1],os.O_WRONLY|os.O_CREAT|os.O_APPEND)
identity=json.loads(sys.argv[2])
def emit(v): print(json.dumps(v),flush=True)
def record(name, end):
    def handler(_s,_f):
        os.write(log,(name+'\n').encode())
        if end: sys.exit(0)
    return handler
signal.signal(signal.SIGHUP, record('HUP', False))
signal.signal(signal.SIGINT, record('INT', False))
signal.signal(signal.SIGTERM, record('TERM', True))
# hello only once every handler is in place: a fast stop must not meet the default SIGINT
emit({'type':'hello','major':1,'minor':0,'role':'console_session','identity':identity,'operations':['console'],'dependencies':{'runtime_lock_sha256':'a'*64}})
started=time.monotonic_ns()
while True:
    emit({'type':'heartbeat','stamp':{'identity':identity,'origin':'console_session','observed_ns':time.monotonic_ns()-started,'simulation_ns':None}})
    time.sleep(0.2)
"#).unwrap();
    let identity = serde_json::json!({"context_id":"console-fixture","context_generation":1,"run":{"id":"console-1","generation":1}});
    let log = root.join("signals.log");
    let spec = serde_json::json!({
        "identity": identity,
        "role": CONSOLE_ROLE,
        "required_operations": ["console"],
        "executable": "/usr/bin/python3",
        "args": ["-I", "-B", worker, log, identity.to_string()],
        "cwd": root,
        "environment": {"PATH": "/usr/bin:/bin"},
        "runtime_lock_sha256": "a".repeat(64),
        "closure": "ros"
    });
    let mut supervisor = Command::new(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("run-private")
        .arg(root.join("supervisor"))
        .stdin(Stdio::piped())
        .stdout(fs::File::create(root.join("events.jsonl")).unwrap())
        .stderr(fs::File::create(root.join("supervisor.stderr")).unwrap())
        .spawn()
        .unwrap();
    let mut input = supervisor.stdin.take().unwrap();
    writeln!(input, "{spec}").unwrap();
    input.flush().unwrap();
    // The launcher is up once the guardian journal has its ready event.
    let guardian = root.join("supervisor/guardian.jsonl");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !fs::read_to_string(&guardian).is_ok_and(|text| text.contains("\"ready\"")) {
        assert!(
            Instant::now() < deadline,
            "launcher never became ready: {:?}",
            fs::read_to_string(root.join("supervisor.stderr"))
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let stopped_at = Instant::now();
    writeln!(input, "{{\"type\":\"stop\"}}").unwrap();
    input.flush().unwrap();
    let status = supervisor.wait().unwrap();
    let elapsed = stopped_at.elapsed();
    let signals = fs::read_to_string(&log).unwrap();
    assert_eq!(
        signals.lines().collect::<Vec<_>>(),
        ["HUP", "INT", "TERM"],
        "events: {:?}",
        fs::read_to_string(root.join("events.jsonl"))
    );
    // The hangup and the interrupt are the graceful step; the terminate
    // follows the five second grace and ends the launcher before the kill
    // at ten seconds (#129).
    assert!(
        elapsed >= Duration::from_secs(5) && elapsed < Duration::from_secs(10),
        "{elapsed:?}"
    );
    let events = fs::read_to_string(root.join("events.jsonl")).unwrap();
    assert!(events.contains("\"terminate\""), "{events}");
    assert!(!events.contains("\"kill\""), "{events}");
    assert!(!status.success(), "an escalated stop is not a clean stop");
    let journal = fs::read_to_string(&guardian).unwrap();
    assert!(journal.contains("\"hangup_signal_intent\""), "{journal}");
}
