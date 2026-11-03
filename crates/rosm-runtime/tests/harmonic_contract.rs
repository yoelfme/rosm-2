#[test]
#[ignore = "requires the selected native Harmonic prefix and built native adapter; see docs/development/harmonic.md"]
fn harmonic_controls_through_supervisor() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let prefix = std::env::var_os("ROSM_HARMONIC_PREFIX")
        .expect("set ROSM_HARMONIC_PREFIX to the selected existing native closure");
    let native = std::env::var_os("ROSM_HARMONIC_NATIVE")
        .expect("set ROSM_HARMONIC_NATIVE to the compiled native adapter");
    let run = format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let output = root.join("target/harmonic-evidence").join(run);
    for case in [
        "control",
        "stall",
        "rejection",
        "transport_timeout",
        "completion_timeout",
        "worker_kill",
        "stale",
        "external",
        "lock_mismatch",
        "unexpected_resume",
    ] {
        let status = std::process::Command::new("python3")
            .arg(root.join("scripts/check-harmonic.py"))
            .args(["--case", case])
            .arg("--binary")
            .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
            .arg("--prefix")
            .arg(&prefix)
            .arg("--native")
            .arg(&native)
            .arg("--output")
            .arg(output.join(case))
            .status()
            .unwrap();
        assert!(status.success(), "native evidence: {}", output.display());
    }
}

#[test]
#[ignore = "requires the selected native Harmonic prefix; exercises real resistant children"]
fn harmonic_shutdown_uses_shared_escalation_after_owner_loss() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let prefix = std::env::var_os("ROSM_HARMONIC_PREFIX")
        .expect("set ROSM_HARMONIC_PREFIX to the selected existing native closure");
    let output = root.join("target/harmonic-shutdown-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for case in ["stop", "owner_kill", "supervisor_kill", "guardian_kill"] {
        let status = std::process::Command::new("python3")
            .arg(root.join("scripts/check-harmonic-shutdown.py"))
            .args(["--case", case])
            .arg("--binary")
            .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
            .arg("--prefix")
            .arg(&prefix)
            .arg("--output")
            .arg(output.join(case))
            .status()
            .unwrap();
        assert!(status.success(), "shutdown evidence: {}", output.display());
    }
}

#[test]
#[ignore = "requires the selected native Harmonic prefix and adapter; delays real native initialization"]
fn harmonic_initialization_is_truthful_bounded_and_cancellable() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let prefix = std::env::var_os("ROSM_HARMONIC_PREFIX").expect("set ROSM_HARMONIC_PREFIX");
    let native = std::env::var_os("ROSM_HARMONIC_NATIVE").expect("set ROSM_HARMONIC_NATIVE");
    let output = root.join("target/harmonic-startup-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for case in ["delayed", "stop", "timeout"] {
        let status = std::process::Command::new("python3")
            .arg(root.join("scripts/check-harmonic-startup.py"))
            .args(["--case", case])
            .arg("--binary")
            .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
            .arg("--prefix")
            .arg(&prefix)
            .arg("--native")
            .arg(&native)
            .arg("--output")
            .arg(output.join(case))
            .status()
            .unwrap();
        assert!(status.success(), "startup evidence: {}", output.display());
    }
}

/// The payload check accepts a prefix by the six gz versions and reports the
/// record identity as a diagnostic (#190); the fake conda-meta cases live in
/// the Python check.
#[test]
fn harmonic_payload_check_decides_by_gz_versions_and_reports_the_record_identity() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_harmonic_payload.py"))
        .status()
        .unwrap();
    assert!(status.success());
}

/// The worker's stall rule skips the render engine start after a spawn and
/// still stops a world whose observations stall in steady running (#278).
#[test]
fn harmonic_stall_rule_skips_the_render_start_after_a_spawn_only() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_harmonic_worker.py"))
        .status()
        .unwrap();
    assert!(status.success());
}
