//! The ROS-side field conversions against the recorded Gazebo fixtures in
//! `tests/fixtures` (#209, spec #185); the Python check needs no ROS prefix.
#[test]
fn bridge_conversion_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_bridge_convert.py"))
        .status()
        .unwrap();
    assert!(status.success());
}
