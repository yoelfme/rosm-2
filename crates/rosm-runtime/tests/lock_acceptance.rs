//! The lock check is a contract (#119): it accepts a Pixi lock of version 7 by
//! matching `- conda:` records, and it accepts any lock the selection names,
//! not only the repository's pinned one.
use rosm_runtime::context::{Discovery, Selection, resolve};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Five lines, one conda record: the smallest lock the check accepts.
const WORKSPACE_LOCK: &str = include_str!("lock_acceptance/pixi.lock");
const ACCEPTED_VERSION_LINE: &str = "version: 7";

fn pinned_lock() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../runtime-inputs/ros/pixi.lock")
}

/// Inert prefix: resolve reads bytes and never launches ROS.
fn inert_prefix(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "rosm-lock-{name}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for path in ["bin", "conda-meta", "lib/python3.12/site-packages/rclpy"] {
        fs::create_dir_all(root.join(path)).unwrap();
    }
    fs::write(root.join("bin/python"), b"inert fixture, never executed").unwrap();
    fs::write(
        root.join("lib/librmw_fastrtps_cpp.dylib"),
        b"inert fixture, never loaded",
    )
    .unwrap();
    root
}

/// The URL and checksum of the first conda record in a lock text.
fn first_record(lock: &str) -> (String, String) {
    let (_, tail) = lock.split_once("\n- conda: ").unwrap();
    let mut lines = tail.lines();
    let url = lines.next().unwrap().to_owned();
    let sha = lines.next().unwrap().strip_prefix("  sha256: ").unwrap();
    (url, sha.to_owned())
}

fn selection(prefix: &Path, lock: &Path) -> Selection {
    Selection {
        runtime_prefix: prefix.to_path_buf(),
        runtime_lock: lock.to_path_buf(),
        overlays: vec![],
        domain: 98,
        discovery: Discovery {
            range: "LOCALHOST".into(),
            static_peers: vec![],
        },
        cwd: prefix.to_path_buf(),
        context_generation: 1,
        run: None,
    }
}

#[test]
fn a_workspace_lock_of_version_7_is_accepted_wherever_it_lives() {
    let prefix = inert_prefix("workspace");
    let lock = prefix.join("pixi.lock");
    fs::write(&lock, WORKSPACE_LOCK).unwrap();
    assert_eq!(WORKSPACE_LOCK.lines().next(), Some(ACCEPTED_VERSION_LINE));
    let (url, sha) = first_record(WORKSPACE_LOCK);
    fs::write(
        prefix.join("conda-meta/turtlesim.json"),
        serde_json::json!({"url": url, "sha256": sha}).to_string(),
    )
    .unwrap();
    resolve(selection(&prefix, &lock)).expect("a version 7 lock beside the workspace is accepted");
    let error = resolve(selection(&prefix, &pinned_lock()))
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(
        error.contains("runtime lock does not contain installed package"),
        "the pinned lock must refuse a package it does not record: {error}"
    );
    fs::remove_dir_all(prefix).unwrap();
}

#[test]
fn the_pinned_lock_is_version_7_and_its_records_are_accepted() {
    let pinned = fs::read_to_string(pinned_lock()).unwrap();
    assert_eq!(pinned.lines().next(), Some(ACCEPTED_VERSION_LINE));
    let prefix = inert_prefix("pinned");
    let (url, sha) = first_record(&pinned);
    fs::write(
        prefix.join("conda-meta/first.json"),
        serde_json::json!({"url": url, "sha256": sha}).to_string(),
    )
    .unwrap();
    resolve(selection(&prefix, &pinned_lock())).expect("the pinned version 7 lock is accepted");
    fs::remove_dir_all(prefix).unwrap();
}

#[test]
fn the_ros_contexts_document_names_the_accepted_lock_version() {
    let document = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/ros-contexts.md"),
    )
    .unwrap();
    assert!(
        document.contains("Pixi lock version 7"),
        "docs/development/ros-contexts.md must name the accepted lock version"
    );
}

#[test]
fn the_ros_contexts_document_states_the_home_rule_and_the_stop_schedule() {
    use rosm_runtime::supervision::{GRACE_NS, TERM_NS};
    let document = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/ros-contexts.md"),
    )
    .unwrap();
    // The one addition to the cleared environment of an owned run (#129).
    assert!(document.contains("`HOME`"), "the HOME rule is missing");
    assert!(
        document.contains("`.rosm/home`"),
        "the HOME folder is missing"
    );
    let schedule = format!(
        "the interrupt at 0 seconds, the terminate at {} seconds and the kill at {} seconds",
        GRACE_NS / 1_000_000_000,
        (GRACE_NS + TERM_NS) / 1_000_000_000
    );
    assert!(
        document.contains(&schedule),
        "the stop schedule is missing: {schedule}"
    );
}

#[test]
fn the_ros_contexts_document_states_the_relative_path_rule() {
    let document = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/ros-contexts.md"),
    )
    .unwrap();
    // A relative `runtime_prefix`, `runtime_lock` or `cwd` resolves against
    // the selection file's folder (#188).
    assert!(
        document.contains("resolves against the folder of the selection file"),
        "docs/development/ros-contexts.md must state the relative path rule"
    );
}

#[test]
fn the_ros_contexts_document_states_the_context_of_a_program_beside_a_simulation() {
    let document = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/ros-contexts.md"),
    )
    .unwrap();
    // The program beside an open simulation joins the coordinator's observed
    // domain and discovery range with the workspace overlays, and its
    // arguments are pre-filled for simulation time (#192, #194, spec #181).
    for text in [
        "the coordinator's observed ROS selection",
        "`AMENT_PREFIX_PATH`",
        "`--ros-args -p use_sim_time:=true`",
    ] {
        assert!(
            document.contains(text),
            "docs/development/ros-contexts.md must state the program-beside-simulation context: {text}"
        );
    }
}
