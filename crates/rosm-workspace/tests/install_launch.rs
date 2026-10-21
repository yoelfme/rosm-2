//! `PreparedWorkspace::start_install` launches `pixi install` through the
//! workspace operation worker with the manifest's folder as working
//! directory, and records the operation under the kind `install` (#121).
use rosm_runtime::context::{Discovery, Selection};
use rosm_runtime::supervision::LaunchSpec;
use rosm_workspace::{CommandPreview, INSTALL_KIND};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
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
    for dir in [
        "workspace/src/pkg",
        "assets/workers",
        "assets/scripts",
        "assets/runtime-inputs",
        "prefix/bin",
        "prefix/conda-meta",
        "prefix/lib/python3.12/site-packages/rclpy",
        "runs",
        "environment",
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("workspace/src/pkg/package.xml"),"<package><name>pkg</name><version>1</version><export><build_type>ament_python</build_type></export></package>").unwrap();
    for name in ["workspace_operation.py", "workspace_program.py"] {
        fs::write(root.join("assets/workers").join(name), "# selected asset").unwrap();
    }
    symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
    fs::write(root.join("prefix/bin/colcon"), "# metadata-only fixture").unwrap();
    fs::write(
        root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        "inert metadata; never loaded",
    )
    .unwrap();
    fs::write(root.join("environment/runtime.lock"), "version: 6\n").unwrap();
    fs::write(root.join("environment/pixi.toml"), "[workspace]\n").unwrap();
    root
}

#[test]
fn the_install_launch_runs_pixi_in_the_manifest_folder_under_the_install_kind() {
    let root = fixture();
    let selection = Selection {
        runtime_prefix: root.join("prefix"),
        runtime_lock: root.join("environment/runtime.lock"),
        overlays: vec![],
        domain: 86,
        discovery: Discovery {
            range: "LOCALHOST".into(),
            static_peers: vec![],
        },
        cwd: root.join("workspace"),
        context_generation: 1,
        run: None,
    };
    let prepared = rosm_workspace::Workspace::open(root.join("workspace"))
        .unwrap()
        .prepare_with_repository(selection, Some(&root.join("assets")))
        .unwrap();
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
    let operation = prepared
        .start_install(&supervisor, &evidence, &manifest, &pixi, environment)
        .unwrap();
    assert_eq!(operation.kind(), INSTALL_KIND);
    let deadline = Instant::now() + Duration::from_secs(3);
    let launch = loop {
        if let Ok(text) = fs::read_to_string(evidence.join("private-launch.json")) {
            break text;
        }
        assert!(Instant::now() < deadline, "no launch frame arrived");
        std::thread::sleep(Duration::from_millis(5));
    };
    let spec: LaunchSpec = serde_json::from_str(&launch).unwrap();
    assert_eq!(spec.role, "workspace_operation");
    assert_eq!(spec.cwd, root.join("environment"));
    assert_eq!(
        spec.args[2],
        root.join("assets/workers/workspace_operation.py")
            .to_string_lossy()
            .as_ref()
    );
    let command: CommandPreview =
        serde_json::from_str(&spec.environment["ROSM_WORKSPACE_COMMAND"]).unwrap();
    assert_eq!(command.executable, pixi);
    assert_eq!(
        command.args,
        [
            "install".to_string(),
            "--manifest-path".into(),
            manifest.to_string_lossy().into_owned()
        ]
    );
    assert_eq!(command.cwd, root.join("environment"));
    assert_eq!(
        command.environment["HOME"],
        root.join("home").to_string_lossy().as_ref()
    );
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(evidence.join("operation.json")).unwrap()).unwrap();
    assert_eq!(record["kind"], "install");
    let public: CommandPreview =
        serde_json::from_slice(&fs::read(evidence.join("command.json")).unwrap()).unwrap();
    assert_eq!(public.cwd, root.join("environment"));
    assert_eq!(public.args[2], manifest.to_string_lossy().as_ref());
    drop(operation);
    fs::remove_dir_all(root).unwrap();
}
