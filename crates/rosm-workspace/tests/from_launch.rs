//! Golden tests of the launch-to-simulation converter (#323): each corpus
//! fixture gives a byte-identical `.sim.yaml`, report and written files.
//! `fixtures/from_launch/MANIFEST` names the source of each fixture. Set
//! `ROSM_BLESS=1` to write the expected files again.
use rosm_runtime::assets::RuntimeAssets;
use rosm_runtime::launch::LaunchArgument;
use rosm_workspace::from_launch::{
    EVALUATE, Environment, NO_GZ_ROS2_CONTROL, OUTSIDE_WORKSPACE, convert, declared_arguments,
    evaluate,
};
use rosm_workspace::launch::evaluate_python_launch_file;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Corpus row, package, launch file and `name:=value` pairs. The 24
/// static-readable rows of docs/research/launch-to-simulation-corpus.md
/// section 5, a bridge-kind row, then rows that need evaluation.
/// Corpus row, package, launch file and `name:=value` pairs.
type Row = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const ROWS: &[Row] = &[
    (
        "C01",
        "ros_gz_sim_demos",
        "camera.launch.py",
        &[("rviz", "false")],
    ),
    ("C02", "ros_gz_sim_demos", "diff_drive.launch.py", &[]),
    ("C03", "ros_gz_sim_demos", "gpu_lidar_bridge.launch.py", &[]),
    ("C04", "ros_gz_sim_demos", "image_bridge.launch.py", &[]),
    ("C05", "ros_gz_sim_demos", "tf_bridge.launch.py", &[]),
    (
        "C07",
        "ros_gz_sim_demos",
        "rgbd_camera_bridge.launch.py",
        &[],
    ),
    ("C08", "ros_gz_sim_demos", "imu.launch.py", &[]),
    ("C09", "ros_gz_sim_demos", "navsat_gpsfix.launch.py", &[]),
    (
        "C10",
        "ros_gz_sim_demos",
        "robot_description_publisher.launch.py",
        &[],
    ),
    ("C11", "ros_gz_sim_demos", "diff_drive.launch.xml", &[]),
    ("C12", "ros_gz_sim_demos", "camera.launch.xml", &[]),
    ("C13", "ros_gz_sim_demos", "tf_bridge.launch.xml", &[]),
    (
        "C14",
        "ros_gz_sim_demos",
        "rgbd_camera_bridge.launch.xml",
        &[],
    ),
    ("C19", "turtlebot4_gz_bringup", "sim.launch.py", &[]),
    ("C22", "nav2_minimal_tb3_sim", "spawn_tb3.launch.py", &[]),
    ("C24", "nav2_minimal_tb4_sim", "spawn_tb4.launch.py", &[]),
    (
        "C28",
        "gz_ros2_control_demos",
        "cart_example_position.launch.py",
        &[],
    ),
    (
        "C29",
        "gz_ros2_control_demos",
        "gripper_mimic_joint_example_position.launch.xml",
        &[],
    ),
    ("C32", "rosm_fixture_circuit", "circuit.launch.py", &[]),
    ("C34", "rosm_fixture_bot", "sim.launch.py", &[]),
    ("C35", "ros_gz_example_bringup", "diff_drive.launch.py", &[]),
    ("C36", "rosm_fixture_docs", "server.launch.xml", &[]),
    ("C37", "rosm_fixture_docs", "imu.launch.py", &[]),
    ("C38", "rosm_fixture_docs", "spawn.launch.xml", &[]),
    ("K1", "rosm_fixture_python", "kinds.launch.py", &[]),
    ("E1", "rosm_fixture_python", "opaque.launch.py", &[]),
    ("E2", "rosm_fixture_python", "model_from_env.launch.py", &[]),
];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/from_launch")
}

/// Every output of one row as `(file name, text)`. The prefix is relative to
/// the package folder, where cargo runs the tests, so the paths in the text
/// are the same on each machine.
fn outputs(
    row: &str,
    package: &str,
    file: &str,
    arguments: &[(&str, &str)],
) -> Vec<(String, String)> {
    read_row(row, package, file, arguments, None)
}

/// How a row is read with `--evaluate`: the python, its runtime prefix (the
/// stub launch library or a real environment), the workspace and the extra
/// context environment.
struct Evaluation {
    python: PathBuf,
    runtime_prefix: PathBuf,
    workspace: PathBuf,
    environment: BTreeMap<String, String>,
}

fn stub_evaluation() -> Evaluation {
    Evaluation {
        python: PathBuf::from("python3"),
        runtime_prefix: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/launch/stub-prefix"),
        workspace: fixtures(),
        environment: BTreeMap::new(),
    }
}

/// The row read by the text reader, or by evaluation. The paths in the
/// text are relative to the package folder, so they are the same on each
/// machine.
fn read_row(
    row: &str,
    package: &str,
    file: &str,
    arguments: &[(&str, &str)],
    evaluation: Option<&Evaluation>,
) -> Vec<(String, String)> {
    read_row_in(
        row,
        package,
        file,
        arguments,
        evaluation,
        &fixture_prefixes(true),
    )
}

/// The `AMENT_PREFIX_PATH` of the fixtures; with `control` false the
/// environment has no gz_ros2_control package (#325).
fn fixture_prefixes(control: bool) -> Vec<PathBuf> {
    let mut prefixes = vec![PathBuf::from("tests/fixtures/from_launch/prefix")];
    if control {
        prefixes.push(PathBuf::from("tests/fixtures/from_launch/control-prefix"));
    }
    prefixes
}

/// `read_row` in the environment of `prefixes`; the first one is the
/// runtime prefix.
fn read_row_in(
    row: &str,
    package: &str,
    file: &str,
    arguments: &[(&str, &str)],
    evaluation: Option<&Evaluation>,
    prefixes: &[PathBuf],
) -> Vec<(String, String)> {
    let prefix = prefixes[0].clone();
    // The stub xacro writes the gz_ros2_control plugin for a gz_ros2_control_demos
    // file, as the installed files have it.
    let xacro = |file: &Path, arguments: &[String]| -> Result<String, String> {
        let plugin = if file.to_string_lossy().contains("gz_ros2_control_demos") {
            "<robot name=\"fixture\"><gazebo><plugin filename=\"gz_ros2_control-system\"/></gazebo></robot>"
        } else {
            "<robot name=\"fixture\"/>"
        };
        Ok(format!(
            "<?xml version=\"1.0\"?>\n<!-- xacro {}{} -->\n{plugin}\n",
            file.display(),
            arguments
                .iter()
                .map(|a| format!(" {a}"))
                .collect::<String>()
        ))
    };
    let environment = Environment {
        prefixes: prefixes.to_vec(),
        runtime_prefix: prefix.clone(),
        environment: Default::default(),
        xacro: &xacro,
    };
    let arguments: Vec<(String, String)> = arguments
        .iter()
        .map(|(n, v)| ((*n).into(), (*v).into()))
        .collect();
    let launch = environment.launch_file(package, file).unwrap();
    let record = if row == "C05" {
        vec!["/joint_states".to_owned()]
    } else {
        Vec::new()
    };
    let result = match evaluation {
        None => convert(&launch, &arguments, &record, &environment),
        Some(evaluation) => {
            static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let directory = std::env::temp_dir().join(format!(
                "rosm-evaluate-{}-{}",
                std::process::id(),
                RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&directory).unwrap();
            let context = directory.join("context.json");
            std::fs::write(
                &context,
                serde_json::json!({
                    "selection": {"runtime_prefix": evaluation.runtime_prefix, "overlays": []},
                    "effective": {"runtime_artifacts": {}, "overlays": []}
                })
                .to_string(),
            )
            .unwrap();
            let assets = RuntimeAssets::resolve(Some(&repository())).unwrap();
            let mut context_environment = evaluation.environment.clone();
            let ament = prefixes.iter().map(|p| p.display().to_string());
            context_environment.insert(
                "AMENT_PREFIX_PATH".into(),
                ament.collect::<Vec<_>>().join(":"),
            );
            let evaluator = |file: &Path, arguments: &[(String, String)]| {
                evaluate_python_launch_file(
                    &evaluation.python,
                    &assets,
                    &context,
                    file,
                    arguments,
                    &context_environment,
                )
            };
            let result = evaluate(
                &launch,
                &arguments,
                &record,
                &environment,
                &evaluation.workspace,
                &evaluator,
            );
            std::fs::remove_dir_all(&directory).unwrap();
            result
        }
    };
    // The worker gives absolute paths; the golden files hold them relative.
    let here = format!("{}/", env!("CARGO_MANIFEST_DIR"));
    let relative = |text: String| text.replace(&here, "");
    match result {
        Ok(conversion) => {
            let mut outputs = vec![
                (
                    format!("{row}.sim.yaml"),
                    relative(conversion.configuration),
                ),
                (
                    format!("{row}.report.txt"),
                    relative(conversion.report.text()),
                ),
            ];
            for (name, text) in conversion.files {
                outputs.push((format!("{row}.{name}"), relative(text)));
            }
            outputs
        }
        Err(sentence) => vec![(format!("{row}.refused.txt"), relative(sentence) + "\n")],
    }
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// The rows that need evaluation (#324): C39 is robotica-PIA
/// `fsm_demo/launch/sim.launch.py` (Apache-2.0) byte for byte with each of
/// its worlds, E3 has the shape of the GPL row C40 and W1 the shape of the
/// class O row C31. They run the description worker with `--evaluate` under
/// the system python3 and the stub launch library.
const EVALUATED_ROWS: &[Row] = &[
    ("C39", "fsm_demo", "sim.launch.py", &[]),
    (
        "C39-empty",
        "fsm_demo",
        "sim.launch.py",
        &[("world", "empty")],
    ),
    (
        "C39-corridor",
        "fsm_demo",
        "sim.launch.py",
        &[("world", "corridor")],
    ),
    ("E3", "rosm_fixture_python", "lab.launch.py", &[]),
    (
        "E3-eight",
        "rosm_fixture_python",
        "lab.launch.py",
        &[("track", "eight"), ("delay", "2")],
    ),
    ("W1", "rosm_fixture_python", "writes.launch.py", &[]),
    ("N1", "rosm_fixture_python", "two_robots.launch.py", &[]),
];

/// Two namespaced robots (#325, spec #320 Q7 and Q16): each Gazebo model is
/// `ns_robot`, the ROS names get `/ns`, the Gazebo names too when the bridge
/// expands them, and each helper runs in its namespace. Each spawner chain
/// keeps the OnProcessExit order of its own robot.
#[test]
fn two_namespaced_robots_get_their_names_topics_and_spawner_chains() {
    let outputs = read_row(
        "N1",
        "rosm_fixture_python",
        "two_robots.launch.py",
        &[],
        Some(&stub_evaluation()),
    );
    let configuration = rosm_runtime::simulation_v3::read(&outputs[0].1).unwrap();
    let models: Vec<&str> = configuration
        .models
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(models, ["robot1_bot", "robot2_bot"]);
    let bridge = configuration.bridge.unwrap();
    let topics: Vec<(&str, &str)> = bridge
        .mappings
        .iter()
        .map(|m| (m.gz_topic.as_str(), m.ros_topic.as_str()))
        .collect();
    assert_eq!(
        topics,
        [
            ("/clock", "/clock"),
            ("/robot1/cmd_vel", "/robot1/cmd_vel"),
            ("/robot1/odom", "/robot1/odom"),
            ("/robot2/cmd_vel", "/robot2/cmd_vel"),
            ("/robot2/odom", "/robot2/odom"),
        ]
    );
    let helper = |name: &str| {
        configuration
            .helpers
            .iter()
            .find(|h| h.name == name)
            .unwrap_or_else(|| panic!("no helper {name}: {:?}", configuration.helpers))
    };
    assert!(helper("robot2_rsp").argv.ends_with(&[
        "--ros-args".into(),
        "-r".into(),
        "__ns:=/robot2".into()
    ]));
    assert_eq!(
        helper("robot2_rsp").node.as_deref(),
        Some("/robot2/robot_state_publisher")
    );
    let broadcaster = helper("robot2_joint_state_broadcaster");
    assert!(
        broadcaster
            .argv
            .ends_with(&["-r".into(), "__ns:=/robot2".into()])
    );
    let after = broadcaster.after.as_ref().unwrap();
    assert_eq!(after.model.as_deref(), Some("robot2_bot"));
    let after = helper("robot2_diff_drive_controller")
        .after
        .as_ref()
        .unwrap();
    assert_eq!(
        after.helper.as_deref(),
        Some("robot2_joint_state_broadcaster")
    );
}

/// A robot with the gz_ros2_control plugin converts only when the
/// environment has the package, and the refusal is a sentence (#325).
#[test]
fn a_gz_ros2_control_robot_needs_the_package_in_the_environment() {
    let refused = read_row_in(
        "C28",
        "gz_ros2_control_demos",
        "cart_example_position.launch.py",
        &[],
        None,
        &fixture_prefixes(false),
    );
    assert_eq!(
        refused,
        [(
            "C28.refused.txt".to_owned(),
            NO_GZ_ROS2_CONTROL.replace("{model}", "cart") + "\n"
        )]
    );
    let converted = outputs(
        "C28",
        "gz_ros2_control_demos",
        "cart_example_position.launch.py",
        &[],
    );
    assert!(
        converted[1]
            .1
            .contains("model cart uses the gz_ros2_control plugin, which the environment has"),
        "{converted:?}"
    );
}

fn compare(rows: &[(String, String)], failures: &mut Vec<String>) {
    let expected = fixtures().join("expected");
    let bless = std::env::var_os("ROSM_BLESS").is_some();
    for (name, text) in rows {
        let path = expected.join(name);
        if bless {
            std::fs::create_dir_all(&expected).unwrap();
            std::fs::write(&path, text).unwrap();
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
            failures.push(format!("{name}:\n{text}"));
        }
    }
}

#[test]
fn each_evaluated_fixture_gives_its_golden_files() {
    let mut failures = Vec::new();
    for (row, package, file, arguments) in EVALUATED_ROWS {
        let outputs = read_row(row, package, file, arguments, Some(&stub_evaluation()));
        compare(&outputs, &mut failures);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The text reader stops at C39 and E3 with the sentence that names
/// `--evaluate`; evaluation converts them.
#[test]
fn the_text_reader_stops_where_evaluation_converts() {
    for (row, package, file, arguments) in &EVALUATED_ROWS[..5] {
        let text = outputs(row, package, file, arguments);
        assert!(text[0].1.trim_end().ends_with(EVALUATE), "{row}: {text:?}");
        let evaluated = read_row(row, package, file, arguments, Some(&stub_evaluation()));
        assert!(
            evaluated[0].0.ends_with(".sim.yaml"),
            "{row}: {evaluated:?}"
        );
    }
}

/// No launch-file process starts while a file is converted with
/// `--evaluate` (#324 criterion 4). The fixture `gz_sim.launch.py` raises
/// when it is loaded, and `create`, `parameter_bridge`,
/// `robot_state_publisher` and `gz` on the PATH write a marker when they
/// start.
#[test]
fn evaluation_starts_no_launch_file_process() {
    let marker = std::env::temp_dir().join(format!("rosm-evaluate-marker-{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let mut evaluation = stub_evaluation();
    evaluation.environment = BTreeMap::from([
        (
            "ROSM_FIXTURE_MARKER".to_owned(),
            marker.display().to_string(),
        ),
        (
            "PATH".to_owned(),
            format!("{}:/usr/bin:/bin", fixtures().join("bin").display()),
        ),
    ]);
    for (row, package, file, arguments) in &EVALUATED_ROWS[..5] {
        let outputs = read_row(row, package, file, arguments, Some(&evaluation));
        assert!(outputs[0].0.ends_with(".sim.yaml"), "{row}: {outputs:?}");
        assert!(
            outputs[1].1.contains("from the gz_sim.launch.py include"),
            "{row}: {outputs:?}"
        );
    }
    assert!(
        !marker.exists(),
        "a launch-file process started: {}",
        std::fs::read_to_string(&marker).unwrap_or_default()
    );
}

#[test]
fn evaluation_refuses_a_launch_file_outside_the_workspace() {
    let mut evaluation = stub_evaluation();
    evaluation.workspace = fixtures().join("expected");
    let outputs = read_row("C39", "fsm_demo", "sim.launch.py", &[], Some(&evaluation));
    let file = "tests/fixtures/from_launch/prefix/share/fsm_demo/launch/sim.launch.py";
    let workspace = fixtures().join("expected").display().to_string();
    let workspace = workspace.replace(&format!("{}/", env!("CARGO_MANIFEST_DIR")), "");
    assert_eq!(
        outputs,
        [(
            "C39.refused.txt".to_owned(),
            OUTSIDE_WORKSPACE
                .replace("{file}", file)
                .replace("{workspace}", &workspace)
                + "\n"
        )]
    );
}

/// The real launch library (#324): set `ROSM_EXAMPLE_PREFIX` to a RoboStack
/// Jazzy environment with launch_ros, such as the robotica-PIA kit's
/// `rosm/.pixi/envs/default`. Each Python row the text reader converts
/// gives the same files when it is evaluated, and each evaluated row gives
/// the same files as under the stub library.
#[test]
#[ignore = "requires a RoboStack Jazzy environment; set ROSM_EXAMPLE_PREFIX"]
fn the_real_launch_library_gives_the_same_files() {
    let prefix =
        PathBuf::from(std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"));
    let real = Evaluation {
        python: prefix.join("bin/python"),
        runtime_prefix: prefix,
        workspace: fixtures(),
        environment: BTreeMap::new(),
    };
    let mut failures = Vec::new();
    let mut compared = 0;
    for (row, package, file, arguments) in ROWS.iter().chain(EVALUATED_ROWS) {
        if !file.ends_with(".py") || row.starts_with('E') && !row.starts_with("E3") {
            continue;
        }
        let expected = if EVALUATED_ROWS.iter().any(|r| r.0 == *row) {
            read_row(row, package, file, arguments, Some(&stub_evaluation()))
        } else {
            outputs(row, package, file, arguments)
        };
        // C35 reads its robot description with open(); evaluation sees the text, not the file.
        if *row == "C35" {
            continue;
        }
        // A long absolute path is folded in YAML before it is made relative.
        let unfold = |rows: Vec<(String, String)>| -> Vec<(String, String)> {
            rows.into_iter()
                .map(|(name, text)| (name, text.replace(">-\n  ", "").replace(">-\n    ", "")))
                .collect()
        };
        let evaluated = unfold(read_row(row, package, file, arguments, Some(&real)));
        let expected = unfold(expected);
        compared += 1;
        if evaluated != expected {
            failures.push(format!("{row}:\n{evaluated:#?}\nexpected:\n{expected:#?}"));
        }
    }
    println!("{compared} rows compared");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn each_fixture_gives_its_golden_files() {
    let expected = fixtures().join("expected");
    let bless = std::env::var_os("ROSM_BLESS").is_some();
    let mut failures = Vec::new();
    for (row, package, file, arguments) in ROWS {
        for (name, text) in outputs(row, package, file, arguments) {
            let path = expected.join(&name);
            if bless {
                std::fs::create_dir_all(&expected).unwrap();
                std::fs::write(&path, &text).unwrap();
            } else if std::fs::read_to_string(&path).ok().as_deref() != Some(&text) {
                failures.push(format!("{name}:\n{text}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The coverage of section 5: each static-readable row converts, fully or
/// with named warnings, and each evaluation row stops with the sentence.
#[test]
fn every_static_row_converts_and_every_stop_names_evaluate() {
    for (row, package, file, arguments) in ROWS {
        let outputs = outputs(row, package, file, arguments);
        let refused = outputs
            .iter()
            .find(|(name, _)| name.ends_with(".refused.txt"));
        if !row.starts_with('E') {
            assert!(refused.is_none(), "{row}: {refused:?}");
            let report = &outputs[1].1;
            for section in [
                "converted:\n",
                "dropped:\n",
                "skipped bridge entries:\n",
                "refused:\n",
            ] {
                assert!(report.contains(section), "{row}: {report}");
            }
        } else {
            let (_, sentence) = refused.expect("an evaluation row stops");
            assert!(sentence.trim_end().ends_with(EVALUATE), "{row}: {sentence}");
        }
    }
}

/// Reading the same file twice gives the same bytes.
#[test]
fn the_output_is_deterministic() {
    for (row, package, file, arguments) in ROWS {
        assert_eq!(
            outputs(row, package, file, arguments),
            outputs(row, package, file, arguments)
        );
    }
}

/// The window asks for the declared arguments (#326): the text reader gives
/// them with defaults, choices and descriptions, also from a file whose
/// `OpaqueFunction` stops the conversion. A default made of substitutions
/// is shown as written and is not required.
#[test]
fn the_declared_arguments_come_with_defaults_and_choices() {
    let prefix = PathBuf::from("tests/fixtures/from_launch/prefix");
    let xacro = |_: &Path, _: &[String]| -> Result<String, String> { Ok(String::new()) };
    let environment = Environment {
        prefixes: vec![prefix.clone()],
        runtime_prefix: prefix,
        environment: Default::default(),
        xacro: &xacro,
    };
    let declared = |package: &str, file: &str| {
        declared_arguments(
            &environment.launch_file(package, file).unwrap(),
            &environment,
        )
        .unwrap()
    };
    assert_eq!(
        declared("fsm_demo", "sim.launch.py"),
        [LaunchArgument {
            name: "world".into(),
            default: Some("obstacles".into()),
            description: Some(
                "Gazebo world to load. Choices: empty | obstacles | corridor. SDF files live in share/fsm_demo/worlds/."
                    .into()
            ),
            choices: vec!["empty".into(), "obstacles".into(), "corridor".into()],
        }]
    );
    let spawn = declared("rosm_fixture_docs", "spawn.launch.xml");
    assert_eq!(spawn.len(), 8, "{spawn:?}");
    assert_eq!(
        spawn[0].default.as_deref(),
        Some("$(FindPackageShare)/models/diff_drive/model.sdf")
    );
    assert_eq!(spawn[1].default.as_deref(), Some("rover"));
    assert!(
        spawn
            .iter()
            .all(|a| !a.is_required() && a.choices.is_empty())
    );
}

/// The conversion writes nothing into the workspace (#326): evaluating each
/// row leaves every file of the fixture workspace as it was.
#[test]
fn a_conversion_writes_nothing_into_the_workspace() {
    fn files(folder: &Path, out: &mut Vec<(PathBuf, u64, std::time::SystemTime)>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.ends_with("expected") {
                continue;
            }
            let metadata = entry.metadata().unwrap();
            if metadata.is_dir() {
                files(&path, out);
            } else {
                out.push((path, metadata.len(), metadata.modified().unwrap()));
            }
        }
    }
    let snapshot = || {
        let mut out = Vec::new();
        files(&fixtures(), &mut out);
        out.sort();
        out
    };
    let before = snapshot();
    for (row, package, file, arguments) in EVALUATED_ROWS {
        read_row(row, package, file, arguments, Some(&stub_evaluation()));
        outputs(row, package, file, arguments);
    }
    assert_eq!(snapshot(), before);
}

/// How the coverage table reads a corpus row (#327, spec #320 Q20).
#[derive(Clone, Copy, PartialEq)]
enum Read {
    /// The text reader.
    Text,
    /// `--evaluate` under the stub launch library.
    Evaluate,
    /// Out of scope (Q20); the fixture shows the refusal.
    Out,
}

/// One row of docs/research/launch-to-simulation-corpus.md section 2: the
/// fixture that stands for it, how it is read and a note.
struct Corpus {
    row: &'static str,
    read: Read,
    package: &'static str,
    file: &'static str,
    arguments: &'static [(&'static str, &'static str)],
    note: &'static str,
}

const fn row(
    row: &'static str,
    read: Read,
    package: &'static str,
    file: &'static str,
    note: &'static str,
) -> Corpus {
    Corpus {
        row,
        read,
        package,
        file,
        arguments: &[],
        note,
    }
}

const PINNED: &str = "upstream file at the pinned commit";
const DEMOS: &str = "ros_gz_sim_demos";
const TB3: &str = "turtlebot3_gazebo";

/// The 40 corpus rows. "Own fixture" rows hold the shape of a row whose
/// licence keeps its text out of the repository (Q19).
const CORPUS: &[Corpus] = &[
    Corpus {
        arguments: &[("rviz", "false")],
        ..row("C01", Read::Text, DEMOS, "camera.launch.py", PINNED)
    },
    row("C02", Read::Text, DEMOS, "diff_drive.launch.py", PINNED),
    row(
        "C03",
        Read::Text,
        DEMOS,
        "gpu_lidar_bridge.launch.py",
        PINNED,
    ),
    row("C04", Read::Text, DEMOS, "image_bridge.launch.py", PINNED),
    row("C05", Read::Text, DEMOS, "tf_bridge.launch.py", PINNED),
    row(
        "C06",
        Read::Evaluate,
        DEMOS,
        "joint_states.launch.py",
        PINNED,
    ),
    row(
        "C07",
        Read::Text,
        DEMOS,
        "rgbd_camera_bridge.launch.py",
        PINNED,
    ),
    row("C08", Read::Text, DEMOS, "imu.launch.py", PINNED),
    row("C09", Read::Text, DEMOS, "navsat_gpsfix.launch.py", PINNED),
    row(
        "C10",
        Read::Text,
        DEMOS,
        "robot_description_publisher.launch.py",
        PINNED,
    ),
    row("C11", Read::Text, DEMOS, "diff_drive.launch.xml", PINNED),
    row("C12", Read::Text, DEMOS, "camera.launch.xml", PINNED),
    row("C13", Read::Text, DEMOS, "tf_bridge.launch.xml", PINNED),
    row(
        "C14",
        Read::Text,
        DEMOS,
        "rgbd_camera_bridge.launch.xml",
        PINNED,
    ),
    row(
        "C15",
        Read::Evaluate,
        TB3,
        "turtlebot3_world.launch.py",
        PINNED,
    ),
    row(
        "C16",
        Read::Evaluate,
        TB3,
        "spawn_turtlebot3.launch.py",
        PINNED,
    ),
    row(
        "C17",
        Read::Evaluate,
        TB3,
        "robot_state_publisher.launch.py",
        PINNED,
    ),
    row(
        "C18",
        Read::Evaluate,
        TB3,
        "turtlebot3_dqn_stage1.launch.py",
        PINNED,
    ),
    row(
        "C19",
        Read::Text,
        "turtlebot4_gz_bringup",
        "sim.launch.py",
        PINNED,
    ),
    row(
        "C20",
        Read::Evaluate,
        "turtlebot4_gz_bringup",
        "turtlebot4_spawn.launch.py",
        PINNED,
    ),
    row(
        "C21",
        Read::Evaluate,
        "turtlebot4_gz_bringup",
        "ros_gz_bridge.launch.py",
        PINNED,
    ),
    row(
        "C22",
        Read::Text,
        "nav2_minimal_tb3_sim",
        "spawn_tb3.launch.py",
        PINNED,
    ),
    row(
        "C23",
        Read::Evaluate,
        "nav2_minimal_tb4_sim",
        "simulation.launch.py",
        PINNED,
    ),
    row(
        "C24",
        Read::Text,
        "nav2_minimal_tb4_sim",
        "spawn_tb4.launch.py",
        PINNED,
    ),
    row(
        "C25",
        Read::Evaluate,
        "nav2_bringup",
        "tb3_simulation_launch.py",
        PINNED,
    ),
    row(
        "C26",
        Read::Evaluate,
        "nav2_bringup",
        "unique_multi_tb3_simulation_launch.py",
        PINNED,
    ),
    row(
        "C27",
        Read::Evaluate,
        "gz_ros2_control_demos",
        "diff_drive_example.launch.py",
        PINNED,
    ),
    row(
        "C28",
        Read::Text,
        "gz_ros2_control_demos",
        "cart_example_position.launch.py",
        PINNED,
    ),
    row(
        "C29",
        Read::Text,
        "gz_ros2_control_demos",
        "gripper_mimic_joint_example_position.launch.xml",
        PINNED,
    ),
    // The evaluation context has no HOME, the default of setup_path.
    Corpus {
        arguments: &[("setup_path", "/nonexistent/clearpath/")],
        ..row(
            "C30",
            Read::Evaluate,
            "clearpath_gz",
            "gz_sim.launch.py",
            PINNED,
        )
    },
    row(
        "C31",
        Read::Out,
        "rosm_fixture_python",
        "writes.launch.py",
        "own fixture W1 (shape of C31, BSD-3; out of scope by Q20)",
    ),
    row(
        "C32",
        Read::Text,
        "rosm_fixture_circuit",
        "circuit.launch.py",
        "own fixture (shape of C32, GPL-3.0)",
    ),
    row(
        "C33",
        Read::Evaluate,
        "rosm_fixture_python",
        "car.launch.py",
        "own fixture (shape of C33, GPL-3.0)",
    ),
    row(
        "C34",
        Read::Text,
        "rosm_fixture_bot",
        "sim.launch.py",
        "own fixture (shape of C34, no licence)",
    ),
    row(
        "C35",
        Read::Text,
        "ros_gz_example_bringup",
        "diff_drive.launch.py",
        PINNED,
    ),
    row(
        "C36",
        Read::Text,
        "rosm_fixture_docs",
        "server.launch.xml",
        "own fixture (shape of C36, CC-BY-4.0)",
    ),
    row(
        "C37",
        Read::Text,
        "rosm_fixture_docs",
        "imu.launch.py",
        "own fixture (shape of C37, CC-BY-4.0)",
    ),
    row(
        "C38",
        Read::Text,
        "rosm_fixture_docs",
        "spawn.launch.xml",
        "own fixture (shape of C38, CC-BY-4.0)",
    ),
    row("C39", Read::Evaluate, "fsm_demo", "sim.launch.py", PINNED),
    row(
        "C40",
        Read::Evaluate,
        "rosm_fixture_python",
        "lab.launch.py",
        "own fixture E3 (shape of C40, GPL-3.0); the real file runs in the lab check",
    ),
];

/// The evaluation of the coverage table: the stub launch library, or the
/// RoboStack environment of `ROSM_COVERAGE_PREFIX`. The environment comes
/// first, so a row and its includes are the installed files; the
/// environment's files are outside the fixture workspace, so the workspace
/// is `/`. The TurtleBot3 rows read `TURTLEBOT3_MODEL`.
fn coverage_evaluation(real: Option<&Path>) -> (Evaluation, Vec<PathBuf>) {
    let mut evaluation = stub_evaluation();
    evaluation.environment = BTreeMap::from([("TURTLEBOT3_MODEL".into(), "burger".into())]);
    let mut prefixes = fixture_prefixes(true);
    if let Some(real) = real {
        evaluation.python = real.join("bin/python");
        evaluation.runtime_prefix = real.to_path_buf();
        evaluation.workspace = PathBuf::from("/");
        prefixes.insert(0, real.to_path_buf());
    }
    (evaluation, prefixes)
}

/// The result of one row: converted, converted with warnings (the counts of
/// the dropped, skipped and refused lines) or refused with its sentence.
fn coverage_result(outputs: &[(String, String)]) -> String {
    if outputs[0].0.ends_with(".refused.txt") {
        return format!("refused: {}", outputs[0].1.trim_end());
    }
    let report = &outputs[1].1;
    let count = |title: &str| {
        report
            .split(&format!("{title}:\n"))
            .nth(1)
            .unwrap_or_default()
            .lines()
            .take_while(|line| line.starts_with("  "))
            .filter(|line| line.trim() != "none")
            .count()
    };
    let (dropped, skipped, refused) = (
        count("dropped"),
        count("skipped bridge entries"),
        count("refused"),
    );
    if dropped + skipped + refused == 0 {
        "converted".into()
    } else {
        format!("converted with warnings ({dropped} dropped, {skipped} skipped, {refused} refused)")
    }
}

/// The coverage table: one line for each corpus row. A panic is a crash.
fn coverage_table(real: Option<&Path>) -> (String, Vec<String>) {
    let (evaluation, prefixes) = coverage_evaluation(real);
    let fixture = fixture_prefixes(true);
    let mut table = String::from("| Row | Read | Result | Fixture |\n| --- | --- | --- | --- |\n");
    let mut crashes = Vec::new();
    for corpus in CORPUS {
        let evaluate = corpus.read != Read::Text;
        let outputs = std::panic::catch_unwind(|| {
            read_row_in(
                corpus.row,
                corpus.package,
                corpus.file,
                corpus.arguments,
                evaluate.then_some(&evaluation),
                // The text reader runs no Python: it reads the fixtures.
                if evaluate { &prefixes } else { &fixture },
            )
        });
        let result = match outputs {
            Ok(outputs) => coverage_result(&outputs),
            Err(_) => {
                crashes.push(corpus.row.to_owned());
                "crash".into()
            }
        };
        let result = match real {
            Some(real) => result.replace(&real.display().to_string(), "<env>"),
            None => result,
        };
        let read = match corpus.read {
            Read::Text => "text",
            Read::Evaluate => "--evaluate",
            Read::Out => "out of scope",
        };
        table += &format!(
            "| {} | {read} | {} | `{}/{}`: {} |\n",
            corpus.row,
            result.replace('|', "\\|").replace('\n', " "),
            corpus.package,
            corpus.file,
            corpus.note
        );
    }
    (table, crashes)
}

/// Writes or compares the table between `<!-- {marker}:start -->` and
/// `<!-- {marker}:end -->` of docs/validation/launch-corpus-coverage.md.
fn compare_published(marker: &str, table: &str) {
    let path = repository().join("docs/validation/launch-corpus-coverage.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let (start, end) = (
        format!("<!-- {marker}:start -->\n"),
        format!("<!-- {marker}:end -->"),
    );
    let from = text.find(&start).expect("the start marker") + start.len();
    let to = text.find(&end).expect("the end marker");
    if std::env::var_os("ROSM_BLESS").is_some() {
        std::fs::write(&path, format!("{}{table}{}", &text[..from], &text[to..])).unwrap();
    } else {
        assert_eq!(&text[from..to], table, "the published coverage table");
    }
}

/// The coverage table of spec #320 Q20 as a test (#327): each of the 40
/// corpus rows is converted, converted with warnings or refused with a
/// sentence, no row crashes, and the table is the published one.
#[test]
fn the_corpus_coverage_table_is_the_published_one() {
    assert_eq!(CORPUS.len(), 40);
    let (table, crashes) = coverage_table(None);
    assert!(crashes.is_empty(), "crashed: {crashes:?}\n{table}");
    compare_published("fixtures", &table);
}

/// The same table in a RoboStack Jazzy environment that has the packages
/// the evaluated rows include: set `ROSM_COVERAGE_PREFIX`.
#[test]
#[ignore = "requires a RoboStack Jazzy environment with the corpus packages; set ROSM_COVERAGE_PREFIX"]
fn the_corpus_coverage_table_in_a_real_environment() {
    let real =
        PathBuf::from(std::env::var("ROSM_COVERAGE_PREFIX").expect("set ROSM_COVERAGE_PREFIX"));
    let (table, crashes) = coverage_table(Some(&real));
    assert!(crashes.is_empty(), "crashed: {crashes:?}\n{table}");
    compare_published("environment", &table);
}

/// `image_bridge` publishes through image_transport (#327): when the
/// environment has the compressed plugin, a republish helper gives
/// `<topic>/compressed`; without it, no helper is written (C04 golden).
#[test]
fn an_image_bridge_topic_gets_its_compressed_topic_when_the_plugin_is_installed() {
    let plugin = std::env::temp_dir().join(format!("rosm-compressed-{}", std::process::id()));
    let packages = plugin.join("share/ament_index/resource_index/packages");
    std::fs::create_dir_all(&packages).unwrap();
    std::fs::write(packages.join("compressed_image_transport"), "").unwrap();
    let mut prefixes = fixture_prefixes(true);
    prefixes.push(plugin.clone());
    let outputs = read_row_in("C04", DEMOS, "image_bridge.launch.py", &[], None, &prefixes);
    std::fs::remove_dir_all(&plugin).unwrap();
    let configuration = &outputs[0].1;
    assert!(
        configuration.contains("name: camera_compressed")
            && configuration.contains("out/compressed:=/camera/compressed")
            && configuration.contains("__node:=rgbd_camera_depth_image_compressed"),
        "{configuration}"
    );
    assert!(
        outputs[1].1.contains(
            "helper camera_compressed: image_transport republish of /camera to /camera/compressed"
        ),
        "{}",
        outputs[1].1
    );
}
