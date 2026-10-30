//! The command line section of the workbench development document names
//! every display string and rule the binary has (#97).
use rosm2::{
    command::{HELP, NATIVE_VERBS, OPTIONS, SELECTION_NEEDS_PATH},
    lookup::{NO_SELECTION, SELECTION_VARIABLE, SETTINGS_VERSION, invalid_selection},
    open::{
        BUNDLE_EXECUTABLE, NATIVES, NO_WINDOW, OPEN_TAKES_ONE_WORKSPACE, STARTUP_FILE_PREFIX,
        WINDOW_BINARY, WINDOW_VARIABLE, cannot_open_workspace,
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
        &format!("whose name starts with `{STARTUP_FILE_PREFIX}`"),
        "`sibling`, `ROSM2_APP` or `bundle`",
        "[rosm2-cli.md](rosm2-cli.md)",
        "scripts/build-natives.py",
    ] {
        assert!(section.contains(text), "missing: {text}");
    }
    for (key, file_name) in NATIVES {
        assert!(section.contains(&format!("`{key}`")), "startup key {key}");
        assert!(
            section.contains(&format!("`{file_name}`")),
            "worker file {file_name}"
        );
    }
}

/// The script that builds the natives beside the window names the same three
/// files as `NATIVES` and lands them where the startup block says, and the
/// three worker documents and the verb table point at the script (#236).
#[test]
fn the_build_script_and_the_worker_documents_name_the_natives_beside_the_window() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
    let script = read("scripts/build-natives.py");
    let workbench = read("docs/development/workbench.md");
    for (_, file_name) in NATIVES {
        assert!(script.contains(&format!("'{file_name}'")), "{file_name}");
        assert!(
            workbench.contains(&format!("`target/debug/{file_name}`")),
            "{file_name}"
        );
    }
    for document in [
        "docs/development/scene.md",
        "docs/development/harmonic.md",
        "docs/development/bridge.md",
        "docs/development/rosm2-cli.md",
    ] {
        assert!(
            read(document).contains("scripts/build-natives.py"),
            "{document}"
        );
    }
}

// The verb document lists every ros2 verb group with its rosm2 form, what
// happens today and the planned native form. The binary's native verbs and
// the passthrough sentence are read from the code, so the document cannot
// drift (#99).
mod verb_document {
    use rosm2::{
        command::{NATIVE_VERBS, PASSTHROUGH_RULE},
        passthrough::NO_DAEMON_VERBS,
    };
    use std::{collections::BTreeSet, path::Path};

    fn document() -> String {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/rosm2-cli.md");
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// Every body row of every table: the trimmed cells, without the header
    /// and separator rows.
    fn rows(document: &str) -> Vec<Vec<String>> {
        document
            .lines()
            .filter(|line| line.starts_with('|'))
            .map(|line| {
                line.trim_matches('|')
                    .split('|')
                    .map(|cell| cell.trim().to_owned())
                    .collect::<Vec<_>>()
            })
            .filter(|cells| cells[0] != "Verb group" && !cells[0].starts_with("---"))
            .collect()
    }

    /// The verb of a `rosm2` form such as "`rosm2 open [workspace]`".
    fn verb(form: &str) -> String {
        let form = form.trim_matches('`');
        let mut words = form.split_whitespace();
        assert_eq!(words.next(), Some("rosm2"), "a rosm2 form: {form}");
        words.next().expect("a verb").to_owned()
    }

    #[test]
    fn the_native_rows_are_exactly_the_binary_s_native_verbs() {
        let document = document();
        let native: BTreeSet<String> = rows(&document)
            .iter()
            .filter(|cells| cells[2] == "native")
            .map(|cells| verb(&cells[1]))
            .collect();
        let known: BTreeSet<String> = NATIVE_VERBS.iter().map(|v| (*v).to_owned()).collect();
        assert_eq!(native, known);
    }

    #[test]
    fn every_other_row_is_a_passthrough_with_a_planned_form_and_the_rule_is_stated() {
        let document = document();
        let rows = rows(&document);
        assert!(rows.len() > NATIVE_VERBS.len(), "ros2 verb group rows");
        for cells in &rows {
            assert_eq!(cells.len(), 4, "four columns: {cells:?}");
            if cells[2] == "native" {
                continue;
            }
            assert_eq!(cells[2], "passthrough", "today: {cells:?}");
            assert_eq!(
                verb(&cells[1]),
                cells[0],
                "the form names the group: {cells:?}"
            );
            assert!(
                !cells[3].is_empty(),
                "a planned native form or none planned: {cells:?}"
            );
        }
        for group in [
            "node",
            "topic",
            "service",
            "action",
            "param",
            "run",
            "launch",
            "bag",
            "pkg",
            "interface",
            "doctor",
            "daemon",
        ] {
            assert!(
                rows.iter().any(|cells| cells[0] == group),
                "a row for {group}"
            );
        }
        for (group, _) in NO_DAEMON_VERBS {
            assert!(
                rows.iter().any(|cells| cells[0] == group),
                "a row for {group}"
            );
        }
        assert!(
            document.contains(PASSTHROUGH_RULE),
            "the passthrough sentence"
        );
    }

    /// Every `ros2cli.command` entry point in the pinned prefix has a row.
    #[test]
    #[ignore = "needs ROSM_NATIVE_PREFIX"]
    fn every_command_in_the_pinned_prefix_has_a_row() {
        let prefix = std::env::var("ROSM_NATIVE_PREFIX").expect("ROSM_NATIVE_PREFIX");
        let site_packages = Path::new(&prefix).join("lib/python3.12/site-packages");
        let mut commands = BTreeSet::new();
        for entry in std::fs::read_dir(&site_packages).unwrap() {
            let path = entry.unwrap().path().join("entry_points.txt");
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Some((_, rest)) = text.split_once("[ros2cli.command]") else {
                continue;
            };
            for line in rest.lines().skip(1) {
                if line.starts_with('[') {
                    break;
                }
                if let Some((name, _)) = line.split_once('=') {
                    commands.insert(name.trim().to_owned());
                }
            }
        }
        assert!(
            !commands.is_empty(),
            "entry points under {}",
            site_packages.display()
        );
        let rows = rows(&document());
        for command in commands {
            assert!(
                rows.iter().any(|cells| cells[0] == command),
                "a row for {command}"
            );
        }
    }
}
