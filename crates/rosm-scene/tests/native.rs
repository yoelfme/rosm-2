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

/// #183: a fixture world with one STL cube and one directional sun renders
/// a lit centre pixel, the PBR box yields one diagnostic and is drawn.
#[test]
#[ignore = "requires selected native Harmonic prefix, scene/physics adapters and macOS Metal"]
fn meshes_and_lights_render_and_an_undrawable_material_is_one_diagnostic() {
    run_case("meshes", &[]);
}

/// #183: the TurtleBot3 Burger by `model://` renders its four meshes;
/// `ROSM_RESOURCE_PATH` names the example environment's models folder.
#[test]
#[ignore = "requires the example environment's turtlebot3 models, relocated adapters and macOS Metal"]
fn the_burger_renders_with_its_four_meshes_in_the_entity_tree() {
    let models = std::env::var("ROSM_RESOURCE_PATH").expect("select the turtlebot3 models folder");
    run_case("burger", &["--resource-path", &models]);
}

fn run_case(case: &str, extra: &[&str]) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let prefix = std::env::var("ROSM_HARMONIC_PREFIX").expect("select explicit Harmonic prefix");
    let harmonic = std::env::var("ROSM_HARMONIC_NATIVE").expect("build/select harmonic-native");
    let scene = std::env::var("ROSM_SCENE_NATIVE").expect("build/select scene-native");
    let evidence = root.join("target/scene-evidence").join(format!(
        "{case}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(evidence.parent().unwrap()).unwrap();
    let status = Command::new("python3")
        .arg(root.join("workers/scene/check.py"))
        .args([
            "--case",
            case,
            "--prefix",
            &prefix,
            "--harmonic-native",
            &harmonic,
        ])
        .args(["--scene-native", &scene, "--output"])
        .arg(&evidence)
        .args(extra)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "native scene {case} failed; evidence {}",
        evidence.display()
    );
}
