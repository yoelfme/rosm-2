//! The native XML and YAML launch readers (#127) turn a launch file into the
//! launch description the supervisor executes. The tests read fixture files
//! and check the description's JSON form, the contract the Python worker also
//! meets. The Python launch files go through the description worker (#128).
use rosm_runtime::assets::RuntimeAssets;
use rosm_workspace::launch::{MISSING_ARGUMENT, UNDECLARED_ARGUMENT, UNSUPPORTED_ACTION};
use rosm_workspace::{LaunchDescription, read_launch_file, read_python_launch_file};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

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
    // The include comes first, so $(dirname) is the included file's folder.
    let included = format!("{fixtures}/prefix/share/demo/launch");
    let params = format!("{included}/params.yaml");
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
                "cwd": included,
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

/// The description worker under the system python3, with the stub launch
/// package as the runtime prefix of a context file the program worker reads.
fn read_python(file: &str, arguments: &[(&str, &str)]) -> Result<LaunchDescription, String> {
    let directory =
        std::env::temp_dir().join(format!("rosm-launch-worker-{}-{file}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let context = directory.join("context.json");
    let prefix = fixtures().join("stub-prefix");
    std::fs::write(
        &context,
        json!({
            "selection": {"runtime_prefix": prefix, "overlays": []},
            "effective": {"runtime_artifacts": {}, "overlays": []}
        })
        .to_string(),
    )
    .unwrap();
    let assets = RuntimeAssets::resolve(Some(&repository())).unwrap();
    let arguments: Vec<_> = arguments
        .iter()
        .map(|(n, v)| (n.to_string(), v.to_string()))
        .collect();
    read_python_launch_file(
        Path::new("python3"),
        &assets,
        &context,
        &fixtures().join(file),
        &arguments,
        &environment(),
    )
}

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// The drift test between the readers: each row is a launch written three
/// times, as `<name>.launch.py`, `<name>.launch.xml` and `<name>.launch.yaml`
/// beside these tests, with the arguments given to all three. The description
/// worker and the native readers must produce the same description. To cover
/// more of launch, add a triple and a row.
const TRIPLES: &[(&str, &[(&str, &str)])] = &[
    ("talker", &[]),
    ("talker", &[("use_gui", "false"), ("robot", "box")]),
    ("bridge", &[("world", "empty")]),
    ("bridge", &[("world", "shapes"), ("gui", "true")]),
];

#[test]
fn the_python_xml_and_yaml_readers_produce_the_same_description() {
    for (name, arguments) in TRIPLES {
        let python = read_python(&format!("{name}.launch.py"), arguments).unwrap();
        assert!(!python.processes.is_empty(), "{name} describes processes");
        let given: Vec<_> = arguments
            .iter()
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect();
        for format in ["xml", "yaml"] {
            let file = fixtures().join(format!("{name}.launch.{format}"));
            let native = read_launch_file(&file, &given, &environment()).unwrap();
            assert_eq!(native, python, "{name}.launch.{format} with {arguments:?}");
        }
    }
}

#[test]
fn the_description_worker_refuses_with_the_reader_texts() {
    let file = |name: &str| fixtures().join(name).display().to_string();
    let fill = |template: &str, pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .fold(template.to_owned(), |text, (key, value)| {
                text.replace(&format!("{{{key}}}"), value)
            })
    };
    let bridge = file("bridge.launch.py");
    assert_eq!(
        read_python("timer.launch.py", &[]).unwrap_err(),
        fill(
            UNSUPPORTED_ACTION,
            &[("name", "TimerAction"), ("file", &file("timer.launch.py"))]
        )
    );
    assert_eq!(
        read_python("bridge.launch.py", &[]).unwrap_err(),
        fill(MISSING_ARGUMENT, &[("name", "world"), ("file", &bridge)])
    );
    assert_eq!(
        read_python("bridge.launch.py", &[("world", "empty"), ("wrold", "x")]).unwrap_err(),
        fill(
            UNDECLARED_ARGUMENT,
            &[
                ("name", "wrold"),
                ("declared", "world, gui"),
                ("file", &bridge)
            ]
        )
    );
}

#[test]
fn an_include_of_a_python_file_is_refused_as_an_unsupported_action() {
    let root = std::env::temp_dir().join(format!("rosm-py-include-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let file = root.join("main.launch.xml");
    fs::write(
        &file,
        r#"<launch><include file="/opt/share/sim/launch/gz_sim.launch.py"/></launch>"#,
    )
    .unwrap();
    assert_eq!(
        read_launch_file(&file, &[], &environment()).unwrap_err(),
        format!(
            "launch action include of /opt/share/sim/launch/gz_sim.launch.py is not executed by this increment: {}",
            file.display()
        )
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_undeclared_argument_is_refused_by_the_native_readers_too() {
    let file = fixtures().join("bridge.launch.xml");
    let given = [
        ("world".to_owned(), "empty".to_owned()),
        ("wrold".to_owned(), "x".to_owned()),
    ];
    assert_eq!(
        read_launch_file(&file, &given, &environment()).unwrap_err(),
        format!(
            "launch argument wrold is not declared; the declared arguments are world, gui: {}",
            file.display()
        )
    );
}

/// The worker's unittest script, under the system python3 with the stub
/// launch package, like the observer contract tests.
#[test]
fn description_worker_contract() {
    let status = Command::new("python3")
        .arg(repository().join("scripts/test_launch_description.py"))
        .env_remove("ROSM_NATIVE_PREFIX")
        .status()
        .unwrap();
    assert!(status.success());
}

/// The same script against the launch library of a real workspace environment.
#[test]
#[ignore = "requires a workspace environment with launch and launch_ros in ROSM_NATIVE_PREFIX"]
fn description_worker_contract_under_the_real_launch_library() {
    let prefix = std::env::var("ROSM_NATIVE_PREFIX").expect("ROSM_NATIVE_PREFIX required");
    let status = Command::new("python3")
        .arg(repository().join("scripts/test_launch_description.py"))
        .env("ROSM_NATIVE_PREFIX", prefix)
        .status()
        .unwrap();
    assert!(status.success());
}
