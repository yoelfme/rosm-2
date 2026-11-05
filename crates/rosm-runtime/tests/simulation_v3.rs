//! The simulation configuration v3 reader and writer (#321, spec #320):
//! each refusal with its line and column, the risky values, the golden
//! file, the schema and the PyYAML read-back.
use rosm_runtime::simulation_v3::{self, Configuration};
use std::fs;
use std::path::Path;

/// The smallest valid v3 file; each case appends to it or changes one line.
const BASE: &str = "version: 3\nworld: w.sdf\nscope_topics: [/a]\nrecord_topics: []\n";

fn refusal(text: &str) -> String {
    match simulation_v3::read(text) {
        Ok(_) => panic!("accepted:\n{text}"),
        Err(error) => error,
    }
}

/// Each refusal starts with the line and the column of the cause.
#[test]
fn each_refusal_names_the_line_and_the_column() {
    let tagged = BASE.replace("world: w.sdf", "world: !custom w.sdf");
    let tab = BASE.replace("scope_topics: [/a]", "scope_topics:\n\t- /a");
    let merge = format!(
        "{BASE}models:\n  - &m {{name: a, source: a.sdf, pose: {{position: [1.0, 2.0, 3.0], orientation: [0.0, 0.0, 0.0, 1.0]}}}}\n  - <<: *m\n    name: b\n"
    );
    let infinite = format!(
        "{BASE}models:\n  - name: m\n    source: m.sdf\n    pose: {{position: [.inf, 2.0, 3.0], orientation: [0.0, 0.0, 0.0, 1.0]}}\n"
    );
    let mut wrong = Vec::new();
    for (case, text, location, words) in [
        (
            "unknown field",
            format!("{BASE}wrold_name: x\n"),
            "line 5 column 1",
            "unknown field `wrold_name`",
        ),
        (
            "wrong type",
            BASE.replace("version: 3", "version: three"),
            "line 1 column 10",
            "invalid u32",
        ),
        (
            "duplicate key",
            format!("{BASE}world: other.sdf\n"),
            "line 5 column 1",
            "duplicate mapping key",
        ),
        ("merge key", merge, "line 7 column 5", "merge keys"),
        ("unknown tag", tagged, "line 2 column 16", "unsupported tag"),
        ("tab", tab, "line 4 column 2", "tabs"),
        (
            "infinite value",
            infinite,
            "line 8 column 23",
            "not a finite number",
        ),
        ("empty file", String::new(), "line 1 column 1", "empty"),
        (
            "comment-only file",
            "# yaml-language-server: $schema=x.json\n".into(),
            "line 1 column 1",
            "empty",
        ),
    ] {
        let error = refusal(&text);
        if !(error.starts_with(location) && error.contains(words)) {
            wrong.push(format!("{case}: {error}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// `yes`, `on`, `0755`, `1e3` and `.inf` in each field type v3 has: a
/// string keeps the text, an integer refuses all five, a float reads
/// `0755` as 755 and `1e3` as 1000 and refuses the rest, and an enum refuses
/// all five. Version 3 has no boolean field.
#[test]
fn risky_values_read_the_same_in_each_field_type() {
    let pose = |value: &str| {
        format!(
            "{BASE}models:\n  - name: m\n    source: m.sdf\n    pose: {{position: [{value}, 0.0, 0.0], orientation: [0.0, 0.0, 0.0, 1.0]}}\n"
        )
    };
    let mapping = |kind: &str, depth: &str| {
        format!(
            "{BASE}bridge:\n  version: 1\n  mappings:\n    - {{id: c, kind: {kind}, gz_topic: /c, ros_topic: /c, qos: {{reliability: reliable, depth: {depth}}}}}\n"
        )
    };
    for value in ["yes", "on", "0755", "1e3", ".inf"] {
        let text = BASE.replace(
            "world: w.sdf",
            &format!("world: w.sdf\nworld_name: {value}"),
        );
        let read = simulation_v3::read(&text).unwrap();
        assert_eq!(read.world_name.as_deref(), Some(value), "string");
        assert!(
            refusal(&mapping("clock", value)).starts_with("line 8 column "),
            "integer {value}"
        );
        assert!(
            refusal(&mapping(value, "4")).contains("unknown variant"),
            "enum {value}"
        );
        match simulation_v3::read(&pose(value)) {
            Ok(read) => {
                let x = read.models[0].pose.position[0].0;
                assert_eq!((value, x), (value, value.parse::<f64>().unwrap()), "float");
            }
            Err(error) => assert!(
                ["yes", "on", ".inf"].contains(&value) && error.starts_with("line 8 column 23"),
                "float {value}: {error}"
            ),
        }
    }
}

/// A `.sim.yaml` file is version 3; a version 2 file is JSON.
#[test]
fn a_yaml_file_with_another_version_is_refused_with_a_sentence() {
    let error = refusal(&BASE.replace("version: 3", "version: 2"));
    assert!(
        error.contains("a .sim.yaml simulation configuration is version 3"),
        "{error}"
    );
}

/// An absent `frame_id` copies the Gazebo header's frame at run time (#322),
/// so the reader accepts it; the run time does not yet act on `after`, so
/// the reader refuses it and names the ticket that adds it.
#[test]
fn an_absent_spatial_frame_id_reads_and_a_helper_after_names_its_ticket() {
    let imu = format!(
        "{BASE}bridge:\n  version: 1\n  mappings:\n    - {{id: i, kind: imu, gz_topic: /i, ros_topic: /i, qos: {{reliability: reliable, depth: 4}}}}\n"
    );
    simulation_v3::read(&imu).unwrap();
    for after in ["{helper: rsp, on: exit}", "{model: m, on: spawned}"] {
        let text = format!("{BASE}helpers:\n  - {{name: s, argv: [x], after: {after}}}\n");
        assert!(refusal(&text).contains("#325"), "{}", refusal(&text));
    }
}

fn golden_source() -> Configuration {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut value: serde_json::Value = serde_json::from_slice(
        &fs::read(root.join("examples/e2e-pilot/simple_circuit.json")).unwrap(),
    )
    .unwrap();
    value["version"] = 3.into();
    serde_json::from_value(value).unwrap()
}

/// The writer output for simple_circuit equals the golden file byte for
/// byte, and the golden file reads back to the same values, with the
/// 16-digit quaternion values exact.
#[test]
fn the_golden_file_writes_and_reads_back_byte_for_byte() {
    let source = golden_source();
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/simple_circuit.sim.yaml");
    let written = simulation_v3::write(&source);
    if fs::read(&golden).ok().as_deref() != Some(written.as_bytes()) {
        let actual = Path::new(env!("CARGO_TARGET_TMPDIR")).join("simple_circuit.sim.yaml");
        fs::write(&actual, &written).unwrap();
        panic!("{} differs from {}", golden.display(), actual.display());
    }
    assert!(written.contains("-0.7071080798594735") && written.contains("0.7071054825112363"));
    let read = simulation_v3::read(&fs::read_to_string(&golden).unwrap()).unwrap();
    assert_eq!(
        serde_json::to_value(&read).unwrap(),
        serde_json::to_value(&source).unwrap()
    );
    assert_eq!(simulation_v3::write(&read), written);
}

/// The committed schema is the one schemars generates from the v3 types.
/// The test compares values: the key order depends on whether the build
/// enables serde_json `preserve_order`, which the workspace build does.
#[test]
fn the_committed_schema_matches_the_types() {
    let committed =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/simulation-v3.schema.json");
    let generated = simulation_v3::schema();
    let value = |text: &str| serde_json::from_str::<serde_json::Value>(text).ok();
    if fs::read_to_string(&committed)
        .ok()
        .as_deref()
        .and_then(value)
        != value(&generated)
    {
        let actual = Path::new(env!("CARGO_TARGET_TMPDIR")).join("simulation-v3.schema.json");
        fs::write(&actual, &generated).unwrap();
        panic!("{} differs from {}", committed.display(), actual.display());
    }
}

/// Version 3 has the fields of the v2 field table in reset.md.
#[test]
fn version_3_has_the_v2_fields() {
    let schema: serde_json::Value = serde_json::from_str(&simulation_v3::schema()).unwrap();
    let mut fields: Vec<&str> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut known = rosm_runtime::reset::FIELDS.to_vec();
    fields.sort();
    known.sort();
    assert_eq!(fields, known);
}

/// PyYAML reads the golden file to the same values the reader gives.
/// Needs a Python with PyYAML: `ROSM_PYYAML_PYTHON=<python> cargo test -- --ignored pyyaml`.
#[test]
#[ignore = "requires a Python with PyYAML in ROSM_PYYAML_PYTHON"]
fn pyyaml_reads_the_golden_file_to_the_same_values() {
    let python = std::env::var("ROSM_PYYAML_PYTHON").expect("ROSM_PYYAML_PYTHON");
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/simple_circuit.sim.yaml");
    let expected = serde_json::to_string(&golden_source()).unwrap();
    let output = std::process::Command::new(python)
        .args(["-I", "-c"])
        .arg("import json,sys,yaml\nfor loader in (yaml.SafeLoader, yaml.CSafeLoader):\n    assert yaml.load(open(sys.argv[1]), Loader=loader) == json.loads(sys.argv[2]), loader\nprint(yaml.__version__)")
        .arg(&golden)
        .arg(&expected)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The window label and the run ID of a v3 file drop `.sim.yaml` (#321 follow-up).
#[test]
fn the_stem_of_a_sim_yaml_file_drops_both_extensions() {
    for (path, stem) in [
        ("sim/obstacles.sim.yaml", Some("obstacles")),
        ("sim/obstacles.json", Some("obstacles")),
        ("obstacles", Some("obstacles")),
        (".sim.yaml", Some(".sim")),
        ("/", None),
    ] {
        assert_eq!(
            simulation_v3::stem(Path::new(path)).as_deref(),
            stem,
            "{path}"
        );
    }
}
