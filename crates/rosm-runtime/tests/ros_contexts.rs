#[test]
#[ignore = "requires the locked native Jazzy prefix; set ROSM_NATIVE_PREFIX"]
fn native_ros_context_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let prefix = std::env::var("ROSM_NATIVE_PREFIX").expect("ROSM_NATIVE_PREFIX is required");
    let output = root.join("target/ros-context-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let fixtures = output.join("fixtures");
    let built = std::process::Command::new("python3")
        .arg(root.join("scripts/build-context-fixtures.py"))
        .args(["--prefix", &prefix])
        .arg("--output")
        .arg(&fixtures)
        .status()
        .unwrap();
    assert!(
        built.success(),
        "native build evidence at {}",
        fixtures.display()
    );
    let mut passed = true;
    for case in [
        "ordinary",
        "lock",
        "custom",
        "mutation",
        "faults",
        "identity",
        "core-shadow",
    ] {
        let status = std::process::Command::new("python3")
            .arg(root.join("scripts/check-ros-contexts.py"))
            .args([
                "--binary",
                env!("CARGO_BIN_EXE_rosm-supervisor"),
                "--prefix",
                &prefix,
                "--case",
                case,
            ])
            .arg("--fixtures")
            .arg(&fixtures)
            .arg("--output")
            .arg(output.join(case))
            .status()
            .unwrap();
        passed &= status.success();
    }
    assert!(passed, "native evidence retained at {}", output.display());
}
