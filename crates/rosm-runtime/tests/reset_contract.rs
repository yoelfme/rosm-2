#[test]
fn selected_program_outcomes_do_not_terminate_the_protocol_adapter() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/program-adapter-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    assert!(
        std::process::Command::new("python3")
            .arg(root.join("scripts/check-program-adapter.py"))
            .arg("--output")
            .arg(&output)
            .status()
            .unwrap()
            .success(),
        "program adapter evidence: {}",
        output.display()
    );
}

#[test]
#[ignore = "the owned program left the configuration (#189); #192 rewrites this check for the program started from Packages"]
fn selected_program_completion_and_interrupt_leave_the_world_owned() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/program-lifecycle-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for case in [
        "complete",
        "failed",
        "interrupt",
        "interrupt130",
        "rclpy_interrupt",
        "adapter_kill",
        "completion_stop",
    ] {
        assert!(
            std::process::Command::new("python3")
                .arg(root.join("scripts/check-program-lifecycle.py"))
                .args(["--case", case])
                .arg("--binary")
                .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
                .arg("--ros-prefix")
                .arg(std::env::var_os("ROSM_RECORDER_PREFIX").expect("set ROSM_RECORDER_PREFIX"))
                .arg("--harmonic-prefix")
                .arg(std::env::var_os("ROSM_HARMONIC_PREFIX").expect("set ROSM_HARMONIC_PREFIX"))
                .arg("--native")
                .arg(std::env::var_os("ROSM_HARMONIC_NATIVE").expect("set ROSM_HARMONIC_NATIVE"))
                .arg("--output")
                .arg(output.join(case))
                .status()
                .unwrap()
                .success(),
            "native program lifecycle evidence: {}",
            output.display()
        );
    }
}

#[test]
#[ignore = "requires selected native recorder and Harmonic closures; see docs/development/reset.md"]
fn real_workers_reset_through_public_cli() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ros = std::env::var_os("ROSM_RECORDER_PREFIX").expect("set ROSM_RECORDER_PREFIX");
    let harmonic = std::env::var_os("ROSM_HARMONIC_PREFIX").expect("set ROSM_HARMONIC_PREFIX");
    let native = std::env::var_os("ROSM_HARMONIC_NATIVE").expect("set ROSM_HARMONIC_NATIVE");
    let output = root.join("target/reset-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for case in [
        // credential and program_stop return with the program beside the
        // simulation (#192); the configuration has no program since #189.
        "reset",
        "custom_world",
        "empty",
        "deadline",
        "recorder_stop",
        "rejection",
        "transport_timeout",
        "world_failure",
        "owner_kill",
        "supervisor_kill",
    ] {
        let status = std::process::Command::new("python3")
            .arg(root.join("scripts/check-reset.py"))
            .args(["--case", case])
            .arg("--binary")
            .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
            .arg("--ros-prefix")
            .arg(&ros)
            .arg("--harmonic-prefix")
            .arg(&harmonic)
            .arg("--native")
            .arg(&native)
            .arg("--output")
            .arg(output.join(case))
            .status()
            .unwrap();
        assert!(status.success(), "native evidence: {}", output.display());
    }
    for (name, kill_guardian) in [("stale", false), ("guardian_generation", true)] {
        let mut command = std::process::Command::new("python3");
        command
            .arg(root.join("scripts/check-reset-stale.py"))
            .arg("--binary")
            .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
            .arg("--prefix")
            .arg(&harmonic)
            .arg("--native")
            .arg(&native)
            .arg("--output")
            .arg(output.join(name));
        if kill_guardian {
            command.arg("--kill-guardian");
        }
        assert!(
            command.status().unwrap().success(),
            "native transition evidence: {}",
            output.display()
        );
    }
}

#[test]
#[ignore = "requires explicit native recorder and Harmonic closures; see docs/development/reset.md"]
fn scene_only_custom_world_resets_static_and_dynamic_models() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/reset-evidence").join(format!(
        "scene-only-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/check-simulation-world.py"))
        .arg("--binary")
        .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("--ros-prefix")
        .arg(std::env::var_os("ROSM_RECORDER_PREFIX").expect("set ROSM_RECORDER_PREFIX"))
        .arg("--harmonic-prefix")
        .arg(std::env::var_os("ROSM_HARMONIC_PREFIX").expect("set ROSM_HARMONIC_PREFIX"))
        .arg("--native")
        .arg(std::env::var_os("ROSM_HARMONIC_NATIVE").expect("set ROSM_HARMONIC_NATIVE"))
        .arg("--output")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "native scene-only evidence: {}",
        output.display()
    );
}
