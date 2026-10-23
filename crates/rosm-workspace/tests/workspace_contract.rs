use std::{fs, process::Command};
#[test]
fn opening_reads_metadata_without_executing_project_code() {
    let root = std::env::temp_dir().join(format!("rosm-workspace-open-{}", std::process::id()));
    fs::create_dir_all(root.join("src/pkg")).unwrap();
    fs::write(root.join("src/pkg/package.xml"), "<package format=\"3\"><name>example_pkg</name><version>1.2.3</version><depend>std_msgs</depend><export><build_type>ament_python</build_type></export></package>").unwrap();
    fs::write(
        root.join("src/pkg/setup.py"),
        "raise RuntimeError('MUST NOT EXECUTE')",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rosm-workspace"))
        .arg("inspect")
        .arg(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["packages"][0]["name"], "example_pkg");
    assert_eq!(value["packages"][0]["dependencies"][0], "std_msgs");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_selection_reports_missing_native_dependencies_without_building() {
    let root = std::env::temp_dir().join(format!("rosm-workspace-missing-{}", std::process::id()));
    fs::create_dir_all(root.join("src/pkg")).unwrap();
    fs::write(
        root.join("src/pkg/package.xml"),
        "<package><name>pkg</name><version>1</version></package>",
    )
    .unwrap();
    let selection = root.join("selection.json");
    fs::write(&selection, serde_json::to_vec(&serde_json::json!({"runtime_prefix": root, "runtime_lock": root.join("selection.json"), "overlays":[], "domain":71,"discovery":{"range":"LOCALHOST","static_peers":[]}, "cwd":root,"context_generation":1,"run":null})).unwrap()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rosm-workspace"))
        .args(["preview"])
        .arg(&root)
        .arg(&selection)
        .arg(root.join("evidence"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("selected Python dependency unavailable")
    );
    assert!(!root.join("build").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn duplicate_names_and_malformed_manifests_fail_visibly() {
    let root = std::env::temp_dir().join(format!("rosm-workspace-invalid-{}", std::process::id()));
    for name in ["first", "second"] {
        fs::create_dir_all(root.join(name)).unwrap();
        fs::write(
            root.join(name).join("package.xml"),
            "<package><name>same</name><version>1</version></package>",
        )
        .unwrap();
    }
    assert!(
        rosm_workspace::Workspace::open(&root)
            .unwrap_err()
            .contains("duplicate package")
    );
    fs::write(root.join("second/package.xml"), "<package><name>broken").unwrap();
    assert!(rosm_workspace::Workspace::open(&root).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn ignored_outputs_and_directory_symlinks_do_not_discover_extra_packages() {
    let root = std::env::temp_dir().join(format!("rosm-workspace-ignore-{}", std::process::id()));
    for name in ["src/current", "install/old", "ignored/hidden"] {
        fs::create_dir_all(root.join(name)).unwrap();
        fs::write(
            root.join(name).join("package.xml"),
            "<package><name>only_package</name><version>1</version></package>",
        )
        .unwrap();
    }
    fs::write(root.join("ignored/COLCON_IGNORE"), "").unwrap();
    std::os::unix::fs::symlink(root.join("src"), root.join("cycle")).unwrap();
    assert_eq!(
        rosm_workspace::Workspace::open(&root)
            .unwrap()
            .packages
            .len(),
        1
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn selected_worker_root_survives_preparation_build_reopen_and_private_launch() {
    use rosm_runtime::{
        context::{self, Discovery, Selection},
        protocol::RunIdentity,
    };
    use std::{
        os::unix::fs::{PermissionsExt, symlink},
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };
    let root = std::env::temp_dir().join(format!(
        "rosm-workspace-assets-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(root.join("workspace/src/pkg")).unwrap();
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("workspace/src/pkg/package.xml"),"<package><name>pkg</name><version>1</version><export><build_type>ament_python</build_type></export></package>").unwrap();
    fs::write(
        root.join("workspace/program.py"),
        "# not executed by preview",
    )
    .unwrap();
    for dir in [
        "assets/workers",
        "assets/scripts",
        "assets/runtime-inputs",
        "prefix/bin",
        "prefix/conda-meta",
        "prefix/lib/python3.12/site-packages/rclpy",
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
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
    fs::write(root.join("runtime.lock"), "version: 6\n").unwrap();
    let selection = Selection {
        runtime_prefix: root.join("prefix"),
        runtime_lock: root.join("runtime.lock"),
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
    let workspace = rosm_workspace::Workspace::open(root.join("workspace")).unwrap();
    assert!(
        workspace
            .prepare_with_repository(selection.clone(), Some(std::path::Path::new("relative")))
            .unwrap_err()
            .contains("absolute")
    );
    assert!(
        workspace
            .prepare_with_repository(selection.clone(), Some(&root.join("missing")))
            .unwrap_err()
            .contains("asset")
    );
    let prepared = workspace
        .prepare_with_repository(selection, Some(&root.join("assets")))
        .unwrap();
    assert_eq!(prepared.repository(), root.join("assets"));
    let supervisor = root.join("capture-supervisor");
    fs::write(&supervisor,"#!/usr/bin/python3\nimport sys,pathlib\npathlib.Path(__file__).with_name('selected-launch.json').write_text(sys.stdin.readline())\n").unwrap();
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    let mut operation = prepared
        .start_build(&supervisor, &root.join("build"))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while !operation.poll().unwrap().finished {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    let launch: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("selected-launch.json")).unwrap()).unwrap();
    // A build is an owned run too: it gets the same HOME (#129).
    let home = root.join("workspace/.rosm/home");
    let build: serde_json::Value = serde_json::from_str(
        launch["environment"]["ROSM_WORKSPACE_COMMAND"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        build["environment"]["HOME"],
        home.to_string_lossy().as_ref()
    );
    assert!(home.is_dir());
    fs::remove_dir(&home).unwrap();
    assert_eq!(
        launch["args"][2],
        root.join("assets/workers/workspace_operation.py")
            .to_string_lossy()
            .as_ref()
    );
    fs::create_dir(root.join("build/install")).unwrap();
    let mut built_selection = prepared.selection().clone();
    built_selection
        .overlays
        .insert(0, root.join("build/install"));
    let resolved = context::resolve(built_selection).unwrap();
    fs::write(
        root.join("build/built-context.json"),
        serde_json::to_vec(&resolved).unwrap(),
    )
    .unwrap();
    fs::write(root.join("build/exit.json"), r#"{"returncode":0}"#).unwrap();
    let built = prepared.open_build(&root.join("build")).unwrap();
    assert_eq!(built.repository(), prepared.repository());
    let preview = built
        .python_preview(
            &root.join("workspace/program.py"),
            &[],
            RunIdentity {
                id: "fixture".into(),
                generation: 1,
            },
            &root.join("run"),
        )
        .unwrap();
    assert_eq!(
        preview.args[3],
        root.join("assets/workers/workspace_program.py")
            .to_string_lossy()
            .as_ref()
    );
    // Every owned run gets `HOME` under the workspace's `.rosm/` and nothing
    // else ambient (#129); the folder exists once the run has started.
    assert_eq!(preview.environment["HOME"], home.to_string_lossy().as_ref());
    assert!(!preview.environment.contains_key("USER"));
    assert!(!home.exists(), "the preview starts nothing");
    let mut run = built
        .launch_python(
            &root.join("workspace/program.py"),
            &[],
            RunIdentity {
                id: "fixture".into(),
                generation: 1,
            },
            &supervisor,
            &root.join("run"),
        )
        .unwrap();
    assert!(home.is_dir());
    let deadline = Instant::now() + Duration::from_secs(3);
    while !run.poll().unwrap().finished {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    let launch: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("selected-launch.json")).unwrap()).unwrap();
    assert_eq!(
        launch["environment"]["HOME"],
        home.to_string_lossy().as_ref()
    );
    let program: serde_json::Value = serde_json::from_str(
        launch["environment"]["ROSM_WORKSPACE_COMMAND"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        program["environment"]["HOME"],
        home.to_string_lossy().as_ref()
    );
    drop(run);
    fs::remove_file(root.join("assets/workers/workspace_program.py")).unwrap();
    assert!(
        built
            .python_preview(
                &root.join("workspace/program.py"),
                &[],
                RunIdentity {
                    id: "fixture-2".into(),
                    generation: 1
                },
                &root.join("run-2")
            )
            .unwrap_err()
            .contains("asset")
    );
    drop(operation);
    fs::remove_dir_all(root).unwrap();
}

/// The program wrapper reports each node the program's own process creates
/// beside its context, so the window owns it by that word (#162).
#[test]
fn the_program_wrapper_reports_the_nodes_the_program_creates() {
    let root = std::env::temp_dir().join(format!("rosm-program-nodes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let rclpy = root.join("prefix/lib/python3.12/site-packages/rclpy");
    fs::create_dir_all(&rclpy).unwrap();
    fs::create_dir_all(root.join("evidence")).unwrap();
    fs::write(rclpy.join("__init__.py"), "").unwrap();
    // A stand-in for rclpy's Node, which remaps and qualifies its name.
    fs::write(
        rclpy.join("node.py"),
        "class Node:\n    def __init__(self, name, namespace='/'):\n        self.name = namespace.rstrip('/') + '/' + name\n    def get_fully_qualified_name(self):\n        return self.name\n",
    )
    .unwrap();
    fs::write(
        root.join("program.py"),
        "import rclpy.node\nclass Driver(rclpy.node.Node):\n    pass\nDriver('turtle_driver')\nrclpy.node.Node('helper', namespace='/tools')\n",
    )
    .unwrap();
    let context = root.join("evidence/context.json");
    fs::write(
        &context,
        serde_json::to_vec(&serde_json::json!({
            "selection": {"runtime_prefix": root.join("prefix"), "overlays": []},
            "effective": {"runtime_artifacts": {}, "overlays": []},
        }))
        .unwrap(),
    )
    .unwrap();
    let worker =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workers/workspace_program.py");
    let output = Command::new("python3")
        .args(["-I", "-B"])
        .arg(worker)
        .arg(&context)
        .arg(root.join("program.py"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(
            root.join("evidence")
                .join(rosm_workspace::PROGRAM_NODES_FILE)
        )
        .unwrap(),
        "\"/turtle_driver\"\n\"/tools/helper\"\n"
    );
    fs::remove_dir_all(root).unwrap();
}
