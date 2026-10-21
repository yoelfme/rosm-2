//! The native XML and YAML launch readers (#127) turn a launch file into the
//! launch description the supervisor executes. The tests read fixture files
//! and check the description's JSON form, the contract the Python worker also
//! meets.
use rosm_workspace::read_launch_file;
use serde_json::json;
use std::{collections::BTreeMap, path::PathBuf};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/launch")
}

/// The context environment: an ament prefix that holds the package `demo`.
fn environment() -> BTreeMap<String, String> {
    BTreeMap::from([(
        "AMENT_PREFIX_PATH".to_owned(),
        fixtures().join("prefix").display().to_string(),
    )])
}

fn read(file: &str) -> Result<serde_json::Value, String> {
    read_launch_file(&fixtures().join(file), &[], &environment())
        .map(|description| serde_json::to_value(description).unwrap())
}

fn expected() -> serde_json::Value {
    let fixtures = fixtures().display().to_string();
    let talker = format!("{fixtures}/prefix/lib/demo/talker");
    let params = format!("{fixtures}/params.yaml");
    json!({
        "arguments": [
            {"name": "robot", "default": "turtle", "description": "Robot name"},
            {"name": "use_gui", "default": "true", "description": null}
        ],
        "environment": [["ROBOT", "turtle"]],
        "processes": [
            {
                "name": "echo-1",
                "argv": ["echo", "rate", "10"],
                "environment": [["ROBOT", "turtle"]]
            },
            {
                "name": "talker-2",
                "argv": [
                    talker, "--verbose", "--ros-args",
                    "-r", "__node:=turtle_talker", "-r", "__ns:=/sim",
                    "-p", "rate:=10", "--params-file", params,
                    "-r", "chatter:=turtle/chatter"
                ],
                "environment": [["ROBOT", "turtle"], ["NODE_ONLY", "1"]],
                "node": "/sim/turtle_talker"
            },
            {
                "name": "sleeper-3",
                "argv": ["sleep", "5"],
                "cwd": fixtures,
                "environment": [["ROBOT", "turtle"]],
                "on_exit": "shutdown"
            }
        ]
    })
}

#[test]
fn an_xml_launch_file_reads_into_the_expected_description() {
    assert_eq!(read("main.launch.xml").unwrap(), expected());
}

#[test]
fn a_yaml_launch_file_reads_into_the_same_description() {
    assert_eq!(read("main.launch.yaml").unwrap(), expected());
}

#[test]
fn a_given_argument_value_replaces_the_default() {
    let description = read_launch_file(
        &fixtures().join("main.launch.xml"),
        &[("use_gui".to_owned(), "false".to_owned())],
        &environment(),
    )
    .unwrap();
    let names: Vec<_> = description.processes.iter().map(|p| &p.name).collect();
    assert_eq!(names, ["echo-1", "talker-2", "echo-3"]);
}

#[test]
fn an_unsupported_action_is_refused_naming_the_action_and_the_file() {
    let file = fixtures().join("unsupported.launch.xml");
    assert_eq!(
        read("unsupported.launch.xml").unwrap_err(),
        format!(
            "launch action timer is not executed by this increment: {}",
            file.display()
        )
    );
}

#[test]
fn a_var_with_no_declaration_and_no_value_is_refused_naming_the_argument() {
    let file = fixtures().join("undeclared.launch.yaml");
    assert_eq!(
        read("undeclared.launch.yaml").unwrap_err(),
        format!("launch argument missing has no value: {}", file.display())
    );
}
