//! The Harmonic server's declared environment (#199, spec #182): one function
//! of the Harmonic prefix, the ROS prefix, the workspace and the partition,
//! and nothing ambient. The rule is the table in docs/development/ros-contexts.md.
use rosm_runtime::reset::server_environment;
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn fixture() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "rosm-server-env-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn the_server_environment_is_declared_field_by_field_from_the_two_prefixes_and_the_workspace() {
    let root = fixture();
    let harmonic = root.join("harmonic");
    let ros = root.join("ros");
    let workspace = root.join("ws");
    // #198: `<ros_prefix>/share` alone does not resolve `model://turtlebot3_burger`;
    // `share/<package>/models` does. Only packages with a models folder count.
    for path in [
        "share/turtlebot3_gazebo/models",
        "share/a_first/models",
        "share/no_models",
    ] {
        fs::create_dir_all(ros.join(path)).unwrap();
    }
    let environment = server_environment(&harmonic, &ros, &workspace, "rosm-reset-7-9", &[]);
    // The configuration's resolved `resource_paths` follow the defaults (#200).
    let extra = [root.join("assets"), root.join("meshes")];
    assert_eq!(
        server_environment(&harmonic, &ros, &workspace, "rosm-reset-7-9", &extra)["GZ_SIM_RESOURCE_PATH"],
        format!(
            "{}:{}:{}",
            environment["GZ_SIM_RESOURCE_PATH"],
            extra[0].display(),
            extra[1].display()
        )
    );
    let h = |tail: &str| harmonic.join(tail).display().to_string();
    let expected = [
        ("PATH", format!("{}:/usr/bin:/bin", h("bin"))),
        ("CONDA_PREFIX", harmonic.display().to_string()),
        ("GZ_PARTITION", "rosm-reset-7-9".to_string()),
        ("GZ_IP", "127.0.0.1".to_string()),
        ("PYTHONUNBUFFERED", "1".to_string()),
        ("PYTHONDONTWRITEBYTECODE", "1".to_string()),
        (
            "GZ_SIM_RESOURCE_PATH",
            format!(
                "{}:{}:{}",
                h("share/gz/gz-sim8/worlds"),
                ros.join("share/a_first/models").display(),
                ros.join("share/turtlebot3_gazebo/models").display()
            ),
        ),
        ("OGRE2_RESOURCE_PATH", h("lib/OGRE-Next")),
        ("GZ_RENDERING_RESOURCE_PATH", h("share/gz/gz-rendering8")),
        (
            "GZ_SIM_SYSTEM_PLUGIN_PATH",
            format!(
                "{}:{}",
                h("lib/gz-sim-8/plugins"),
                ros.join("lib").display()
            ),
        ),
        ("HOME", workspace.join(".rosm/home").display().to_string()),
    ];
    for (name, value) in &expected {
        assert_eq!(environment.get(*name), Some(value), "{name}");
    }
    assert_eq!(environment.len(), expected.len(), "{environment:?}");
    // The public launch copy keeps every value but HOME, which the redaction
    // rule hides by name because a console session's HOME is the user's own.
    let spec = rosm_runtime::supervision::LaunchSpec {
        identity: rosm_runtime::protocol::Identity {
            context_id: "fixture".into(),
            context_generation: 1,
            run: None,
        },
        role: "harmonic".into(),
        required_operations: ["observe".into()].into(),
        executable: harmonic.join("bin/python3.12"),
        args: vec![],
        secret_argument_indices: Default::default(),
        cwd: root.clone(),
        environment: environment.clone(),
        runtime_lock_sha256: "0".repeat(64),
        closure: rosm_runtime::supervision::NativeClosure::Harmonic,
        launch: None,
    };
    let mut public = environment.clone();
    public.insert("HOME".into(), "<redacted>".into());
    assert_eq!(
        rosm_runtime::diagnostics::public_launch(&spec).environment,
        public
    );
    fs::remove_dir_all(root).unwrap();
}
