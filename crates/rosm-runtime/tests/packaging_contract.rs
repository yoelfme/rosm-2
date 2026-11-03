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

#[test]
#[ignore = "requires an unsigned assembly from scripts/packaging/assemble-ros.py; set ROSM_ROS_ASSEMBLY"]
fn a_fresh_custom_interface_builds_and_loads_in_the_relocated_unsigned_host() {
    let assembly = std::env::var("ROSM_ROS_ASSEMBLY").expect("ROSM_ROS_ASSEMBLY required");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/custom-interface-evidence").join(format!(
        "relocation-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let status = Command::new("python3")
        .arg(root.join("scripts/packaging/check-custom-interface.py"))
        .args(["--assembly", &assembly, "--output"])
        .arg(&output)
        .status()
        .unwrap();
    assert!(status.success(), "retained evidence: {}", output.display());
}
