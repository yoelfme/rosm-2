//! Golden tests of the launch-to-simulation converter (#323): each corpus
//! fixture gives a byte-identical `.sim.yaml`, report and written files.
//! `fixtures/from_launch/MANIFEST` names the source of each fixture. Set
//! `ROSM_BLESS=1` to write the expected files again.
use rosm_workspace::from_launch::{EVALUATE, Environment, convert};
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
    let prefix = PathBuf::from("tests/fixtures/from_launch/prefix");
    let xacro = |file: &Path, arguments: &[String]| -> Result<String, String> {
        Ok(format!(
            "<?xml version=\"1.0\"?>\n<!-- xacro {}{} -->\n<robot name=\"fixture\"/>\n",
            file.display(),
            arguments
                .iter()
                .map(|a| format!(" {a}"))
                .collect::<String>()
        ))
    };
    let environment = Environment {
        prefixes: vec![prefix.clone()],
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
    match convert(&launch, &arguments, &record, &environment) {
        Ok(conversion) => {
            let mut outputs = vec![
                (format!("{row}.sim.yaml"), conversion.configuration.clone()),
                (format!("{row}.report.txt"), conversion.report.text()),
            ];
            for (name, text) in conversion.files {
                outputs.push((format!("{row}.{name}"), text));
            }
            outputs
        }
        Err(sentence) => vec![(format!("{row}.refused.txt"), sentence + "\n")],
    }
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
