//! The worker's lifecycle operations against the real Jazzy prefix (#81).
//! The test lives here because the supervisor binary it drives belongs to
//! this crate. It starts `lifecycle_py lifecycle_talker` through its Python
//! entry point and not through the bundled launcher, runs the real worker
//! against it, kills a second talker from outside, and retains evidence
//! under the target directory. The fixture records whether the installed
//! package or the vendored upstream source ran.
#[test]
#[ignore = "requires the locked native Jazzy prefix; set ROSM_NATIVE_PREFIX"]
fn native_lifecycle_operations_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let prefix = std::env::var("ROSM_NATIVE_PREFIX").expect("ROSM_NATIVE_PREFIX is required");
    let output = root.join("target/ros-lifecycle-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/check-lifecycle.py"))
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
