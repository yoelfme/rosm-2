use std::{
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
#[ignore = "requires selected native Harmonic prefix, scene/physics adapters and macOS Metal"]
fn real_scene_camera_and_bounded_transport() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let prefix = std::env::var("ROSM_HARMONIC_PREFIX").expect("select explicit Harmonic prefix");
    let harmonic = std::env::var("ROSM_HARMONIC_NATIVE").expect("build/select harmonic-native");
    let scene = std::env::var("ROSM_SCENE_NATIVE").expect("build/select scene-native");
    let parent = root.join("target/scene-evidence");
    std::fs::create_dir_all(&parent).unwrap();
    for case in ["check", "leases", "producer-death"] {
        let evidence = parent.join(format!(
            "{case}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(
            Command::new("python3")
                .arg(root.join("workers/scene/check.py"))
                .args([
                    "--case",
                    case,
                    "--prefix",
                    &prefix,
                    "--harmonic-native",
                    &harmonic,
                    "--scene-native",
                    &scene,
                    "--output"
                ])
                .arg(&evidence)
                .status()
                .unwrap()
                .success(),
            "native scene {case} failed; evidence {}",
            evidence.display()
        );
    }
}
