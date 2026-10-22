//! The workspaces document describes the install operation with the words
//! the code uses (#121). A reader of the document and a reader of the code
//! see the same kind, command and record files, and the launch description
//! fields and refusals (#127), and the description worker and the drift test
//! between the readers (#128).
use rosm_workspace::{INSTALL_KIND, NO_CONTEXT};

fn section(heading: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development/workspaces.md");
    let document =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    document
        .split(&format!("## {heading}"))
        .nth(1)
        .unwrap_or_else(|| panic!("section {heading:?}"))
        .split("\n## ")
        .next()
        .unwrap()
        .to_owned()
}

#[test]
fn the_workspaces_document_describes_the_install_operation() {
    let section = section("Install operation");
    for phrase in [
        &format!("kind `{INSTALL_KIND}`"),
        "`pixi install`",
        "`--manifest-path`",
        "`rosm_workspace::start_install`",
        &format!("`{NO_CONTEXT}`"),
        "ADR 0005",
        "`PreparedWorkspace::lock_changed`",
        "`stdout.log`",
        "`stderr.log`",
        "`command.json`",
        "`workbench-run.json`",
    ] {
        assert!(
            section.contains(phrase),
            "the Install operation section names {phrase:?}"
        );
    }
}

#[test]
fn the_workspaces_document_describes_the_launch_description() {
    use rosm_workspace::launch::*;
    let section = section("Launch description");
    for phrase in [
        UNSUPPORTED_ACTION,
        UNSUPPORTED_ATTRIBUTE,
        UNSUPPORTED_SUBSTITUTION,
        MISSING_ARGUMENT,
        UNDECLARED_ARGUMENT,
        PACKAGE_NOT_FOUND,
        EXECUTABLE_NOT_FOUND,
        NOT_READABLE,
        "`read_launch_file`",
        "`read_python_launch_file`",
        "`workers/launch_description.py`",
        "`TimerAction`",
        "`TRIPLES`",
        "`the_python_xml_and_yaml_readers_produce_the_same_description`",
        "`scripts/test_launch_description.py`",
        "`ROSM_NATIVE_PREFIX`",
        "`LaunchDescription`",
        "`arguments`",
        "`environment`",
        "`processes`",
        "`argv`",
        "`cwd`",
        "`node`",
        "`on_exit`",
        "`event_handlers`",
        "64 KiB",
    ] {
        assert!(
            section.contains(phrase),
            "the Launch description section names {phrase:?}"
        );
    }
}
