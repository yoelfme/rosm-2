//! The one stop schedule of every owned run (#129, spec #126): the interrupt
//! at 0, the terminate at 5 seconds and the kill at 10 seconds, each signal
//! sent to every surviving owned process at once, not to the launcher alone.
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn fixture() -> PathBuf {
    // The counter keeps parallel tests apart: macOS clocks tick in microseconds (#261).
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "rosm-stop-schedule-{}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    fs::canonicalize(root).unwrap()
}

/// A launcher and the child it starts both record every signal they get and
/// end on SIGTERM, so the test sees the interrupt reach both in the graceful
/// step and the terminate reach both in the terminate step, without waiting
/// for the kill.
#[test]
fn stop_interrupts_and_terminates_every_owned_process_on_the_five_and_ten_second_schedule() {
    let root = fixture();
    fs::write(
        root.join("child.py"),
        r#"import signal,sys,time
log=open(sys.argv[1],'a')
def record(name, end):
    def handler(_s,_f):
        log.write(name+'\n'); log.flush()
        if end: sys.exit(0)
    return handler
signal.signal(signal.SIGINT, record('INT', False))
signal.signal(signal.SIGTERM, record('TERM', True))
log.write(''); log.flush()
while True: time.sleep(0.1)
"#,
    )
    .unwrap();
    let launcher = root.join("launcher.py");
    fs::write(&launcher, r#"import json,signal,subprocess,sys,time
log=open(sys.argv[1],'a')
identity=json.loads(sys.argv[2])
child=subprocess.Popen([sys.executable,'-I','-B',sys.argv[3],sys.argv[4]])
def emit(v): print(json.dumps(v),flush=True)
emit({'type':'hello','major':1,'minor':0,'role':'workspace_operation','identity':identity,'operations':['execute'],'dependencies':{'runtime_lock_sha256':'a'*64}})
def record(name, end):
    def handler(_s,_f):
        log.write(name+'\n'); log.flush()
        if end: sys.exit(0)
    return handler
signal.signal(signal.SIGINT, record('INT', False))
signal.signal(signal.SIGTERM, record('TERM', True))
started=time.monotonic_ns()
while True:
    emit({'type':'heartbeat','stamp':{'identity':identity,'origin':'workspace_operation','observed_ns':time.monotonic_ns()-started,'simulation_ns':None}})
    time.sleep(0.2)
"#).unwrap();
    let identity = serde_json::json!({"context_id":"schedule-fixture","context_generation":1,"run":{"id":"run-1","generation":1}});
    let launcher_log = root.join("launcher.log");
    let child_log = root.join("child.log");
    let spec = serde_json::json!({
        "identity": identity,
        "role": "workspace_operation",
        "required_operations": ["execute"],
        "executable": "/usr/bin/python3",
        "args": ["-I", "-B", launcher, launcher_log, identity.to_string(), root.join("child.py"), child_log],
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
    // The child opens its log once its handlers are installed.
    let deadline = Instant::now() + Duration::from_secs(5);
    while !child_log.exists() {
        assert!(Instant::now() < deadline, "child never started");
        std::thread::sleep(Duration::from_millis(20));
    }
    let stopped_at = Instant::now();
    writeln!(input, "{{\"type\":\"stop\"}}").unwrap();
    input.flush().unwrap();
    let status = supervisor.wait().unwrap();
    let elapsed = stopped_at.elapsed();
    let events = fs::read_to_string(root.join("events.jsonl")).unwrap();
    for log in [&launcher_log, &child_log] {
        assert_eq!(
            fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
            ["INT", "TERM"],
            "{}: {events}",
            log.display()
        );
    }
    // The terminate step ends both processes at 5 seconds; nothing waits
    // for the kill at 10.
    assert!(
        elapsed >= Duration::from_secs(5) && elapsed < Duration::from_secs(10),
        "{elapsed:?}"
    );
    assert!(events.contains("\"terminate\""), "{events}");
    assert!(!events.contains("\"kill\""), "{events}");
    assert!(!status.success(), "an escalated stop is not a clean stop");
    let schedule: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("supervisor/cleanup.json")).unwrap())
            .unwrap();
    let at = |key: &str| schedule[key].as_u64().unwrap();
    assert_eq!(
        at("term_at_ns") - at("start_ns"),
        5_000_000_000,
        "{schedule}"
    );
    assert_eq!(
        at("nominal_kill_at_ns") - at("term_at_ns"),
        5_000_000_000,
        "{schedule}"
    );
    assert_eq!(
        at("kill_at_ns") - at("term_dispatched_ns"),
        5_000_000_000,
        "{schedule}"
    );
    // Each signal was dispatched to both owned processes in its own step.
    let journal = fs::read_to_string(&guardian).unwrap();
    let dispatched: Vec<serde_json::Value> = journal
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .filter(|row: &serde_json::Value| {
            row["kind"] == "signal_result" && row["value"]["dispatched"] == true
        })
        .map(|row| row["value"]["signal"].clone())
        .collect();
    assert_eq!(
        dispatched,
        [libc::SIGINT, libc::SIGINT, libc::SIGTERM, libc::SIGTERM],
        "{journal}"
    );
    fs::remove_dir_all(root).unwrap();
}

/// The real build worker does not forward the guardian's interrupt to its
/// child, so the child gets exactly one SIGINT (#129).
#[test]
fn the_operation_worker_child_gets_the_interrupt_once() {
    let root = fixture();
    fs::write(
        root.join("child.py"),
        r#"import signal,sys,time
log=open(sys.argv[1],'a')
def handler(_s,_f):
    log.write('INT\n'); log.flush()
    time.sleep(0.5)
    sys.exit(0)
signal.signal(signal.SIGINT, handler)
log.write(''); log.flush()
while True: time.sleep(0.1)
"#,
    )
    .unwrap();
    let identity = serde_json::json!({"context_id":"once-fixture","context_generation":1,"run":{"id":"run-1","generation":1}});
    let operation = root.join("operation");
    fs::create_dir_all(&operation).unwrap();
    fs::write(
        operation.join("context.json"),
        serde_json::json!({"identity": identity, "runtime_lock_sha256": "a".repeat(64)})
            .to_string(),
    )
    .unwrap();
    let child_log = root.join("child.log");
    let command = serde_json::json!({
        "executable": "/usr/bin/python3",
        "args": ["-I", "-B", root.join("child.py"), child_log],
        "cwd": root,
        "environment": {"PATH": "/usr/bin:/bin"}
    });
    let worker =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../workers/workspace_operation.py");
    let spec = serde_json::json!({
        "identity": identity,
        "role": "workspace_operation",
        "required_operations": ["execute"],
        "executable": "/usr/bin/python3",
        "args": ["-I", "-B", worker, operation],
        "cwd": root,
        "environment": {"PATH": "/usr/bin:/bin", "ROSM_WORKSPACE_COMMAND": command.to_string()},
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
    let deadline = Instant::now() + Duration::from_secs(5);
    while !child_log.exists() {
        assert!(
            Instant::now() < deadline,
            "child never started: {:?}",
            fs::read_to_string(root.join("supervisor.stderr"))
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    writeln!(input, "{{\"type\":\"stop\"}}").unwrap();
    input.flush().unwrap();
    supervisor.wait().unwrap();
    assert_eq!(
        fs::read_to_string(&child_log)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        ["INT"],
        "{:?}",
        fs::read_to_string(root.join("events.jsonl"))
    );
    fs::remove_dir_all(root).unwrap();
}

/// A worker that sends no hello is stopped at the handshake deadline, and the
/// supervisor's error names that deadline, not a lost guardian (#249).
#[test]
fn a_worker_without_a_handshake_is_stopped_with_the_deadline_as_the_reason() {
    let root = fixture();
    let spec = serde_json::json!({
        "identity": {"context_id":"handshake-fixture","context_generation":1,"run":null},
        "role": "workspace_operation",
        "required_operations": ["execute"],
        "executable": "/bin/sleep",
        "args": ["30"],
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
    let status = supervisor.wait().unwrap();
    assert!(!status.success());
    let reason = "worker handshake/heartbeat deadline exceeded";
    assert_eq!(
        fs::read_to_string(root.join("supervisor.stderr"))
            .unwrap()
            .trim(),
        reason
    );
    let events = fs::read_to_string(root.join("events.jsonl")).unwrap();
    assert!(events.contains("\"stopped\""), "{events}");
    assert!(!events.contains("guardian lost"), "{events}");
}

/// A cleanup that cannot persist its schedule, as on a full disk, still ends
/// every owned process (#269): there the recorder outlived its simulation.
/// A read-only run folder stands in for the full disk; the child ignores the
/// interrupt, so only the kill ends it.
#[test]
fn a_cleanup_that_cannot_write_its_schedule_still_ends_every_owned_process() {
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    let child = root.join("child.py");
    fs::write(
        &child,
        "import os,signal,sys,time\nsignal.signal(signal.SIGINT,signal.SIG_IGN)\nopen(sys.argv[1],'w').write(str(os.getpid()))\nwhile True: time.sleep(0.1)\n",
    )
    .unwrap();
    let launcher = root.join("launcher.py");
    fs::write(&launcher, r#"import json,subprocess,sys,time
identity=json.loads(sys.argv[1])
subprocess.Popen([sys.executable,'-I','-B',sys.argv[2],sys.argv[3]])
def emit(v): print(json.dumps(v),flush=True)
emit({'type':'hello','major':1,'minor':0,'role':'workspace_operation','identity':identity,'operations':['execute'],'dependencies':{'runtime_lock_sha256':'a'*64}})
started=time.monotonic_ns()
while True:
    emit({'type':'heartbeat','stamp':{'identity':identity,'origin':'workspace_operation','observed_ns':time.monotonic_ns()-started,'simulation_ns':None}})
    time.sleep(0.2)
"#).unwrap();
    let identity = serde_json::json!({"context_id":"unrecorded-fixture","context_generation":1,"run":{"id":"run-1","generation":1}});
    let pid_file = root.join("child.pid");
    let spec = serde_json::json!({
        "identity": identity,
        "role": "workspace_operation",
        "required_operations": ["execute"],
        "executable": "/usr/bin/python3",
        "args": ["-I", "-B", launcher, identity.to_string(), child, pid_file],
        "cwd": root,
        "environment": {"PATH": "/usr/bin:/bin"},
        "runtime_lock_sha256": "a".repeat(64),
        "closure": "ros"
    });
    let directory = root.join("supervisor");
    let mut supervisor = Command::new(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("run-private")
        .arg(&directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(fs::File::create(root.join("supervisor.stderr")).unwrap())
        .spawn()
        .unwrap();
    let mut input = supervisor.stdin.take().unwrap();
    writeln!(input, "{spec}").unwrap();
    input.flush().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let pid = loop {
        if let Some(pid) = fs::read_to_string(&pid_file)
            .ok()
            .and_then(|text| text.parse::<i32>().ok())
        {
            break pid;
        }
        assert!(Instant::now() < deadline, "child never started");
        std::thread::sleep(Duration::from_millis(20));
    };
    let alive = || unsafe { libc::kill(pid, 0) } == 0;
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o500)).unwrap();
    writeln!(input, "{{\"type\":\"stop\"}}").unwrap();
    input.flush().unwrap();
    let _ = supervisor.wait();
    // The interrupt, the 5 s grace, then the kill.
    let deadline = Instant::now() + Duration::from_secs(15);
    while alive() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    let survived = alive();
    if survived {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        !survived,
        "the owned child survived: {:?}",
        fs::read_to_string(root.join("supervisor.stderr"))
    );
    assert!(
        !directory.join("cleanup.json").exists(),
        "the schedule must not have been written"
    );
    fs::remove_dir_all(root).unwrap();
}
