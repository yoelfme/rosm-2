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
