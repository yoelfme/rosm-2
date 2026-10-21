//! The workspaces document describes the install operation with the words
//! the code uses (#121). A reader of the document and a reader of the code
//! see the same kind, command and record files.
use rosm_workspace::INSTALL_KIND;

fn section() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development/workspaces.md");
    let document =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    document
        .split("## Install operation")
        .nth(1)
        .expect("section \"Install operation\"")
        .split("\n## ")
        .next()
        .unwrap()
        .to_owned()
}

#[test]
fn the_workspaces_document_describes_the_install_operation() {
    let section = section();
    for phrase in [
        &format!("kind `{INSTALL_KIND}`"),
        "`pixi install`",
        "`--manifest-path`",
        "`PreparedWorkspace::start_install`",
        "`PreparedWorkspace::lock_changed`",
        "`stdout.log`",
        "`stderr.log`",
        "`command.json`",
        "`workbench-run.json`",
        "`workspace_operation.py`",
    ] {
        assert!(
            section.contains(phrase),
            "the Install operation section names {phrase:?}"
        );
    }
}
