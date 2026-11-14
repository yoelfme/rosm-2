#[test]
fn overlay_integrity_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_overlay_integrity.py"))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn finite_json_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_finite_json.py"))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn topic_rate_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_topic_rate.py"))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn rosout_log_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_rosout_log.py"))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn ros_graph_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_ros_graph.py"))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn rate_set_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_rate_set.py"))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn scene_feed_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_scene_feed.py"))
        .status()
        .unwrap();
    assert!(status.success());
}
