//! Entry point discovery reads package files as text. It never imports or
//! runs `setup.py`, a launch file or any other project code (#82).
use rosm_workspace::{EntryPointKind, Workspace};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const MANIFEST: &str = "<package format=\"3\"><name>fixture</name><version>0.1.0</version><export><build_type>ament_python</build_type></export></package>";

/// A fresh workspace root with one `ament_python` package named `fixture`.
fn workspace() -> (PathBuf, PathBuf) {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "rosm-entry-points-{}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let package = root.join("src/fixture");
    fs::create_dir_all(&package).unwrap();
    fs::write(package.join("package.xml"), MANIFEST).unwrap();
    let root = fs::canonicalize(root).unwrap();
    (root.clone(), root.join("src/fixture"))
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn names(workspace: &Workspace, kind: EntryPointKind) -> Vec<String> {
    workspace.packages[0]
        .entry_points
        .iter()
        .filter(|e| e.kind == kind)
        .map(|e| e.name.clone())
        .collect()
}

#[test]
fn a_setup_py_that_raises_at_import_still_gives_its_literal_console_scripts() {
    let (root, package) = workspace();
    write(
        &package.join("setup.py"),
        r#"
raise RuntimeError('MUST NOT EXECUTE')
from setuptools import setup
setup(
    name='fixture',
    entry_points={
        'console_scripts': [
            'talker = fixture.talker:main',
            "listener = fixture.listener:main",
        ],
    },
)
"#,
    );
    write(&package.join("fixture/talker.py"), "# never imported\n");
    let workspace = Workspace::open(&root).unwrap();
    let package_entry = &workspace.packages[0];
    assert_eq!(
        names(&workspace, EntryPointKind::ConsoleScript),
        ["listener", "talker"]
    );
    assert!(package_entry.notes.is_empty(), "{:?}", package_entry.notes);
    let talker = package_entry
        .entry_points
        .iter()
        .find(|e| e.name == "talker")
        .unwrap();
    assert_eq!(talker.path, package.join("fixture/talker.py"));
    assert_eq!(talker.unselectable, None);
    // The listener module does not exist, so it is listed but not selectable.
    let listener = package_entry
        .entry_points
        .iter()
        .find(|e| e.name == "listener")
        .unwrap();
    assert_eq!(listener.path, package.join("fixture/listener.py"));
    assert_eq!(
        listener.unselectable.as_deref(),
        Some("Module file not found: fixture/listener.py")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_setup_cfg_console_scripts_section_gives_its_entries() {
    let (root, package) = workspace();
    write(
        &package.join("setup.cfg"),
        "[metadata]\nname = fixture\n\n[options.entry_points]\nconsole_scripts =\n    beta = fixture.beta:main\n    alpha = fixture.alpha:run\n",
    );
    let workspace = Workspace::open(&root).unwrap();
    assert_eq!(
        names(&workspace, EntryPointKind::ConsoleScript),
        ["alpha", "beta"]
    );
    assert!(workspace.packages[0].notes.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_computed_entry_points_value_gives_the_not_readable_note_and_no_scripts() {
    let (root, package) = workspace();
    write(
        &package.join("setup.py"),
        "from setuptools import setup\nscripts = build_scripts()\nsetup(name='fixture', entry_points=scripts)\n",
    );
    let workspace = Workspace::open(&root).unwrap();
    assert!(names(&workspace, EntryPointKind::ConsoleScript).is_empty());
    assert_eq!(
        workspace.packages[0].notes,
        ["Entry points not readable without running setup.py"]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn launch_files_of_three_formats_give_their_arguments_defaults_and_descriptions() {
    let (root, package) = workspace();
    write(
        &package.join("launch/python.launch.py"),
        r#"
raise RuntimeError('MUST NOT EXECUTE')
from launch import LaunchDescription
from launch.actions import DeclareLaunchArgument

def generate_launch_description():
    return LaunchDescription([
        DeclareLaunchArgument('rate', default_value='10', description='Publish rate in hertz'),
        DeclareLaunchArgument(
            name="frame",
            default_value="base_link",
        ),
    ])
"#,
    );
    write(
        &package.join("launch/xml.launch.xml"),
        "<launch>\n  <arg name=\"world\" default=\"empty\" description=\"World file\"/>\n  <arg name=\"fixed\" value=\"1\"/>\n  <node pkg=\"fixture\" exec=\"talker\"/>\n</launch>\n",
    );
    write(
        &package.join("launch/yaml.launch.yaml"),
        "launch:\n- arg:\n    name: speed\n    default: \"0.5\"\n    description: Speed in metres per second\n- node:\n    pkg: fixture\n    exec: talker\n",
    );
    let workspace = Workspace::open(&root).unwrap();
    assert_eq!(
        names(&workspace, EntryPointKind::LaunchFile),
        ["python.launch.py", "xml.launch.xml", "yaml.launch.yaml"]
    );
    let entry = |name: &str| {
        workspace.packages[0]
            .entry_points
            .iter()
            .find(|e| e.name == name)
            .unwrap()
            .clone()
    };
    let python = entry("python.launch.py");
    assert_eq!(python.path, package.join("launch/python.launch.py"));
    assert_eq!(python.arguments.len(), 2);
    assert_eq!(python.arguments[0].name, "rate");
    assert_eq!(python.arguments[0].default.as_deref(), Some("10"));
    assert_eq!(
        python.arguments[0].description.as_deref(),
        Some("Publish rate in hertz")
    );
    assert_eq!(python.arguments[1].name, "frame");
    assert_eq!(python.arguments[1].default.as_deref(), Some("base_link"));
    assert_eq!(python.arguments[1].description, None);
    assert_eq!(python.note, None);
    let xml = entry("xml.launch.xml");
    assert_eq!(xml.arguments.len(), 1, "{:?}", xml.arguments);
    assert_eq!(xml.arguments[0].name, "world");
    assert_eq!(xml.arguments[0].default.as_deref(), Some("empty"));
    assert_eq!(xml.arguments[0].description.as_deref(), Some("World file"));
    let yaml = entry("yaml.launch.yaml");
    assert_eq!(yaml.arguments.len(), 1, "{:?}", yaml.arguments);
    assert_eq!(yaml.arguments[0].name, "speed");
    assert_eq!(yaml.arguments[0].default.as_deref(), Some("0.5"));
    assert_eq!(
        yaml.arguments[0].description.as_deref(),
        Some("Speed in metres per second")
    );
    assert!(workspace.packages[0].notes.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_python_launch_argument_without_a_default_is_required() {
    let (root, package) = workspace();
    write(
        &package.join("launch/required.launch.py"),
        "from launch.actions import DeclareLaunchArgument\nARGS = [DeclareLaunchArgument('robot', description='Robot name')]\n",
    );
    let workspace = Workspace::open(&root).unwrap();
    let entry = &workspace.packages[0].entry_points[0];
    assert_eq!(entry.arguments.len(), 1);
    assert_eq!(entry.arguments[0].name, "robot");
    assert_eq!(entry.arguments[0].default, None);
    assert!(entry.arguments[0].is_required());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_python_launch_file_without_literal_declarations_gives_the_not_readable_note() {
    let (root, package) = workspace();
    write(
        &package.join("launch/dynamic.launch.py"),
        "from launch.actions import DeclareLaunchArgument\nNAME = 'rate'\nARGS = [DeclareLaunchArgument(NAME, default_value=str(10))]\n",
    );
    let workspace = Workspace::open(&root).unwrap();
    let entry = &workspace.packages[0].entry_points[0];
    assert_eq!(entry.kind, EntryPointKind::LaunchFile);
    assert!(entry.arguments.is_empty());
    assert_eq!(
        entry.note.as_deref(),
        Some("Arguments not readable without running the launch file")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_install_path_lists_executables_once_and_resolves_console_scripts_to_them() {
    let (root, package) = workspace();
    write(
        &package.join("setup.py"),
        "from setuptools import setup\nsetup(entry_points={'console_scripts': ['talker = fixture.talker:main']})\n",
    );
    write(&package.join("fixture/talker.py"), "# source\n");
    let install = root.join("evidence/install");
    for name in ["talker", "extra_tool"] {
        let path = install.join("lib/fixture").join(name);
        write(&path, "#!/usr/bin/env python3\n");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    write(&install.join("lib/fixture/notes.txt"), "not executable\n");
    let source_only = Workspace::open(&root).unwrap();
    assert!(names(&source_only, EntryPointKind::Executable).is_empty());
    assert_eq!(
        source_only.packages[0].entry_points[0].path,
        package.join("fixture/talker.py")
    );
    let built = source_only.clone().with_install(Some(&install));
    let entries = &built.packages[0].entry_points;
    assert_eq!(
        entries
            .iter()
            .map(|e| (e.kind, e.name.as_str()))
            .collect::<Vec<_>>(),
        [
            (EntryPointKind::ConsoleScript, "talker"),
            (EntryPointKind::Executable, "extra_tool"),
        ]
    );
    assert_eq!(entries[0].path, install.join("lib/fixture/talker"));
    assert_eq!(entries[1].path, install.join("lib/fixture/extra_tool"));
    // Dropping the install path returns to the source resolution.
    let reopened = built.with_install(None);
    assert_eq!(
        reopened.packages[0].entry_points[0].path,
        package.join("fixture/talker.py")
    );
    assert!(names(&reopened, EntryPointKind::Executable).is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn entry_points_sort_by_kind_then_name_and_appear_in_inspect_output() {
    let (root, package) = workspace();
    write(
        &package.join("setup.py"),
        "from setuptools import setup\nsetup(entry_points={'console_scripts': ['zeta = fixture.zeta:main', 'alpha = fixture.alpha:main']})\n",
    );
    write(&package.join("launch/b.launch.xml"), "<launch/>\n");
    write(&package.join("launch/a.launch.xml"), "<launch/>\n");
    let install = root.join("evidence/install");
    let tool = install.join("lib/fixture/tool");
    write(&tool, "#!/bin/sh\n");
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
    let workspace = Workspace::open(&root).unwrap().with_install(Some(&install));
    let order: Vec<(EntryPointKind, String)> = workspace.packages[0]
        .entry_points
        .iter()
        .map(|e| (e.kind, e.name.clone()))
        .collect();
    assert_eq!(
        order,
        [
            (EntryPointKind::ConsoleScript, "alpha".to_owned()),
            (EntryPointKind::ConsoleScript, "zeta".to_owned()),
            (EntryPointKind::LaunchFile, "a.launch.xml".to_owned()),
            (EntryPointKind::LaunchFile, "b.launch.xml".to_owned()),
            (EntryPointKind::Executable, "tool".to_owned()),
        ]
    );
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
    let listed = value["packages"][0]["entry_points"].as_array().unwrap();
    assert_eq!(
        listed.len(),
        4,
        "inspect lists no executables without a build"
    );
    assert_eq!(listed[0]["kind"], "console_script");
    assert_eq!(listed[0]["name"], "alpha");
    assert_eq!(listed[2]["kind"], "launch_file");
    assert_eq!(listed[2]["name"], "a.launch.xml");
    assert_eq!(value["packages"][0]["notes"], serde_json::json!([]));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_package_without_declarations_has_no_entry_points_and_no_notes() {
    let (root, _) = workspace();
    let workspace = Workspace::open(&root).unwrap();
    assert!(workspace.packages[0].entry_points.is_empty());
    assert!(workspace.packages[0].notes.is_empty());
    fs::remove_dir_all(root).unwrap();
}
