//! The worker's parameter operations against the real Jazzy prefix (#79).
//! The test lives here because the supervisor binary it drives belongs to
//! this crate. It starts the Python parameter callback node from
//! `demo_nodes_py` and an independent peer with a validation callback, runs
//! the real worker against them, and retains evidence under the target
//! directory.
#[test]
#[ignore = "requires the locked native Jazzy prefix; set ROSM_NATIVE_PREFIX"]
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
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/check-parameters.py"))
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
