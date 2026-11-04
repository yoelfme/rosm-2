//! The worker's parameter operations against the real Jazzy prefix (#79).
//! The test lives here because the supervisor binary it drives belongs to
//! this crate. It starts the Python parameter callback node from
//! `demo_nodes_py`, an independent peer with a validation callback and a
//! peer whose parameter services never answer (#304), runs the real worker
//! against them, and retains evidence under the target directory.
#[test]
#[ignore = "requires the locked native Jazzy prefix; set ROSM_NATIVE_PREFIX (and ROSM_NATIVE_LOCK for a workspace environment)"]
fn native_parameter_operations_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let prefix = std::env::var("ROSM_NATIVE_PREFIX").expect("ROSM_NATIVE_PREFIX is required");
    let output = root.join("target/ros-parameter-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut check = std::process::Command::new("python3");
    check.arg(root.join("scripts/check-parameters.py"));
    if let Ok(lock) = std::env::var("ROSM_NATIVE_LOCK") {
        check.arg("--lock").arg(lock);
    }
    let status = check
        .args([
            "--binary",
            env!("CARGO_BIN_EXE_rosm-supervisor"),
            "--prefix",
            &prefix,
        ])
        .arg("--output")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "native evidence retained at {}",
        output.display()
    );
}
