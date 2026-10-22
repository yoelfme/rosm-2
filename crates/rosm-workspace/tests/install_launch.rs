//! `rosm_workspace::start_install` hands `pixi install` to the supervisor as a
//! one-process run that the supervisor starts itself, with no ROS context:
//! no prefix, no prepared workspace and no worker are needed (#121, #140).
use rosm_runtime::supervision::LaunchSpec;
use rosm_workspace::{CommandPreview, INSTALL_KIND, NO_CONTEXT};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn fixture() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "rosm-install-launch-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    // Only the manifest exists: the prefix is not installed yet.
    for dir in ["runs", "environment"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("environment/pixi.toml"), "[workspace]\n").unwrap();
    root
}

#[test]
fn the_install_is_one_supervisor_process_in_the_manifest_folder_with_no_context() {
    let root = fixture();
    let supervisor = root.join("supervisor");
    fs::write(
        &supervisor,
        r#"#!/usr/bin/python3
import json,pathlib,sys
frame=sys.stdin.readline()
directory=pathlib.Path(sys.argv[2]).parent
(directory/'private-launch.json').write_text(frame)
for line in sys.stdin:
    if json.loads(line)['type']=='stop': break
"#,
    )
    .unwrap();
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    let evidence = root.join("runs/install-1-1");
    let manifest = root.join("environment/pixi.toml");
    let pixi = root.join("home/.pixi/bin/pixi");
    let environment = BTreeMap::from([(
        "HOME".to_string(),
        root.join("home").to_string_lossy().into_owned(),
    )]);
    let operation =
        rosm_workspace::start_install(&supervisor, &evidence, &manifest, &pixi, environment)
            .unwrap();
    assert_eq!(operation.kind(), INSTALL_KIND);
    assert_eq!(operation.identity().context_id, NO_CONTEXT);
    let deadline = Instant::now() + Duration::from_secs(3);
    let launch = loop {
        if let Ok(text) = fs::read_to_string(evidence.join("private-launch.json")) {
            break text;
        }
        assert!(Instant::now() < deadline, "no launch frame arrived");
        std::thread::sleep(Duration::from_millis(5));
    };
    let spec: LaunchSpec = serde_json::from_str(&launch).unwrap();
    spec.validate().unwrap();
    assert_eq!(spec.identity.context_id, NO_CONTEXT);
    assert_eq!(spec.cwd, root.join("environment"));
    // No launcher and no Python: the supervisor starts pixi itself.
    assert_eq!(spec.executable, PathBuf::new());
    let description = spec.launch.expect("a one-process description");
    assert_eq!(description.processes.len(), 1);
    let process = &description.processes[0];
    assert_eq!(process.name, "pixi");
    assert_eq!(
        process.argv,
        [
            pixi.to_string_lossy().into_owned(),
            "install".into(),
            "--manifest-path".into(),
            manifest.to_string_lossy().into_owned()
        ]
    );
    // The environment is the caller's alone: no ROS names, no prefix Python.
    assert_eq!(
        spec.environment,
        BTreeMap::from([(
            "HOME".to_string(),
            root.join("home").to_string_lossy().into_owned()
        )])
    );
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(evidence.join("operation.json")).unwrap()).unwrap();
    assert_eq!(record["kind"], "install");
    assert_eq!(record["identity"]["context_id"], NO_CONTEXT);
    assert!(!evidence.join("context.json").exists());
    let public: CommandPreview =
        serde_json::from_slice(&fs::read(evidence.join("command.json")).unwrap()).unwrap();
    assert_eq!(public.executable, pixi);
    assert_eq!(public.cwd, root.join("environment"));
    assert_eq!(public.args[0], "install");
    assert_eq!(public.args[2], manifest.to_string_lossy().as_ref());
    drop(operation);
    fs::remove_dir_all(root).unwrap();
}
