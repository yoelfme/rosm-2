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
