#[test]
fn interrupted_runs_reopen_as_private_bounded_historical_diagnostics() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/diagnostic-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/check-diagnostics.py"))
        .arg("--binary")
        .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("--output")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "original attempt retained at {}",
        output.display()
    );
}
