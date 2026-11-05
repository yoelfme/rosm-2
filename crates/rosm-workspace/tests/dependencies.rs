//! The dependency tag rule, the RoboStack name rule and the missing
//! dependency lines the Packages view and the Build refusal share (#120).
use rosm_workspace::{
    MissingDependencies, Workspace, dependency_keys, manifest_path, robostack_name,
};
use std::{fs, path::PathBuf};

fn fixture(name: &str, manifest: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("rosm-dependencies-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src/pkg")).unwrap();
    fs::write(root.join("src/pkg/package.xml"), manifest).unwrap();
    root
}

/// The published fsm_demo manifest: an `exec_depend` on `turtlesim` and a
/// `test_depend` on `python3-pytest`.
const FSM_DEMO: &str = "<package format=\"3\"><name>fsm_demo</name><version>0.0.0</version>\
<depend>rclpy</depend><exec_depend>turtlesim</exec_depend><build_depend>ament_cmake</build_depend>\
<build_export_depend>std_msgs</build_export_depend><buildtool_depend>ament_python</buildtool_depend>\
<test_depend>ament_flake8</test_depend><test_depend>python3-pytest</test_depend><doc_depend>doxygen</doc_depend>\
<export><build_type>ament_python</build_type></export></package>";

#[test]
fn blocking_tags_are_dependencies_and_exec_test_or_doc_tags_are_warnings() {
    let root = fixture("tags", FSM_DEMO);
    let workspace = Workspace::open(&root).unwrap();
    let package = &workspace.packages[0];
    assert_eq!(
        package.dependencies,
        ["ament_cmake", "ament_python", "rclpy", "std_msgs"]
    );
    assert_eq!(
        package.warning_dependencies,
        ["ament_flake8", "doxygen", "python3-pytest", "turtlesim"]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_ros_package_key_maps_to_its_robostack_name_and_a_system_key_to_none() {
    assert_eq!(
        robostack_name("turtlesim").as_deref(),
        Some("ros-jazzy-turtlesim")
    );
    assert_eq!(
        robostack_name("ros_gz_sim").as_deref(),
        Some("ros-jazzy-ros-gz-sim")
    );
    assert_eq!(robostack_name("python3-pytest"), None);
    assert_eq!(robostack_name("libboost-dev"), None);
    assert_eq!(robostack_name("Turtlesim"), None);
    assert_eq!(robostack_name(""), None);
}

/// An inert runtime prefix that passes `context::resolve`, worker stubs and a
/// selection file; nothing in it is executed.
fn inert_selection(root: &std::path::Path) -> rosm_runtime::context::Selection {
    use std::os::unix::fs::symlink;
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
        fs::write(root.join("assets/workers").join(name), "# stub").unwrap();
    }
    symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
    fs::write(root.join("prefix/bin/colcon"), "# stub").unwrap();
    fs::write(root.join("prefix/lib/librmw_fastrtps_cpp.dylib"), "inert").unwrap();
    fs::write(root.join("runtime.lock"), "version: 6\n").unwrap();
    rosm_runtime::context::Selection {
        runtime_prefix: root.join("prefix"),
        runtime_lock: root.join("runtime.lock"),
        overlays: vec![],
        domain: 86,
        discovery: rosm_runtime::context::Discovery {
            range: "LOCALHOST".into(),
            static_peers: vec![],
        },
        cwd: root.to_path_buf(),
        context_generation: 1,
        run: None,
    }
}

#[test]
fn a_missing_blocking_dependency_is_refused_with_the_manifest_and_a_missing_test_dependency_builds()
{
    let root = fixture(
        "refusal",
        "<package><name>pkg</name><version>1</version><depend>turtlesim</depend>\
<test_depend>python3-pytest</test_depend><export><build_type>ament_python</build_type></export></package>",
    );
    let root = fs::canonicalize(root).unwrap();
    let selection = inert_selection(&root);
    let selection_file = root.join("runtime.json");
    fs::write(&selection_file, serde_json::to_vec(&selection).unwrap()).unwrap();
    let workspace = Workspace::open(&root).unwrap();
    assert_eq!(
        workspace.missing_dependencies(&[root.join("prefix")]),
        [MissingDependencies {
            package: "pkg".into(),
            blocking: vec!["turtlesim".into()],
            warning: vec!["python3-pytest".into()],
        }]
    );
    // No pixi.toml beside the selection: the refusal says so.
    assert_eq!(manifest_path(&selection_file), None);
    let refused = workspace
        .prepare_with_manifest(selection.clone(), Some(&root.join("assets")), None)
        .unwrap_err();
    assert_eq!(
        refused,
        "dependency turtlesim required by pkg is unavailable in the selected environment; provision it explicitly before building; no manifest"
    );
    fs::write(root.join("pixi.toml"), "[workspace]\n").unwrap();
    let manifest = manifest_path(&selection_file);
    assert_eq!(manifest.as_deref(), Some(root.join("pixi.toml").as_path()));
    let refused = workspace
        .prepare_with_manifest(
            selection.clone(),
            Some(&root.join("assets")),
            manifest.as_deref(),
        )
        .unwrap_err();
    assert_eq!(
        refused,
        format!(
            "dependency turtlesim required by pkg is unavailable in the selected environment; provision it explicitly before building; manifest {}",
            root.join("pixi.toml").display()
        )
    );
    // turtlesim in the ament index: only the test dependency is missing and
    // the preparation succeeds.
    let index = root.join("prefix/share/ament_index/resource_index/packages");
    fs::create_dir_all(&index).unwrap();
    fs::write(index.join("turtlesim"), "").unwrap();
    assert_eq!(
        workspace.missing_dependencies(&[root.join("prefix")]),
        [MissingDependencies {
            package: "pkg".into(),
            blocking: vec![],
            warning: vec!["python3-pytest".into()],
        }]
    );
    workspace
        .prepare_with_manifest(selection, Some(&root.join("assets")), manifest.as_deref())
        .unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_exec_depend_key_warns_unless_a_build_time_tag_also_names_it() {
    assert_eq!(
        dependency_keys([
            ("exec_depend", "both"),
            ("build_depend", "both"),
            ("exec_depend", "exec_only"),
            ("test_depend", "test_only"),
            ("doc_depend", "doc_only"),
            ("depend", "built"),
            ("buildtool_export_depend", "tool"),
        ]),
        (
            vec!["both".into(), "built".into(), "tool".into()],
            vec!["doc_only".into(), "exec_only".into(), "test_only".into()]
        )
    );
}

/// #308: a missing `exec_depend` key is a warning line and the preparation
/// goes through, as with colcon.
#[test]
fn a_missing_exec_depend_only_warns_and_the_preparation_goes_through() {
    let root = fixture(
        "exec",
        "<package><name>pkg</name><version>1</version><exec_depend>custom_robots</exec_depend>\
<exec_depend>python3-numpy</exec_depend><export><build_type>ament_python</build_type></export></package>",
    );
    let root = fs::canonicalize(root).unwrap();
    let selection = inert_selection(&root);
    let workspace = Workspace::open(&root).unwrap();
    assert_eq!(
        workspace.missing_dependencies(&[root.join("prefix")]),
        [MissingDependencies {
            package: "pkg".into(),
            blocking: vec![],
            warning: vec!["custom_robots".into(), "python3-numpy".into()],
        }]
    );
    workspace
        .prepare_with_manifest(selection, Some(&root.join("assets")), None)
        .unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_workspaces_document_describes_the_tag_rule() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development/workspaces.md");
    let document = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    for phrase in [
        "`depend`, `build_depend`, `build_export_depend` and the buildtool tags",
        "`exec_depend`, `test_depend` or `doc_depend`",
        "`dependency_keys`",
        "`robostack_name`",
        "`ros-jazzy-`",
        "`python3-pytest`",
        "`pixi.toml` beside the selected `runtime.json`",
        "no manifest",
    ] {
        assert!(document.contains(phrase), "the document names {phrase:?}");
    }
}
