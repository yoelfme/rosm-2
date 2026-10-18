use std::{
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
#[test]
#[ignore = "requires selected native macOS Python3.12/Jazzy/FastDDS closure"]
fn ordinary_multi_package_build_run_and_owner_cleanup() {
    let prefix = std::env::var("ROSM_NATIVE_PREFIX").expect("ROSM_NATIVE_PREFIX required");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let output = root.join("target/workspace-evidence").join(format!(
        "native-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let status = Command::new("python3")
        .arg(root.join("scripts/check-workspace.py"))
        .args([
            "--prefix",
            &prefix,
            "--binary",
            env!("CARGO_BIN_EXE_rosm-workspace"),
            "--output",
        ])
        .arg(&output)
        .status()
        .unwrap();
    assert!(status.success(), "retained evidence: {}", output.display());
}
