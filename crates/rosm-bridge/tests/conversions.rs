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

/// The bulk ring's ROS side with a fake producer (#213, spec #184): the
/// descriptor check and a scan with infinite ranges through a buffer.
#[test]
fn bulk_ring_round_trip_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_bridge_bulk.py"))
        .status()
        .unwrap();
    assert!(status.success());
}

/// A full queue drops its oldest message, counted and logged, and never
/// faults the bridge (#311).
#[test]
fn a_full_queue_keeps_the_newest_messages() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_bridge_keep_last.py"))
        .status()
        .unwrap();
    assert!(status.success());
}
