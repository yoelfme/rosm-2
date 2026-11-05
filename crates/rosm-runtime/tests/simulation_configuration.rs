//! The simulation configuration v2 reader of the `reset-run` coordinator
//! (#189, spec #181): resolution against the file's folder and the runtime
//! selection, and each refusal text, driven through the public verb.
use std::fs;
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    // Two tests can share a nanosecond stamp; the counter keeps the names apart.
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "rosm-simulation-configuration-{}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    fs::canonicalize(path).unwrap()
}

/// An inert runtime selection beside the configuration: a prefix whose
/// `bin/python` is a shell script that exits 0, so an accepted configuration
/// passes the recorder check, writes its evidence and stops at the observer.
fn runtime(root: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(root.join("prefix/conda-meta")).unwrap();
    fs::create_dir_all(root.join("prefix/bin")).unwrap();
    fs::write(root.join("prefix/bin/python"), "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(
        root.join("prefix/bin/python"),
        fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    fs::write(root.join("prefix/pixi.lock"), "version: 7\n").unwrap();
    let path = root.join("runtime.json");
    fs::write(
        &path,
        r#"{"runtime_prefix":"prefix","runtime_lock":"prefix/pixi.lock","overlays":["overlay"],"domain":173,
        "discovery":{"range":"SUBNET","static_peers":[]},"cwd":".","context_generation":4,"run":null}"#,
    )
    .unwrap();
    path
}

const WORLD: &str = "<sdf version='1.9'><world name='lab'><model name='crate'><pose>1 2 3 0 0 0</pose></model></world></sdf>";

/// A complete v2 configuration with relative paths, as JSON text.
fn v2() -> serde_json::Value {
    serde_json::json!({"version":2,"world":"worlds/lab.sdf","world_name":"lab",
        "scope_topics":["/clock"],"record_topics":[]})
}

/// Opens `configuration` through `rosm-supervisor reset-run`, with the
/// inert runtime selection; returns the stderr text and the evidence folder.
fn open(root: &Path, configuration: &serde_json::Value) -> (String, PathBuf) {
    open_world(root, configuration, WORLD)
}

fn open_world(root: &Path, configuration: &serde_json::Value, world: &str) -> (String, PathBuf) {
    open_file(
        root,
        "simulation.json",
        &serde_json::to_string(configuration).unwrap(),
        world,
    )
}

/// Opens the text as the file `name`, so a v3 file has its `.sim.yaml` name.
fn open_file(root: &Path, name: &str, text: &str, world: &str) -> (String, PathBuf) {
    fs::create_dir_all(root.join("worlds")).unwrap();
    fs::write(root.join("worlds/lab.sdf"), world).unwrap();
    let file = root.join(name);
    fs::write(&file, text).unwrap();
    let evidence = root.join("run");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("reset-run")
        .arg(&file)
        .arg(runtime(root))
        .arg(root.join("harmonic-native"))
        .arg(&evidence)
        .env(
            "ROSM_REPOSITORY",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        )
        // The domain locks of this fixture stay apart from real sessions (#303).
        .env("TMPDIR", root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    (
        String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        evidence,
    )
}

#[test]
fn a_v1_file_is_refused_naming_the_first_field_that_moved_to_the_runtime_selection() {
    let root = fixture();
    let v1 = serde_json::json!({"ros_prefix":"/p","harmonic_prefix":"/h","harmonic_native":"/n","domain":84,
        "context_generation":3,"run_id":"reset-proof","program":[],"scope_topics":["/clock"],"record_topics":[]});
    assert_eq!(
        open(&root, &v1).0,
        "simulation configuration version 2 is required; the field ros_prefix moved to the runtime selection"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_v1_field_with_no_successor_is_refused_as_removed() {
    let root = fixture();
    let mut file = v2();
    file["program"] = serde_json::json!([]);
    assert_eq!(
        open(&root, &file).0,
        "simulation configuration version 2 is required; the field program was removed"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_or_other_version_is_refused() {
    let root = fixture();
    let mut file = v2();
    file.as_object_mut().unwrap().remove("version");
    assert_eq!(
        open(&root, &file).0,
        "simulation configuration version 2 is required; the field version is missing"
    );
    file["version"] = serde_json::json!(1);
    assert_eq!(
        open(&root, &file).0,
        "simulation configuration version 2 is required; the field version is 1"
    );
    file["version"] = serde_json::json!(2.5);
    assert_eq!(
        open(&root, &file).0,
        "simulation configuration version 2 is required; the field version is 2.5"
    );
    fs::remove_dir_all(root).unwrap();
}

/// A `version` written as `2.0` is the number 2 (review of spec #181, #189):
/// the file opens as a v2 file.
#[test]
fn an_integer_valued_version_2_0_is_accepted() {
    let root = fixture();
    let mut file = v2();
    file["version"] = serde_json::json!(2.0);
    let (stderr, evidence) = open(&root, &file);
    assert!(evidence.join("selection.json").is_file(), "{stderr}");
    fs::remove_dir_all(root).unwrap();
}

/// A world that loads the UserCommands system, as the lab's worlds do; the
/// `/world/<name>/create` service that spawn needs exists only with it (#198).
const SPAWN_WORLD: &str = "<sdf version='1.9'><world name='lab'><plugin filename='gz-sim-user-commands-system' name='gz::sim::systems::UserCommands'/><model name='crate'><pose>1 2 3 0 0 0</pose></model></world></sdf>";

fn box_model() -> serde_json::Value {
    serde_json::json!({"name":"box","source":"models/box.sdf",
        "pose":{"position":[1.0,2.0,0.5],"orientation":[0.0,0.0,0.0,1.0]}})
}

/// `models` and `resource_paths` (#200, spec #182): a model's source is a
/// path relative to the file's folder or a `model://` URI, resource paths
/// resolve against the file's folder, and both reach `selection.json`;
/// `world.json` records the models under `models`.
#[test]
fn models_and_resource_paths_resolve_against_the_file_and_reach_the_resolved_selection() {
    let root = fixture();
    fs::create_dir_all(root.join("assets")).unwrap();
    let mut file = v2();
    let mut burger = box_model();
    burger["name"] = serde_json::json!("burger");
    burger["source"] = serde_json::json!("model://turtlebot3_burger");
    file["models"] = serde_json::json!([box_model(), burger]);
    file["resource_paths"] = serde_json::json!(["assets"]);
    let (stderr, evidence) = open_world(&root, &file, SPAWN_WORLD);
    let selection: serde_json::Value = serde_json::from_reader(
        fs::File::open(evidence.join("selection.json")).unwrap_or_else(|_| panic!("{stderr}")),
    )
    .unwrap();
    assert_eq!(
        selection["models"][0]["source"],
        serde_json::json!(root.join("models/box.sdf"))
    );
    assert_eq!(
        selection["models"][0]["pose"]["position"],
        serde_json::json!([1.0, 2.0, 0.5])
    );
    assert_eq!(
        selection["models"][1]["source"],
        "model://turtlebot3_burger"
    );
    assert_eq!(
        selection["resource_paths"],
        serde_json::json!([root.join("assets")])
    );
    let world: serde_json::Value =
        serde_json::from_reader(fs::File::open(evidence.join("world.json")).unwrap()).unwrap();
    assert_eq!(world["models"][1]["name"], "burger");
    fs::remove_dir_all(root).unwrap();
}

/// A model without a name, a source or a finite pose is refused naming the
/// model (#200): the checks read the raw value like the helpers' do, so a
/// missing field and a pose that is not seven numbers both name
/// `models[{index}]`. A non-finite number cannot arrive: the JSON reader
/// refuses `1e999` as "number out of range" before the pose check.
#[test]
fn a_model_without_a_name_a_source_or_a_finite_pose_is_refused_naming_the_model() {
    let root = fixture();
    assert!(
        serde_json::from_str::<serde_json::Value>("1e999")
            .unwrap_err()
            .to_string()
            .starts_with("number out of range")
    );
    for (field, value, refusal) in [
        ("name", None, "models[0] has no name"),
        ("source", None, "models[0] has no source"),
        (
            "pose",
            None,
            "models[0] pose must contain seven finite values",
        ),
        (
            "pose",
            Some(serde_json::json!({"position":[0.0,0.0],"orientation":[0.0,0.0,0.0,1.0]})),
            "models[0] pose must contain seven finite values",
        ),
    ] {
        let mut model = box_model();
        match value {
            Some(value) => model[field] = value,
            None => {
                model.as_object_mut().unwrap().remove(field);
            }
        }
        let mut file = v2();
        file["models"] = serde_json::json!([model]);
        assert_eq!(open(&root, &file).0, refusal);
        fs::remove_dir_all(root.join("run")).ok();
    }
    let mut model = box_model();
    model["source"] = serde_json::json!("");
    let mut file = v2();
    file["models"] = serde_json::json!([model]);
    assert_eq!(open(&root, &file).0, "model box lacks a source");
    fs::remove_dir_all(root.join("run")).ok();
    let mut model = box_model();
    model["name"] = serde_json::json!("caja-ñ");
    let mut file = v2();
    file["models"] = serde_json::json!([model]);
    assert_eq!(
        open(&root, &file).0,
        "model name must contain only ASCII letters, digits and underscores"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_resource_path_is_refused_naming_the_path() {
    let root = fixture();
    let mut file = v2();
    file["resource_paths"] = serde_json::json!(["nowhere"]);
    assert_eq!(
        open(&root, &file).0,
        format!(
            "resource path {} does not exist",
            root.join("nowhere").display()
        )
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn models_against_a_world_without_the_user_commands_system_are_refused_naming_the_world() {
    let root = fixture();
    let mut file = v2();
    file["models"] = serde_json::json!([box_model()]);
    assert_eq!(
        open(&root, &file).0,
        "world lab does not load the UserCommands system, which spawn needs"
    );
    fs::remove_dir_all(root).unwrap();
}

/// The helpers of a configuration (#201, spec #182): each one needs a name
/// and an argv, the names are distinct, and a `node` is a full ROS node name.
/// Every refusal names the helper.
#[test]
fn a_helper_without_a_name_or_argv_a_duplicate_name_or_a_bad_node_is_refused_naming_it() {
    let root = fixture();
    for (helpers, refusal) in [
        (
            serde_json::json!([{"argv":["/bin/sleep","1"]}]),
            "helpers[0] has no name",
        ),
        (
            serde_json::json!([{"name":"../../x","argv":["/bin/sleep","1"]}]),
            "helper ../../x must contain only ASCII letters, digits and underscores",
        ),
        (
            serde_json::json!([{"name":"rsp","argv":[]}]),
            "helper rsp has no argv",
        ),
        (
            serde_json::json!([{"name":"rsp","argv":["/bin/sleep","1"]},{"name":"rsp","argv":["/bin/sleep","2"]}]),
            "helper rsp is declared twice",
        ),
        (
            serde_json::json!([{"name":"rsp","argv":["/bin/sleep","1"],"node":"robot state"}]),
            "helper rsp node robot state is not a ROS node name",
        ),
    ] {
        let mut file = v2();
        file["helpers"] = helpers;
        assert_eq!(open(&root, &file).0, refusal);
        fs::remove_dir_all(root.join("run")).ok();
    }
    // An accepted list is carried into the resolved selection as written,
    // except that a credential-named argument and its value are redacted in
    // the evidence copy, as a launch spec's are.
    let mut file = v2();
    file["helpers"] = serde_json::json!([{"name":"rsp","argv":["/bin/sleep","1"],"node":"/robot_state_publisher"},
        {"name":"bridge","argv":["/bin/sleep","--password","x","1"]}]);
    let (_, evidence) = open(&root, &file);
    let selection: serde_json::Value =
        serde_json::from_reader(fs::File::open(evidence.join("selection.json")).unwrap()).unwrap();
    assert_eq!(selection["helpers"][0], file["helpers"][0]);
    assert_eq!(
        selection["helpers"][1]["argv"],
        serde_json::json!(["/bin/sleep", "<redacted>", "<redacted>", "1"])
    );
    fs::remove_dir_all(root).unwrap();
}

/// A topic without its leading slash would read as a recorder flag after
/// `--topics`; both lists refuse it naming the topic.
#[test]
fn a_topic_that_does_not_start_with_a_slash_is_refused_naming_it() {
    let root = fixture();
    for (field, topic) in [("scope_topics", "odom"), ("record_topics", "-a")] {
        let mut file = v2();
        file[field] = serde_json::json!(["/clock", topic]);
        assert_eq!(
            open(&root, &file).0,
            format!("simulation configuration topic {topic} must start with /")
        );
        fs::remove_dir_all(root.join("run")).ok();
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_unknown_field_and_a_missing_field_are_refused_naming_the_field() {
    let root = fixture();
    let mut file = v2();
    file["colour"] = serde_json::json!("red");
    assert_eq!(
        open(&root, &file).0,
        "simulation configuration has an unknown field colour"
    );
    let mut file = v2();
    file.as_object_mut().unwrap().remove("world");
    assert_eq!(
        open(&root, &file).0,
        "simulation configuration: missing field `world`"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn empty_scope_topics_are_refused() {
    let root = fixture();
    let mut file = v2();
    file["scope_topics"] = serde_json::json!([]);
    assert_eq!(
        open(&root, &file).0,
        "simulation configuration lists no scope_topics"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn recording_in_a_runtime_without_rosbag2_is_refused_naming_the_package() {
    let root = fixture();
    let mut file = v2();
    file["record_topics"] = serde_json::json!(["/clock"]);
    assert_eq!(
        open(&root, &file).0,
        format!(
            "simulation configuration {} records topics, and the runtime {} lacks the package ros-jazzy-rosbag2",
            root.join("simulation.json").display(),
            root.join("prefix").display()
        )
    );
    fs::remove_dir_all(root).unwrap();
}

/// The evidence folder's resolved selection holds absolute paths, the
/// runtime's prefix, lock and domain; the observer context names the
/// runtime's lock and overlays.
#[test]
fn relative_paths_resolve_against_the_file_and_the_runtime_selection() {
    let root = fixture();
    let (_, evidence) = open(&root, &v2());
    let selection: serde_json::Value =
        serde_json::from_reader(fs::File::open(evidence.join("selection.json")).unwrap()).unwrap();
    let path = |name: &str| serde_json::json!(root.join(name));
    assert_eq!(selection["world"], path("worlds/lab.sdf"));
    assert_eq!(selection["harmonic_prefix"], path("prefix"));
    assert_eq!(selection["harmonic_native"], path("harmonic-native"));
    assert_eq!(selection["runtime"]["runtime_prefix"], path("prefix"));
    assert_eq!(
        selection["runtime"]["runtime_lock"],
        path("prefix/pixi.lock")
    );
    assert_eq!(selection["runtime"]["domain"], 173);
    let context: serde_json::Value =
        serde_json::from_reader(fs::File::open(evidence.join("context-selection.json")).unwrap())
            .unwrap();
    assert_eq!(context["runtime_lock"], path("prefix/pixi.lock"));
    assert_eq!(context["overlays"], serde_json::json!([path("overlay")]));
    assert_eq!(context["run"], serde_json::Value::Null);
    fs::remove_dir_all(&root).unwrap();

    let root = fixture();
    let mut file = v2();
    file["harmonic_prefix"] = serde_json::json!("gz");
    file["world"] = serde_json::json!(root.join("worlds/lab.sdf"));
    let (_, evidence) = open(&root, &file);
    let selection: serde_json::Value =
        serde_json::from_reader(fs::File::open(evidence.join("selection.json")).unwrap()).unwrap();
    assert_eq!(
        selection["harmonic_prefix"],
        serde_json::json!(root.join("gz"))
    );
    assert_eq!(
        selection["world"],
        serde_json::json!(root.join("worlds/lab.sdf"))
    );
    fs::remove_dir_all(root).unwrap();
}

/// The bridge mapping set lives inline in the configuration (#191); the
/// coordinator carries it into the resolved selection as written. Its
/// validation and the `bridge_native` pairing belong to the window's open,
/// because the bridge crate builds on this one.
#[test]
fn an_inline_bridge_mapping_set_is_accepted_and_carried_into_the_resolved_selection() {
    let root = fixture();
    let mut file = v2();
    file["bridge"] = serde_json::json!({"version":1,"mappings":[{"id":"clock","kind":"clock",
        "gz_topic":"/world/lab/clock","ros_topic":"/clock","frame_id":null,"entity":null,
        "qos":{"reliability":"best_effort","depth":16}}]});
    let (_, evidence) = open(&root, &file);
    let selection: serde_json::Value =
        serde_json::from_reader(fs::File::open(evidence.join("selection.json")).unwrap()).unwrap();
    assert_eq!(selection["bridge"], file["bridge"]);
    fs::remove_dir_all(&evidence).unwrap();
    let (_, evidence) = open(&root, &v2());
    let selection: serde_json::Value =
        serde_json::from_reader(fs::File::open(evidence.join("selection.json")).unwrap()).unwrap();
    assert_eq!(selection["bridge"], serde_json::Value::Null);
    fs::remove_dir_all(root).unwrap();
}

/// A v3 file (#321) gives the same resolved selection as its v2 equivalent.
#[test]
fn a_v3_yaml_file_resolves_to_the_same_selection_as_its_v2_equivalent() {
    let root = fixture();
    let mut file = v2();
    file["helpers"] = serde_json::json!([{"name":"rsp","argv":["ros2","run","x"],"node":"/rsp"}]);
    file["bridge"] = serde_json::json!({"version":1,"mappings":[{"id":"clock","kind":"clock",
        "gz_topic":"/world/lab/clock","ros_topic":"/clock","frame_id":null,"entity":null,
        "qos":{"reliability":"best_effort","depth":16}}]});
    let yaml = "version: 3\nworld: worlds/lab.sdf\nworld_name: lab\nscope_topics: [/clock]\nrecord_topics: []\n\
        helpers:\n  - {name: rsp, argv: [ros2, run, x], node: /rsp}\n\
        bridge:\n  version: 1\n  mappings:\n    - {id: clock, kind: clock, gz_topic: /world/lab/clock, ros_topic: /clock, qos: {reliability: best_effort, depth: 16}}\n";
    let selection = |(stderr, evidence): (String, PathBuf)| -> serde_json::Value {
        let file = fs::File::open(evidence.join("selection.json")).expect(&stderr);
        let selection = serde_json::from_reader(file).unwrap();
        fs::remove_dir_all(evidence).unwrap();
        selection
    };
    let json = selection(open_file(&root, "lab.json", &file.to_string(), WORLD));
    let yaml = selection(open_file(&root, "lab.sim.yaml", yaml, WORLD));
    assert_eq!(yaml, json);
    fs::remove_dir_all(root).unwrap();
}

/// The extension picks the format and the version must agree with it.
#[test]
fn a_version_that_does_not_match_the_extension_is_refused_with_a_sentence() {
    let root = fixture();
    let mut file = v2();
    file["version"] = serde_json::json!(3);
    assert_eq!(
        open(&root, &file).0,
        "simulation configuration version 3 is YAML; name the file simulation.sim.yaml"
    );
    let yaml = "version: 2\nworld: worlds/lab.sdf\nscope_topics: [/clock]\nrecord_topics: []\n";
    assert_eq!(
        open_file(&root, "lab.sim.yaml", yaml, WORLD).0,
        "simulation configuration: a .sim.yaml simulation configuration is version 3; this file is version 2, and version 2 is a JSON file"
    );
    let yaml =
        "version: 3\nworld: worlds/lab.sdf\nscope_topics: [/clock]\nrecord_topics: []\nwrold: x\n";
    assert!(
        open_file(&root, "lab.sim.yaml", yaml, WORLD)
            .0
            .starts_with("simulation configuration: line 5 column 1: unknown field `wrold`")
    );
    fs::remove_dir_all(root).unwrap();
}

/// The reset document states the open and notice rules (#193): open pauses
/// the world before `ready`, and the `program_stopped` control is the
/// window's notice.
#[test]
fn the_reset_document_states_the_paused_open_and_the_program_stopped_notice() {
    let document = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/reset.md"),
    )
    .unwrap();
    for phrase in [
        r#"`{"type": "program_stopped"}`"#,
        "pauses the world before `ready`",
        "`programs_stopped` reads `false`",
        "`reset` runs with no request deadline",
    ] {
        assert!(document.contains(phrase), "the document states {phrase}");
    }
}

/// The field table in `docs/development/reset.md` lists exactly the fields
/// the reader knows.
#[test]
fn the_reset_document_field_table_matches_the_reader() {
    use rosm_runtime::reset::FIELDS;
    use std::collections::BTreeSet;
    let document = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/reset.md"),
    )
    .unwrap();
    let section = document
        .split("## Selected input and commands")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap();
    let rows: Vec<Vec<String>> = section
        .lines()
        .filter(|line| line.starts_with('|'))
        .map(|line| {
            line.trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().to_owned())
                .collect()
        })
        .filter(|cells: &Vec<String>| cells[0] != "Field" && !cells[0].starts_with("---"))
        .collect();
    assert!(rows.iter().all(|cells| cells.len() == 4), "{rows:?}");
    let documented: BTreeSet<String> = rows
        .iter()
        .map(|cells| cells[0].trim_matches('`').to_owned())
        .collect();
    let known: BTreeSet<String> = FIELDS.iter().map(|field| field.to_string()).collect();
    assert_eq!(documented, known);
    assert!(
        section.contains("`ros-jazzy-rosbag2`"),
        "the environment requirement for recording"
    );
    assert!(document.contains(
        "`rosm-supervisor reset-run <configuration.json> <runtime.json> <harmonic-native> <new-evidence-directory>`"
    ));
}

/// The reset document quotes the helper exit diagnostic the coordinator
/// raises and the model refusals the reader produces (#201, #200).
#[test]
fn the_reset_document_quotes_the_helper_exit_diagnostic_and_the_model_refusals() {
    let document = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/reset.md"),
    )
    .unwrap();
    assert_eq!(
        rosm_runtime::reset::helper_exit("rsp-g1", 3),
        "helper rsp-g1 exited with code 3"
    );
    assert_eq!(
        rosm_runtime::reset::helper_started("jsb-g1", "model cart spawned and the first Start"),
        "helper jsb-g1 started after model cart spawned and the first Start"
    );
    assert_eq!(
        rosm_runtime::reset::helper_not_started("jtc-g1", "helper jsb-g1 exited with code 1"),
        "helper jtc-g1 did not start: helper jsb-g1 exited with code 1"
    );
    for text in [
        "`helper {name}-g{generation} exited with code {code}`",
        "\"helper {name} must contain only ASCII letters, digits and underscores\"",
        "argument redaction",
        "\"model name must contain only ASCII letters, digits and underscores\"",
        "\"model {name} lacks a source\"",
        "\"simulation configuration topic {topic} must start with /\"",
        "\"a .sim.yaml simulation configuration is version 3; this file is version {version}, and version 2 is a JSON file\"",
        "\"simulation configuration version 3 is YAML; name the file {name}.sim.yaml\"",
        "`helper {name}-g{generation} started after {cause}`",
        "`helper {name}-g{generation} did not start: {cause}`",
        "`model <model> spawned and the first Start`",
        "\"helper {name} after helper {other}: no helper of that name is declared before it\"",
        "\"helper {name} after model {model}: no model of that name is declared\"",
        "\"helper {name} after must name one helper or one model\"",
        "\"simulation configuration: line {line} column {column}: {cause}\"",
    ] {
        assert!(document.contains(text), "the document quotes {text}");
    }
}

/// The Harmonic document names every operation the coordinator requires of
/// the worker, which the worker's hello advertises in the same order.
#[test]
fn the_harmonic_document_names_every_required_worker_operation() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let document = fs::read_to_string(root.join("docs/development/harmonic.md")).unwrap();
    let worker = fs::read_to_string(root.join("workers/harmonic/worker.py")).unwrap();
    let advertised = worker
        .split("'operations': [")
        .nth(1)
        .unwrap()
        .split(']')
        .next()
        .unwrap()
        .replace(['\'', ' '], "");
    assert_eq!(
        advertised,
        rosm_runtime::reset::HARMONIC_OPERATIONS.join(",")
    );
    for operation in rosm_runtime::reset::HARMONIC_OPERATIONS {
        assert!(
            document.contains(&format!("`{operation}`")),
            "docs/development/harmonic.md names `{operation}`"
        );
    }
    let arguments = document
        .split("Receipt emits `ack`")
        .nth(1)
        .unwrap()
        .split("\n\n")
        .next()
        .unwrap();
    assert!(arguments.contains("`spawn` (#200) takes `{name, sdf_filename, pose}`"));
    assert!(arguments.contains("`remove` (#202) takes `{name}`"));
}

/// Two unchanged copies of an example share the domain and the file name
/// (#303): the second open is refused naming the domain, and each open has
/// its own run ID.
#[test]
fn a_second_simulation_on_an_open_domain_is_refused_and_run_ids_differ() {
    let root = fixture();
    let run = |evidence: &Path| {
        let journal = fs::read_to_string(evidence.join("reset.jsonl")).unwrap();
        let line = journal.lines().next().unwrap().to_owned();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()["stamp"]["identity"]["run"]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (_, evidence) = open(&root, &v2());
    let first = run(&evidence);
    fs::remove_dir_all(&evidence).unwrap();
    let (_, evidence) = open(&root, &v2());
    let second = run(&evidence);
    fs::remove_dir_all(&evidence).unwrap();
    assert!(first.starts_with("simulation-"), "{first}");
    assert_ne!(first, second);

    let held = fs::File::create(root.join("rosm-domain-173.lock")).unwrap();
    held.try_lock().unwrap();
    assert_eq!(
        open(&root, &v2()).0,
        format!(
            "ROS domain 173 is in use by another open simulation; set another domain in the runtime selection {}",
            root.join("runtime.json").display()
        )
    );
    drop(held);
    fs::remove_dir_all(root).unwrap();
}
