use std::{
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
#[test]
#[ignore = "requires separately selected native Jazzy and Harmonic prefixes/adapters"]
fn real_typed_bridge_and_owned_failure_boundaries() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let ros = std::env::var("ROSM_ROS_PREFIX").expect("select native ROS prefix");
    let harmonic = std::env::var("ROSM_HARMONIC_PREFIX").expect("select native Harmonic prefix");
    let physics = std::env::var("ROSM_HARMONIC_NATIVE").expect("build/select harmonic-native");
    let bridge = std::env::var("ROSM_BRIDGE_NATIVE").expect("build/select bridge-native");
    // A ROS prefix installed from another lock (the example environment) names it.
    let lock = std::env::var("ROSM_ROS_LOCK").ok();
    for case in [
        "exchange",
        "producer-death",
        "saturation",
        "stale-generation",
        "malformed",
        "publication-policy",
        "native-startup",
        "bulk-drop",
        "bulk-fault",
        "reliable-startup",
        "kinds",
        "command-drop",
    ] {
        let evidence = root.join("target/bridge-evidence").join(format!(
            "{case}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(
            Command::new("python3")
                .arg(root.join("workers/bridge/check.py"))
                .args([
                    "--case",
                    case,
                    "--ros-prefix",
                    &ros,
                    "--harmonic-prefix",
                    &harmonic,
                    "--harmonic-native",
                    &physics,
                    "--bridge-native",
                    &bridge,
                    "--output"
                ])
                .arg(&evidence)
                .args(lock.iter().flat_map(|lock| ["--ros-lock", lock]))
                .status()
                .unwrap()
                .success(),
            "native bridge {case} failed; evidence {}",
            evidence.display()
        );
    }
}

/// The image soak (#214, spec #184): the test world's 640×480 rgb8 camera
/// reaches an external subscriber at its 15 Hz for 60 s through the bulk
/// ring, with strictly increasing stamps and descriptor sequences, and
/// every lease comes back once the world is paused. The pump's Harmonic leg
/// samples while its ROS leg publishes (#247): the guardians' journals show
/// Harmonic exchanges opened inside ROS exchanges. With the adapter's own
/// Fast DDS profile each frame reaches the subscriber within 15 ms (median)
/// of the ROS exchange that published it (2.5 ms measured; 21.6 ms without it).
#[test]
#[ignore = "requires separately selected native Jazzy and Harmonic prefixes/adapters"]
fn a_camera_image_reaches_a_subscriber_at_its_rate_for_a_minute_without_a_leaked_lease() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let lock = std::env::var("ROSM_ROS_LOCK").ok();
    let evidence = root.join("target/bridge-evidence").join(format!(
        "image-soak-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    assert!(
        Command::new("python3")
            .arg(root.join("workers/bridge/check.py"))
            .args(["--case", "image-soak", "--ros-prefix"])
            .arg(std::env::var("ROSM_ROS_PREFIX").expect("select native ROS prefix"))
            .arg("--harmonic-prefix")
            .arg(std::env::var("ROSM_HARMONIC_PREFIX").expect("select native Harmonic prefix"))
            .arg("--harmonic-native")
            .arg(std::env::var("ROSM_HARMONIC_NATIVE").expect("build/select harmonic-native"))
            .arg("--bridge-native")
            .arg(std::env::var("ROSM_BRIDGE_NATIVE").expect("build/select bridge-native"))
            .arg("--output")
            .arg(&evidence)
            .args(lock.iter().flat_map(|lock| ["--ros-lock", lock]))
            .status()
            .unwrap()
            .success(),
        "image soak failed; evidence {}",
        evidence.display()
    );
}
