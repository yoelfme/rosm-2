//! Missing-dependency lines on the package row (#120): the strings the
//! Packages view builds from a package's missing keys, the document that
//! records them, and the refusal and the rows driven through the controller.
use rosm_workbench::{
    backend::{Command, Controller, Startup},
    state::{WorkbenchState, missing_dependency_rows},
};
use rosm_workspace::MissingDependencies;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn missing(blocking: &[&str], warning: &[&str]) -> MissingDependencies {
    MissingDependencies {
        package: "fsm_demo".into(),
        blocking: blocking.iter().map(|s| s.to_string()).collect(),
        warning: warning.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn a_missing_blocking_key_names_the_manifest_and_the_robostack_name_when_it_has_one() {
    assert_eq!(
        missing_dependency_rows(
            &missing(&["python3-pytest", "turtlesim"], &[]),
            Some(Path::new("/ws/pixi.toml"))
        ),
        [
            "Missing dependency python3-pytest, manifest /ws/pixi.toml",
            "Missing dependency turtlesim, ros-jazzy-turtlesim, manifest /ws/pixi.toml",
        ]
    );
    assert_eq!(
        missing_dependency_rows(&missing(&["turtlesim"], &[]), None),
        ["Missing dependency turtlesim, ros-jazzy-turtlesim, no manifest"]
    );
}

#[test]
fn a_missing_test_or_doc_key_is_one_warning_line_and_nothing_missing_is_no_line() {
    assert_eq!(
        missing_dependency_rows(&missing(&[], &["python3-pytest"]), None),
        ["Warning: exec, test or doc dependency python3-pytest is not in the environment"]
    );
    assert!(missing_dependency_rows(&missing(&[], &[]), None).is_empty());
}

#[test]
fn the_development_document_records_the_row_strings_and_the_refusal_sentence() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/workbench.md");
    let document = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let (_, rest) = document
        .split_once("## Packages view and entry points")
        .expect("a Packages view section");
    let section = rest.split("\n## ").next().unwrap();
    for phrase in [
        "| Missing dependency {key}, {RoboStack name}, manifest {path} |",
        "| Warning: exec, test or doc dependency {key} is not in the environment |",
        rosm_workspace::NO_MANIFEST,
        "dependency {key} required by {package} is unavailable in the selected environment; provision it explicitly before building; manifest {path}",
        "`missing_dependency_rows`",
        "`exec_depend`",
        "`test_depend`",
        "`doc_depend`",
        "static-text",
    ] {
        assert!(section.contains(phrase), "the document names {phrase:?}");
    }
    assert!(WorkbenchState::default().missing_dependencies.is_empty());
}

fn fixture() -> PathBuf {
    // The counter keeps parallel tests apart: macOS clocks tick in microseconds (#261).
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "rosm-dependencies-{}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    fs::canonicalize(path).unwrap()
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn wait_for(
    controller: &Controller,
    predicate: impl Fn(&WorkbenchState) -> bool,
) -> WorkbenchState {
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let state = controller.snapshot();
        if predicate(&state) {
            return state;
        }
        assert!(
            Instant::now() < deadline,
            "diagnostic={:?} missing={:?} preview={}",
            state.diagnostic,
            state.missing_dependencies,
            state.preview.is_some()
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// A workspace whose one package needs `turtlesim` and tests with
/// `python3-pytest`, an inert runtime prefix with neither, a `pixi.toml`
/// beside the selection file, and a supervisor that is never reached.
fn refusal_fixture() -> (PathBuf, PathBuf, Startup) {
    let root = fixture();
    let workspace = root.join("workspace");
    write(
        &workspace.join("src/fsm_demo/package.xml"),
        "<package format=\"3\"><name>fsm_demo</name><version>0.0.0</version><depend>turtlesim</depend><test_depend>python3-pytest</test_depend><export><build_type>ament_python</build_type></export></package>",
    );
    for path in [
        "assets/workers",
        "assets/scripts",
        "assets/runtime-inputs",
        "prefix/bin",
        "prefix/conda-meta",
        "prefix/lib/python3.12/site-packages/rclpy",
    ] {
        fs::create_dir_all(root.join(path)).unwrap();
    }
    for helper in ["workspace_operation.py", "workspace_program.py"] {
        write(&root.join("assets/workers").join(helper), "# stub\n");
    }
    symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
    write(&root.join("prefix/bin/colcon"), "# not executed\n");
    write(
        &root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        "inert\n",
    );
    write(&root.join("env/runtime.lock"), "version: 6\n");
    write(&root.join("env/pixi.toml"), "[workspace]\n");
    let selection = root.join("env/runtime.json");
    write(&selection, &serde_json::json!({"runtime_prefix":root.join("prefix"),"runtime_lock":root.join("env/runtime.lock"),"overlays":[],"domain":86,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":workspace,"context_generation":1,"run":null}).to_string());
    let supervisor = root.join("supervisor");
    write(&supervisor, "#!/usr/bin/python3\nraise SystemExit(1)\n");
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    let startup = Startup {
        workspace: Some(workspace),
        selection: Some(selection.clone()),
        repository: Some(root.join("assets")),
        supervisor: Some(supervisor),
        evidence_root: Some(root.join("runs")),
        ..Default::default()
    };
    (root, selection, startup)
}

#[test]
fn a_missing_depend_is_refused_with_the_manifest_and_a_missing_test_depend_only_warns() {
    let (root, selection, startup) = refusal_fixture();
    let controller = Controller::start(startup);
    let state = wait_for(&controller, |state| {
        state
            .diagnostic
            .as_deref()
            .is_some_and(|d| d.starts_with("dependency "))
    });
    let manifest = root.join("env/pixi.toml");
    assert_eq!(state.manifest_path.as_deref(), manifest.to_str());
    assert_eq!(
        state.missing_dependencies,
        [MissingDependencies {
            package: "fsm_demo".into(),
            blocking: vec!["turtlesim".into()],
            warning: vec!["python3-pytest".into()],
        }]
    );
    assert_eq!(
        missing_dependency_rows(&state.missing_dependencies[0], Some(&manifest)),
        [
            format!(
                "Missing dependency turtlesim, ros-jazzy-turtlesim, manifest {}",
                manifest.display()
            ),
            "Warning: exec, test or doc dependency python3-pytest is not in the environment".into(),
        ]
    );
    assert_eq!(
        state.diagnostic.as_deref(),
        Some(
            format!(
                "dependency turtlesim required by fsm_demo is unavailable in the selected environment; provision it explicitly before building; manifest {}",
                manifest.display()
            )
            .as_str()
        )
    );
    assert!(state.preview.is_none());
    // turtlesim provided by the prefix: only the warning stays and the
    // preparation goes through.
    write(
        &root.join("prefix/share/ament_index/resource_index/packages/turtlesim"),
        "",
    );
    controller.send(Command::SelectRuntime(selection));
    let state = wait_for(&controller, |state| state.preview.is_some());
    assert_eq!(
        state.missing_dependencies,
        [MissingDependencies {
            package: "fsm_demo".into(),
            blocking: vec![],
            warning: vec!["python3-pytest".into()],
        }]
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// #105: a refused preparation of the newly opened workspace still replaces
/// the Runs rows with that workspace's records, here none.
#[test]
fn opening_a_workspace_whose_preparation_is_refused_shows_its_own_runs() {
    let (root, _selection, mut startup) = refusal_fixture();
    let first = root.join("first");
    write(
        &first.join("src/plain/package.xml"),
        "<package format=\"3\"><name>plain</name><version>0.0.0</version><export><build_type>ament_python</build_type></export></package>",
    );
    write(
        &first.join(".rosm/runs/run-first/workbench-run.json"),
        "{\"id\":\"run-first\",\"status\":\"stopped\",\"historical\":true}",
    );
    let second = startup.workspace.replace(first).unwrap();
    startup.evidence_root = None;
    let controller = Controller::start(startup);
    wait_for(&controller, |state| {
        state.runs.iter().any(|run| run["id"] == "run-first")
    });
    controller.send(Command::Open(second));
    let state = wait_for(&controller, |state| {
        state
            .diagnostic
            .as_deref()
            .is_some_and(|d| d.starts_with("dependency "))
    });
    assert!(state.runs.is_empty(), "{:?}", state.runs);
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// #274: a selection whose prefix is not installed yet is refused with the
/// action that installs it, not the preparation's raw `os error 2`; without a
/// manifest the banner names the prefix install instead.
#[test]
fn a_runtime_not_installed_yet_says_to_press_install_packages() {
    use rosm_workbench::state::{NOT_INSTALLED_NO_MANIFEST, NOT_INSTALLED_PRESS_INSTALL};
    let (root, selection, startup) = refusal_fixture();
    fs::remove_dir_all(root.join("prefix")).unwrap();
    let controller = Controller::start(startup);
    let state = wait_for(&controller, |state| {
        state.diagnostic.as_deref() == Some(NOT_INSTALLED_PRESS_INSTALL)
    });
    assert!(!state.environment.as_ref().unwrap().installed);
    assert!(state.install_button().is_some());
    fs::remove_file(root.join("env/pixi.toml")).unwrap();
    controller.send(Command::SelectRuntime(selection));
    let state = wait_for(&controller, |state| {
        state.diagnostic.as_deref() == Some(NOT_INSTALLED_NO_MANIFEST)
    });
    assert!(state.install_button().is_none());
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// #274: the Workbench tab names the repository the worker scripts come
/// from, so a window built in a worktree shows which checkout it reads.
#[test]
fn the_workbench_tab_names_the_worker_scripts_repository() {
    use rosm_workbench::{backend::WORKER_SCRIPTS_FROM, state::OutputSource};
    let (root, _selection, startup) = refusal_fixture();
    let controller = Controller::start(startup);
    let line = format!("{WORKER_SCRIPTS_FROM} {}", root.join("assets").display());
    wait_for(&controller, |state| {
        state
            .log
            .iter()
            .any(|l| l.source == OutputSource::Workbench && l.text == line)
    });
    drop(controller);
    fs::remove_dir_all(root).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/workbench.md");
    let document = fs::read_to_string(&path).unwrap();
    assert!(document.contains(&format!("`{WORKER_SCRIPTS_FROM} {{root}}`")));
}
