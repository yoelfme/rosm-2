//! The command line section of the workbench development document names
//! every display string and rule the binary has (#97).
use rosm2::{
    command::{HELP, NATIVE_VERBS, OPTIONS, SELECTION_NEEDS_PATH},
    lookup::{NO_SELECTION, SELECTION_VARIABLE, SETTINGS_VERSION, invalid_selection},
    open::{
        BUNDLE_EXECUTABLE, NO_WINDOW, OPEN_TAKES_ONE_WORKSPACE, WINDOW_BINARY, WINDOW_VARIABLE,
        cannot_open_workspace,
    },
    passthrough::{LOG_DIRECTORY, NO_DAEMON_VERBS, PROLOGUE},
};
use std::path::Path;

fn section() -> String {
    let document = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/workbench.md"),
    )
    .unwrap();
    let (_, rest) = document
        .split_once("## Command line")
        .expect("a Command line section");
    rest.split("\n## ").next().unwrap().to_owned()
}

#[test]
fn the_messages_and_the_help_text_are_in_the_document() {
    let section = section();
    for text in [
        NO_SELECTION,
        OPTIONS,
        SELECTION_NEEDS_PATH,
        SELECTION_VARIABLE,
        "Runtime selection <path> is not valid: <error>",
        NO_WINDOW,
        OPEN_TAKES_ONE_WORKSPACE,
        "Workspace <path> cannot be opened: <error>",
        "<executable> could not start: <error>",
        "ros2 could not start: <executable>: <error>",
        "rosm2 <version>",
        "selection <path> (<source>)",
        "context <context ID>",
    ] {
        assert!(section.contains(text), "missing: {text}");
    }
    assert!(section.contains(HELP), "the help text is quoted in full");
    assert_eq!(
        cannot_open_workspace(Path::new("/w"), "No such file or directory (os error 2)"),
        "Workspace /w cannot be opened: No such file or directory (os error 2)"
    );
    assert_eq!(
        invalid_selection(
            Path::new("/s.json"),
            "selected Python dependency unavailable"
        ),
        "Runtime selection /s.json is not valid: selected Python dependency unavailable"
    );
}

#[test]
fn the_rules_are_in_the_document() {
    let section = section();
    for verb in NATIVE_VERBS {
        assert!(section.contains(&format!("`{verb}`")), "native verb {verb}");
    }
    for (group, verbs) in NO_DAEMON_VERBS {
        for verb in verbs {
            assert!(
                section.contains(&format!("{group} {verb}")),
                "daemon verb {group} {verb}"
            );
        }
    }
    for text in [
        PROLOGUE,
        LOG_DIRECTORY,
        "--no-daemon",
        "--dry-run",
        "--daemon",
        "`-I -B -c`",
        "lib/python3.12/site-packages",
        "\"selection\"",
        &format!("version {SETTINGS_VERSION}"),
        "Library/Application Support/ROSM-2/settings.json",
        "### open",
        WINDOW_BINARY,
        WINDOW_VARIABLE,
        BUNDLE_EXECUTABLE,
        "`~/Applications`, then under `/Applications`",
        "(ROSM2_APP)",
        "rosm2-open-<pid>-<nanoseconds>.json",
        "`sibling`, `ROSM2_APP` or `bundle`",
    ] {
        assert!(section.contains(text), "missing: {text}");
    }
}
