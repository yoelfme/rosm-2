//! Entry points in the Packages view (#82): the strings the view builds from
//! an entry point, and the select command driven through the controller with
//! a scripted supervisor.
use rosm_workbench::{
    backend::{Command, Controller, Startup},
    state::{
        NO_ENTRY_POINTS, SELECTED_PROGRAM, SelectedEntryPoint, WorkbenchState, entry_point_row,
        launch_argument_row,
    },
};
use rosm_workspace::{EntryPoint, EntryPointKind, LaunchArgument};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn fixture() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "rosm-entry-points-{}-{}-{}",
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
            "owned={} diagnostic={:?} entrypoint={:?}",
            state.owned.display(),
            state.diagnostic,
            state.entrypoint
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// The entry points the snapshot carries for a package, or none before the
/// workspace is open.
fn entry_points(state: &WorkbenchState, package: &str) -> Vec<EntryPoint> {
    state
        .workspace
        .as_ref()
        .and_then(|workspace| workspace["packages"].as_array())
        .and_then(|packages| packages.iter().find(|p| p["name"] == package))
        .map(|p| serde_json::from_value(p["entry_points"].clone()).unwrap())
        .unwrap_or_default()
}

const MANIFEST: &str = "<package format=\"3\"><name>fixture</name><version>0.1.0</version><export><build_type>ament_python</build_type></export></package>";

/// A workspace with one package that declares one console script and one
/// Python launch file with two arguments.
fn workspace_fixture(root: &Path) -> PathBuf {
    let workspace = root.join("workspace");
    let package = workspace.join("src/fixture");
    write(&package.join("package.xml"), MANIFEST);
    write(
        &package.join("setup.py"),
        "raise RuntimeError('MUST NOT EXECUTE')\nsetup(entry_points={'console_scripts': ['talker = fixture.talker:main']})\n",
    );
    write(&package.join("fixture/talker.py"), "# not executed\n");
    write(
        &package.join("launch/demo.launch.py"),
        "raise RuntimeError('MUST NOT EXECUTE')\nDeclareLaunchArgument('rate', default_value='10', description='Publish rate')\nDeclareLaunchArgument('robot', description='Robot name')\n",
    );
    write(&root.join("outside.py"), "# outside the workspace\n");
    workspace
}

mod rows {
    use super::*;

    fn entry(kind: EntryPointKind, name: &str) -> EntryPoint {
        EntryPoint {
            kind,
            name: name.into(),
            path: PathBuf::from("/workspace/src/fixture").join(name),
            arguments: Vec::new(),
            unselectable: None,
            note: None,
        }
    }

    #[test]
    fn a_row_names_the_entry_point_and_its_kind() {
        let row = entry_point_row(&entry(EntryPointKind::ConsoleScript, "talker"));
        assert_eq!(row.label, "talker, console script");
        assert!(row.selectable);
        assert_eq!(row.reason, None);
        assert_eq!(
            entry_point_row(&entry(EntryPointKind::LaunchFile, "demo.launch.py")).label,
            "demo.launch.py, launch file"
        );
        assert_eq!(
            entry_point_row(&entry(EntryPointKind::Executable, "tool")).label,
            "tool, executable"
        );
    }

    #[test]
    fn an_unselectable_entry_point_keeps_its_reason_and_note() {
        let mut listener = entry(EntryPointKind::ConsoleScript, "listener");
        listener.unselectable = Some("Module file not found: fixture/listener.py".into());
        let row = entry_point_row(&listener);
        assert!(!row.selectable);
        assert_eq!(
            row.reason.as_deref(),
            Some("Module file not found: fixture/listener.py")
        );
        let mut dynamic = entry(EntryPointKind::LaunchFile, "dynamic.launch.py");
        dynamic.note = Some(rosm_workspace::ARGUMENTS_NOT_READABLE.into());
        let row = entry_point_row(&dynamic);
        assert!(row.selectable);
        assert_eq!(
            row.note.as_deref(),
            Some("Arguments not readable without running the launch file")
        );
    }

    #[test]
    fn a_launch_argument_row_shows_the_default_or_required_and_the_description() {
        assert_eq!(
            launch_argument_row(&LaunchArgument {
                name: "rate".into(),
                default: Some("10".into()),
                description: Some("Publish rate".into()),
                choices: Vec::new(),
            }),
            "rate, default 10, Publish rate"
        );
        assert_eq!(
            launch_argument_row(&LaunchArgument {
                name: "robot".into(),
                default: None,
                description: None,
                choices: Vec::new(),
            }),
            "robot, required"
        );
    }

    #[test]
    fn the_view_strings_are_fixed_and_the_development_document_records_them() {
        assert_eq!(NO_ENTRY_POINTS, "No entry points declared");
        assert_eq!(SELECTED_PROGRAM, "Selected program");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for phrase in [
            NO_ENTRY_POINTS,
            SELECTED_PROGRAM,
            rosm_workspace::ENTRY_POINTS_NOT_READABLE,
            rosm_workspace::ARGUMENTS_NOT_READABLE,
            "Choose a program inside this workspace",
            "console script",
            "launch file",
            "executable",
            "required",
        ] {
            assert!(document.contains(phrase), "the document names {phrase:?}");
        }
    }

    #[test]
    fn selection_is_disabled_while_the_workbench_is_busy() {
        let mut state = WorkbenchState::default();
        let talker = entry(EntryPointKind::ConsoleScript, "talker");
        assert!(state.can_select_entry_point(&talker));
        state.owned = rosm_workbench::state::OwnedRun::Building;
        assert!(!state.can_select_entry_point(&talker));
    }
}

#[test]
fn selecting_a_launch_file_sets_the_program_and_its_arguments() {
    let root = fixture();
    let workspace = workspace_fixture(&root);
    let controller = Controller::start(Startup {
        workspace: Some(workspace.clone()),
        ..Default::default()
    });
    let state = wait_for(&controller, |state| {
        !entry_points(state, "fixture").is_empty()
    });
    let listed = entry_points(&state, "fixture");
    assert_eq!(
        listed
            .iter()
            .map(|e| (e.kind, e.name.as_str()))
            .collect::<Vec<_>>(),
        [
            (EntryPointKind::ConsoleScript, "talker"),
            (EntryPointKind::LaunchFile, "demo.launch.py"),
        ]
    );
    assert!(state.entrypoint.is_none() && state.launch_arguments.is_empty());
    controller.send(Command::SelectEntryPoint {
        package: "fixture".into(),
        name: "demo.launch.py".into(),
    });
    let state = wait_for(&controller, |state| state.entrypoint.is_some());
    assert_eq!(
        state.entrypoint.as_deref(),
        Some(
            workspace
                .join("src/fixture/launch/demo.launch.py")
                .to_str()
                .unwrap()
        )
    );
    assert_eq!(
        state.selected_entry_point,
        Some(SelectedEntryPoint {
            package: "fixture".into(),
            name: "demo.launch.py".into(),
        })
    );
    assert_eq!(state.launch_arguments.len(), 2);
    assert_eq!(state.launch_arguments[0].name, "rate");
    assert_eq!(state.launch_arguments[0].default.as_deref(), Some("10"));
    assert_eq!(state.launch_arguments[1].name, "robot");
    assert!(state.launch_arguments[1].is_required());
    assert_eq!(state.diagnostic, None);
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn selecting_a_console_script_before_a_build_resolves_to_its_module_file() {
    let root = fixture();
    let workspace = workspace_fixture(&root);
    let controller = Controller::start(Startup {
        workspace: Some(workspace.clone()),
        ..Default::default()
    });
    wait_for(&controller, |state| {
        !entry_points(state, "fixture").is_empty()
    });
    controller.send(Command::SelectEntryPoint {
        package: "fixture".into(),
        name: "talker".into(),
    });
    let state = wait_for(&controller, |state| state.entrypoint.is_some());
    assert_eq!(
        state.entrypoint.as_deref(),
        Some(
            workspace
                .join("src/fixture/fixture/talker.py")
                .to_str()
                .unwrap()
        )
    );
    assert!(state.launch_arguments.is_empty());
    assert_eq!(
        state.selected_entry_point.as_ref().map(|s| s.name.as_str()),
        Some("talker")
    );
    // An unknown entry name is refused and the selection stays.
    controller.send(Command::SelectEntryPoint {
        package: "fixture".into(),
        name: "missing".into(),
    });
    let state = wait_for(&controller, |state| state.diagnostic.is_some());
    assert_eq!(
        state.diagnostic.as_deref(),
        Some("No entry point missing in package fixture")
    );
    assert_eq!(
        state.selected_entry_point.as_ref().map(|s| s.name.as_str()),
        Some("talker")
    );
    // The file command keeps its boundary and its message, and a file inside
    // the workspace clears the entry point selection.
    controller.send(Command::SelectProgram(root.join("outside.py")));
    let state = wait_for(&controller, |state| {
        state.diagnostic.as_deref() == Some("Choose a program inside this workspace")
    });
    assert_eq!(
        state.entrypoint.as_deref(),
        Some(
            workspace
                .join("src/fixture/fixture/talker.py")
                .to_str()
                .unwrap()
        )
    );
    controller.send(Command::SelectProgram(
        workspace.join("src/fixture/launch/demo.launch.py"),
    ));
    let state = wait_for(&controller, |state| state.selected_entry_point.is_none());
    assert_eq!(
        state.entrypoint.as_deref(),
        Some(
            workspace
                .join("src/fixture/launch/demo.launch.py")
                .to_str()
                .unwrap()
        )
    );
    assert!(state.launch_arguments.is_empty());
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// A prepared workspace with an inert runtime prefix and a scripted
/// supervisor whose build installs `talker` and `extra` under the package's
/// install directory. Evidence stays inside the workspace so the installed
/// executables are programs inside it.
fn build_fixture() -> (PathBuf, Startup) {
    let root = fixture();
    let workspace = workspace_fixture(&root);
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
        write(
            &root.join("assets/workers").join(helper),
            "# selected fixture asset\n",
        );
    }
    symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
    write(&root.join("prefix/bin/colcon"), "# not executed\n");
    write(
        &root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        "inert metadata; not loaded\n",
    );
    write(&root.join("runtime.lock"), "version: 6\n");
    let selection = root.join("selection.json");
    write(&selection, &serde_json::json!({"runtime_prefix":root.join("prefix"),"runtime_lock":root.join("runtime.lock"),"overlays":[],"domain":86,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":workspace,"context_generation":1,"run":null}).to_string());
    let supervisor = root.join("supervisor");
    write(
        &supervisor,
        r#"#!/usr/bin/python3
import json,pathlib,sys
launch=json.loads(sys.stdin.readline());directory=pathlib.Path(sys.argv[2]).parent
for name in ['stdout.log','stderr.log']: (directory/name).write_text('')
installed=directory/'install/lib/fixture';installed.mkdir(parents=True)
for name in ['talker','extra']:
 path=installed/name;path.write_text('#!/usr/bin/env python3\n');path.chmod(0o755)
temporary=directory/'exit.pending';temporary.write_text('{"returncode":0}');temporary.rename(directory/'exit.json')
for line in sys.stdin:
 if json.loads(line)['type']=='stop': break
"#,
    );
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    let startup = Startup {
        workspace: Some(workspace.clone()),
        selection: Some(selection),
        repository: Some(root.join("assets")),
        supervisor: Some(supervisor),
        evidence_root: Some(workspace.join(".rosm/runs")),
        ..Default::default()
    };
    (root, startup)
}

/// The window proof of #216 (ticket #221): with the run records outside the
/// workspace, a console script a build installed resolves into the evidence
/// root, and selecting it in Packages must still take.
#[test]
fn an_installed_console_script_is_selectable_when_the_evidence_root_is_outside_the_workspace() {
    let (root, mut startup) = build_fixture();
    startup.evidence_root = Some(root.join("runs"));
    let controller = Controller::start(startup);
    wait_for(&controller, |state| {
        state.preview.is_some() && !entry_points(state, "fixture").is_empty()
    });
    controller.send(Command::Build);
    wait_for(&controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::SelectEntryPoint {
        package: "fixture".into(),
        name: "talker".into(),
    });
    // Wait for the run preview too: the workspace refuses the script after the
    // selection is shown (#273).
    let state = wait_for(&controller, |state| {
        state.diagnostic.is_some()
            || state.preview.as_ref().is_some_and(|preview| {
                preview["program"]["command"]["args"][5]
                    .as_str()
                    .is_some_and(|script| script.ends_with("install/lib/fixture/talker"))
            })
    });
    assert_eq!(state.diagnostic, None);
    let installed = state.entrypoint.as_deref().map(Path::new).unwrap();
    assert!(
        installed.starts_with(root.join("runs"))
            && installed.ends_with("install/lib/fixture/talker"),
        "{}",
        installed.display()
    );
    drop(controller);
    for attempt in 0.. {
        match fs::remove_dir_all(&root) {
            Ok(()) => break,
            Err(_) if attempt < 20 => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(error) => panic!("{error}"),
        }
    }
}

#[test]
fn a_successful_build_lists_installed_executables_and_keeps_the_selection() {
    let (root, startup) = build_fixture();
    let workspace = root.join("workspace");
    let controller = Controller::start(startup);
    wait_for(&controller, |state| {
        state.preview.is_some() && !entry_points(state, "fixture").is_empty()
    });
    controller.send(Command::SelectEntryPoint {
        package: "fixture".into(),
        name: "talker".into(),
    });
    let state = wait_for(&controller, |state| state.entrypoint.is_some());
    assert_eq!(
        state.entrypoint.as_deref(),
        Some(
            workspace
                .join("src/fixture/fixture/talker.py")
                .to_str()
                .unwrap()
        )
    );
    assert!(
        entry_points(&state, "fixture")
            .iter()
            .all(|e| e.kind != EntryPointKind::Executable)
    );
    controller.send(Command::Build);
    let state = wait_for(&controller, |state| !state.is_busy() && state.build_ready);
    let listed = entry_points(&state, "fixture");
    assert_eq!(
        listed
            .iter()
            .map(|e| (e.kind, e.name.as_str()))
            .collect::<Vec<_>>(),
        [
            (EntryPointKind::ConsoleScript, "talker"),
            (EntryPointKind::LaunchFile, "demo.launch.py"),
            (EntryPointKind::Executable, "extra"),
        ]
    );
    let installed = listed[0].path.clone();
    assert!(installed.starts_with(&workspace) && installed.ends_with("install/lib/fixture/talker"));
    assert_eq!(
        state.selected_entry_point,
        Some(SelectedEntryPoint {
            package: "fixture".into(),
            name: "talker".into(),
        })
    );
    assert_eq!(state.entrypoint.as_deref(), installed.to_str());
    assert_eq!(
        state.preview.as_ref().unwrap()["program"]["command"]["args"][5],
        installed.to_str().unwrap()
    );
    drop(controller);
    // The dropped controller does not join its workers, so a late write can
    // refill a folder while it is removed: retry for a short time.
    for attempt in 0.. {
        match fs::remove_dir_all(&root) {
            Ok(()) => break,
            Err(_) if attempt < 20 => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(error) => panic!("{error}"),
        }
    }
}
