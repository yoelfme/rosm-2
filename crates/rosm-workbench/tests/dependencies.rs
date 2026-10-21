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
            "Missing dependency python3-pytest · manifest /ws/pixi.toml",
            "Missing dependency turtlesim · ros-jazzy-turtlesim · manifest /ws/pixi.toml",
        ]
    );
    assert_eq!(
        missing_dependency_rows(&missing(&["turtlesim"], &[]), None),
        ["Missing dependency turtlesim · ros-jazzy-turtlesim · no manifest"]
    );
}

#[test]
fn a_missing_test_or_doc_key_is_one_warning_line_and_nothing_missing_is_no_line() {
    assert_eq!(
        missing_dependency_rows(&missing(&[], &["python3-pytest"]), None),
        ["Warning: test or doc dependency python3-pytest is not in the environment"]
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
        "| Missing dependency {key} · {RoboStack name} · manifest {path} |",
        "| Warning: test or doc dependency {key} is not in the environment |",
        rosm_workspace::NO_MANIFEST,
        "dependency {key} required by {package} is unavailable in the selected environment; provision it explicitly before building; manifest {path}",
        "`missing_dependency_rows`",
        "`test_depend`",
        "`doc_depend`",
        "static-text",
    ] {
        assert!(section.contains(phrase), "the document names {phrase:?}");
    }
    assert!(WorkbenchState::default().missing_dependencies.is_empty());
}
