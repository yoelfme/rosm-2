#[test]
fn supervision_results_are_computed_from_raw_evidence() {
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/check-supervision-evidence.py");
    let status = std::process::Command::new("python3")
        .arg(script)
        .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .status()
        .unwrap();
    assert!(status.success());
}
