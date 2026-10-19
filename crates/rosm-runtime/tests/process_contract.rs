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
