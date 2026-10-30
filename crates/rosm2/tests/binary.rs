//! The built `rosm2` binary with a fixture selection (#97). The oracle for
//! the environment is `rosm_runtime::context::resolve`, which is what owned
//! programs get from the workspace crate, plus the log directory.
use rosm_runtime::context::{self, Selection};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn fixture() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "rosm2-cli-{}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    fs::canonicalize(path).unwrap()
}

/// An inert runtime prefix that `context::resolve` accepts, one built
/// overlay, a workspace directory and a selection file naming them.
fn selection_fixture(domain: u16) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::symlink;
    let root = fixture();
    for path in [
        "prefix/bin",
        "prefix/conda-meta",
        "prefix/lib/python3.12/site-packages/rclpy",
        "install/lib/python3.12/site-packages",
        "workspace/src",
        "home",
    ] {
        fs::create_dir_all(root.join(path)).unwrap();
    }
    symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
    fs::write(
        root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        "inert metadata; not loaded",
    )
    .unwrap();
    fs::write(root.join("runtime.lock"), "version: 6\n").unwrap();
    let selection = root.join("selection.json");
    fs::write(
        &selection,
        serde_json::json!({
            "runtime_prefix": root.join("prefix"),
            "runtime_lock": root.join("runtime.lock"),
            "overlays": [root.join("install")],
            "domain": domain,
            "discovery": {"range": "LOCALHOST", "static_peers": []},
            "cwd": root.join("workspace"),
            "context_generation": 1,
            "run": null
        })
        .to_string(),
    )
    .unwrap();
    (root, selection)
}

fn rosm2(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rosm2"))
        .args(args)
        .env_remove("ROSM2_SELECTION")
        .env("HOME", root.join("home"))
        .current_dir(root)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn dry_run_prints_the_command_owned_programs_would_get_plus_the_log_directory() {
    let (root, selection) = selection_fixture(86);
    let output = rosm2(
        &root,
        &[
            "--selection",
            selection.to_str().unwrap(),
            "--dry-run",
            "topic",
            "list",
        ],
    );
    assert!(output.status.success(), "{}", text(&output.stderr));
    let preview: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let selected: Selection = serde_json::from_slice(&fs::read(&selection).unwrap()).unwrap();
    let mut expected = context::resolve(selected).unwrap().environment;
    expected.insert(
        "ROS_LOG_DIR".into(),
        root.join("workspace/.rosm/command-line/ros-logs")
            .to_string_lossy()
            .into(),
    );
    assert_eq!(preview["environment"], serde_json::json!(expected));
    assert_eq!(
        preview["executable"],
        serde_json::json!(root.join("prefix/bin/python"))
    );
    assert_eq!(preview["cwd"], serde_json::json!(root.join("workspace")));
    assert_eq!(
        preview["args"],
        serde_json::json!([
            "-I",
            "-B",
            "-c",
            rosm2::passthrough::PROLOGUE,
            root.join("install/lib/python3.12/site-packages"),
            root.join("prefix/lib/python3.12/site-packages"),
            "--",
            "topic",
            "list",
            "--no-daemon"
        ])
    );
    assert!(
        !root.join("workspace/.rosm").exists(),
        "a dry run writes nothing"
    );
}

#[test]
fn the_environment_variable_and_the_settings_entry_are_found_in_that_order() {
    let (root, selection) = selection_fixture(86);
    let settings = root.join("home/Library/Application Support/ROSM-2/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let from_settings = selection.with_file_name("from-settings.json");
    fs::copy(&selection, &from_settings).unwrap();
    fs::write(
        &settings,
        serde_json::json!({"version": 1, "workspaces": {root.join("workspace").to_string_lossy(): {"inspector_collapsed": false, "selection": from_settings}}}).to_string(),
    )
    .unwrap();
    let inside = root.join("workspace/src");
    let dry_run = |environment: Option<&Path>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rosm2"));
        command
            .args(["--dry-run", "version"])
            .env("HOME", root.join("home"))
            .current_dir(&inside);
        match environment {
            Some(path) => command.env("ROSM2_SELECTION", path),
            None => command.env_remove("ROSM2_SELECTION"),
        };
        let output = command.output().unwrap();
        assert!(output.status.success(), "{}", text(&output.stderr));
        text(&output.stdout)
    };
    assert!(dry_run(Some(&selection)).contains(&format!(
        "selection {} (ROSM2_SELECTION)",
        selection.display()
    )));
    assert!(dry_run(None).contains(&format!("selection {} (settings)", from_settings.display())));
}

#[test]
fn version_prints_the_version_and_the_selected_context_id() {
    let (root, selection) = selection_fixture(86);
    let output = rosm2(
        &root,
        &["--selection", selection.to_str().unwrap(), "version"],
    );
    assert!(output.status.success(), "{}", text(&output.stderr));
    let selected: Selection = serde_json::from_slice(&fs::read(&selection).unwrap()).unwrap();
    let context_id = context::resolve(selected).unwrap().identity.context_id;
    assert_eq!(
        text(&output.stdout),
        format!(
            "rosm2 {}\nselection {} (argument)\ncontext {context_id}\n",
            env!("CARGO_PKG_VERSION"),
            selection.display()
        )
    );
}

#[test]
fn a_missing_selection_names_the_three_places() {
    let root = fixture();
    fs::create_dir(root.join("home")).unwrap();
    let output = rosm2(&root, &["topic", "list"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stderr),
        format!("{}\n", rosm2::lookup::NO_SELECTION)
    );
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn an_invalid_selection_shows_the_words_the_window_shows() {
    let (root, selection) = selection_fixture(300);
    let output = rosm2(
        &root,
        &["--selection", selection.to_str().unwrap(), "topic", "list"],
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stderr),
        format!(
            "Runtime selection {} is not valid: invalid ROS domain/discovery selection\n",
            selection.display()
        )
    );
}

#[test]
fn help_lists_the_native_verbs_and_the_passthrough_rule() {
    let root = fixture();
    for args in [&["--help"][..], &["help"], &[]] {
        let output = rosm2(&root, args);
        assert!(output.status.success());
        let help = text(&output.stdout);
        assert_eq!(help, format!("{}\n", rosm2::command::HELP));
        for verb in rosm2::command::NATIVE_VERBS {
            assert!(help.contains(&format!("\n  {verb}")), "{verb}");
        }
        assert!(help.contains("Every other verb passes through to ros2"));
    }
}

#[test]
fn a_bad_option_exits_2_with_the_option_list() {
    let root = fixture();
    let output = rosm2(&root, &["--selection"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        text(&output.stderr),
        "--selection needs a path\noptions come before the verb and are --selection <path>, --dry-run and --daemon\n"
    );
}

#[test]
#[ignore = "requires the locked native Jazzy prefix; set ROSM_NATIVE_PREFIX"]
fn native_topic_list_exits_0() {
    let prefix = std::env::var("ROSM_NATIVE_PREFIX").expect("ROSM_NATIVE_PREFIX is required");
    let prefix = fs::canonicalize(prefix).unwrap();
    let root = fixture();
    fs::create_dir_all(root.join("home")).unwrap();
    fs::create_dir_all(root.join("workspace")).unwrap();
    let lock = [
        "rosm-provenance/pixi.lock",
        "../../pixi.lock",
        "../../../pixi.lock",
    ]
    .iter()
    .map(|relative| prefix.join(relative))
    .find(|path| path.is_file())
    .expect("a pixi.lock beside the prefix");
    let selection = root.join("selection.json");
    fs::write(
        &selection,
        serde_json::json!({
            "runtime_prefix": prefix,
            "runtime_lock": lock,
            "overlays": [],
            "domain": 173,
            "discovery": {"range": "LOCALHOST", "static_peers": []},
            "cwd": root.join("workspace"),
            "context_generation": 1,
            "run": null
        })
        .to_string(),
    )
    .unwrap();
    let output = rosm2(
        &root,
        &["--selection", selection.to_str().unwrap(), "topic", "list"],
    );
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert!(text(&output.stdout).contains("/rosout"));
    assert!(root.join("workspace/.rosm/command-line/ros-logs").is_dir());
}

/// A copy of the built `rosm2` with a fake `rosm2-app` beside it, so the
/// sibling lookup finds the script and the script records how it was started.
fn with_fake_window(root: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_rosm2"), bin.join("rosm2")).unwrap();
    let script = bin.join("rosm2-app");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > {}\n",
            root.join("started.txt").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    bin.join("rosm2")
}

fn wait_for(path: &Path) -> String {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        if let Ok(text) = fs::read_to_string(path)
            && text.ends_with('\n')
        {
            return text;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("{} was not written", path.display());
}

#[test]
fn open_starts_the_sibling_window_on_the_canonical_workspace_and_returns() {
    let root = fixture();
    let rosm2 = with_fake_window(&root);
    fs::create_dir_all(root.join("workspace/src")).unwrap();
    let output = Command::new(&rosm2)
        .args(["open", "workspace/../workspace"])
        .env_remove("ROSM2_APP")
        .env("HOME", root.join("home"))
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "");
    let started = wait_for(&root.join("started.txt"));
    let arguments: Vec<&str> = started.lines().collect();
    assert_eq!(arguments.len(), 1, "{started}");
    // The window removes the file once read, by this prefix (#94).
    let file_name = Path::new(arguments[0])
        .file_name()
        .unwrap()
        .to_str()
        .unwrap();
    assert!(
        file_name.starts_with(rosm2::open::STARTUP_FILE_PREFIX),
        "{file_name}"
    );
    let startup: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(arguments[0]).unwrap()).unwrap();
    assert_eq!(
        startup,
        serde_json::json!({"workspace": root.join("workspace")})
    );
}

#[test]
fn open_without_a_workspace_starts_the_window_with_no_argument() {
    let root = fixture();
    let rosm2 = with_fake_window(&root);
    let output = Command::new(&rosm2)
        .arg("open")
        .env_remove("ROSM2_APP")
        .env("HOME", root.join("home"))
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(wait_for(&root.join("started.txt")), "\n");
}

#[test]
fn a_dry_run_open_prints_the_window_and_the_startup_json_and_starts_nothing() {
    let root = fixture();
    let rosm2 = with_fake_window(&root);
    fs::create_dir_all(root.join("workspace")).unwrap();
    let output = Command::new(&rosm2)
        .args(["--selection", "/s.json", "--dry-run", "open", "workspace"])
        .env_remove("ROSM2_APP")
        .env("HOME", root.join("home"))
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", text(&output.stderr));
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        plan["executable"],
        serde_json::json!(root.join("bin/rosm2-app"))
    );
    assert_eq!(plan["source"], "sibling");
    assert_eq!(
        plan["startup"],
        serde_json::json!({"workspace": root.join("workspace"), "selection": "/s.json"})
    );
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(
        !root.join("started.txt").exists(),
        "a dry run starts nothing"
    );
}

#[test]
fn open_refuses_a_missing_workspace_and_a_second_argument() {
    let root = fixture();
    let rosm2 = with_fake_window(&root);
    let run = |args: &[&str]| {
        Command::new(&rosm2)
            .args(args)
            .env_remove("ROSM2_APP")
            .env("HOME", root.join("home"))
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let output = run(&["open", "missing"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        text(&output.stderr).starts_with(&format!(
            "Workspace {} cannot be opened: ",
            root.join("missing").display()
        )),
        "{}",
        text(&output.stderr)
    );
    let output = run(&["open", "a", "b"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        text(&output.stderr),
        format!("{}\n", rosm2::open::OPEN_TAKES_ONE_WORKSPACE)
    );
    assert!(!root.join("started.txt").exists());
}

#[test]
fn open_without_any_window_binary_names_the_places_checked() {
    let root = fixture();
    // A copy of rosm2 with no sibling, an absent ROSM2_APP path and a home
    // without a bundle; a dry run, so an installed bundle under
    // /Applications would print a plan and never start.
    let bin = root.join("alone");
    fs::create_dir_all(&bin).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_rosm2"), bin.join("rosm2")).unwrap();
    let output = Command::new(bin.join("rosm2"))
        .args(["--dry-run", "open"])
        .env("ROSM2_APP", root.join("absent-app"))
        .env("HOME", root.join("home"))
        .current_dir(&root)
        .output()
        .unwrap();
    if output.status.success() {
        let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            plan["source"], "bundle",
            "only an installed bundle can be found"
        );
        return;
    }
    assert_eq!(output.status.code(), Some(1));
    let stderr = text(&output.stderr);
    assert!(stderr.starts_with(rosm2::open::NO_WINDOW), "{stderr}");
    assert!(
        stderr.contains(&format!(
            "{} (ROSM2_APP)",
            root.join("absent-app").display()
        )),
        "{stderr}"
    );
    assert!(
        stderr.contains("home/Applications/ROSM-2.app/Contents/MacOS/rosm2-app"),
        "{stderr}"
    );
    assert!(
        stderr.contains("\n  /Applications/ROSM-2.app/Contents/MacOS/rosm2-app"),
        "{stderr}"
    );
}

/// With the three native workers beside the window binary (the place
/// `scripts/build-natives.py` puts them), `open` fills their startup keys
/// with those paths; the test above, with nothing beside the window, is the
/// absent case (#236).
#[test]
fn open_fills_the_native_workers_that_sit_beside_the_window() {
    let root = fixture();
    let rosm2 = with_fake_window(&root);
    fs::create_dir_all(root.join("workspace")).unwrap();
    for (_, file_name) in rosm2::open::NATIVES {
        fs::write(root.join("bin").join(file_name), "").unwrap();
    }
    let expected = serde_json::json!({
        "workspace": root.join("workspace"),
        "scene_native": root.join("bin/scene-native"),
        "harmonic_native": root.join("bin/harmonic-native"),
        "bridge_native": root.join("bin/bridge-native"),
    });
    let output = Command::new(&rosm2)
        .args(["--dry-run", "open", "workspace"])
        .env_remove("ROSM2_APP")
        .env("HOME", root.join("home"))
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", text(&output.stderr));
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["startup"], expected);
    let output = Command::new(&rosm2)
        .args(["open", "workspace"])
        .env_remove("ROSM2_APP")
        .env("HOME", root.join("home"))
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", text(&output.stderr));
    let started = wait_for(&root.join("started.txt"));
    let startup: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(started.trim_end()).unwrap()).unwrap();
    assert_eq!(startup, expected);
}
