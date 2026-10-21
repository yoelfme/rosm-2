use std::process::Command;

#[test]
fn missing_release_manifest_explains_how_to_repair_selection() {
    let result = Command::new(env!("CARGO_BIN_EXE_rosm"))
        .args([
            "--manifest",
            "/missing/rosm-release.json",
            "--payload-root",
            "/missing/payloads",
            "--state-dir",
            "/missing/state",
            "exec",
            "ros2",
            "--help",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr)
            .contains("selected release manifest is unavailable")
    );
}
