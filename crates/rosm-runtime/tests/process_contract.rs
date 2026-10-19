#[test]
fn supervisor_process_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let run = format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let output = root.join("target/foundation-evidence").join(run);
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/check-foundation.py"))
        .arg("--binary")
        .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("--output")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "process evidence retained at {}",
        output.display()
    );
}

#[test]
fn escaped_descendants_survive_neither_owner_loss_nor_cleanup_takeover() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/descendant-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/check-descendant-cleanup.py"))
        .arg("--binary")
        .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("--output")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "real process evidence retained at {}",
        output.display()
    );
}

#[test]
fn idle_ownership_stays_quiet_and_kill_waits_for_fresh_descendants() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root
        .join("target/supervision-review-evidence")
        .join(format!(
            "test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/check-supervision-idle-and-kill.py"))
        .arg("--binary")
        .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("--output")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "supervision evidence retained at {}",
        output.display()
    );
}

#[test]
fn failed_regression_cleanup_preserves_argv_only_marker_controls() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root
        .join("target/supervision-review-evidence")
        .join(format!(
            "failure-cleanup-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/check-supervision-failure-cleanup.py"))
        .arg("--root")
        .arg(&root)
        .arg("--harness")
        .arg(root.join("scripts/check-supervision-idle-and-kill.py"))
        .arg("--binary")
        .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("--output")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "failure-cleanup evidence retained at {}",
        output.display()
    );
}

#[test]
fn a_stubborn_child_reports_terminate_then_kill_before_stopped() {
    use rosm_runtime::protocol::{Event, EventEnvelope, StopPhase};
    use sha2::Digest;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::mpsc;
    use std::time::Duration;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let output = root.join("target/escalation-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&output).unwrap();
    let lock = format!(
        "{:x}",
        sha2::Sha256::digest(std::fs::read(root.join("Cargo.lock")).unwrap())
    );
    let spec = serde_json::json!({
        "identity": {"context_id": "escalation-phases", "context_generation": 1, "run": {"id": "stubborn", "generation": 1}},
        "role": "infrastructure_fixture",
        "required_operations": ["echo"],
        "executable": "/usr/bin/python3",
        "args": [root.join("scripts/fixtures/worker.py"), output.join("launch.json")],
        "cwd": root,
        "environment": {"FIXTURE_MODE": "stubborn", "FIXTURE_PIDS": output.join("pids.json"), "PYTHONUNBUFFERED": "1"},
        "runtime_lock_sha256": lock,
        "closure": "infrastructure"
    });
    std::fs::write(output.join("launch.json"), spec.to_string()).unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("run")
        .arg(output.join("launch.json"))
        .arg(output.join("run"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::fs::File::create(output.join("stderr")).unwrap())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            let envelope: EventEnvelope = serde_json::from_str(&line).unwrap();
            if tx.send(envelope.event).is_err() {
                break;
            }
        }
    });
    let next = |rx: &mpsc::Receiver<Event>| rx.recv_timeout(Duration::from_secs(15)).unwrap();
    loop {
        if matches!(next(&rx), Event::Ready { .. }) {
            break;
        }
    }
    input.write_all(b"{\"type\":\"stop\"}\n").unwrap();
    input.flush().unwrap();
    let mut phases = Vec::new();
    let stopped = loop {
        match next(&rx) {
            Event::StopEscalated { phase } => phases.push(phase),
            Event::Stopped { reason, successful } => break (reason, successful),
            _ => {}
        }
    };
    assert_eq!(
        phases,
        [StopPhase::Terminate, StopPhase::Kill],
        "evidence retained at {}",
        output.display()
    );
    assert!(
        !stopped.1,
        "escalated stop reported successful: {stopped:?}"
    );
    assert!(stopped.0.ends_with("; owned shutdown required escalation"));
    // An escalated stop is reported unsuccessful and the supervisor exits
    // nonzero, as the Python escalation harness already accepts.
    child.wait().unwrap();
    let journal = std::fs::read_to_string(output.join("run/guardian.jsonl")).unwrap();
    assert_eq!(
        journal.matches("\"stop_escalated\"").count(),
        2,
        "each phase is emitted once"
    );
}
