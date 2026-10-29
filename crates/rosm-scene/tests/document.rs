//! docs/development/scene.md states what the scene worker draws (#183): the
//! diagnostics table names every diagnostic the worker emits, and the
//! supported-features section names each geometry, material and light
//! feature. The strings live in workers/scene/native.cc, read here as text.
use std::path::Path;

fn read(tail: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(tail),
    )
    .unwrap()
}

fn section(document: &str, heading: &str) -> String {
    document
        .split(&format!("## {heading}"))
        .nth(1)
        .unwrap_or_else(|| panic!("no section {heading}"))
        .split("\n## ")
        .next()
        .unwrap()
        .to_owned()
}

#[test]
fn every_worker_diagnostic_is_a_row_of_the_diagnostics_table_and_the_features_are_listed() {
    let document = read("docs/development/scene.md");
    // The worker's source: native.cc and the resolver header it includes.
    let native = read("workers/scene/native.cc") + &read("workers/scene/resolve.hh");
    let features = section(&document, "Supported features and diagnostics");
    // Each diagnostic the worker emits, as the source builds it, with its row.
    for (fragments, row) in [
        (
            vec!["\"mesh \"", "\" not found\"", "meshNotFound("],
            "| `{entity}: mesh {uri} not found` |",
        ),
        (
            vec!["\"scene sync: \""],
            "| `scene sync: {error}` |",
        ),
        (
            vec!["\"and \"", "\" more\""],
            "| `and {n} more` |",
        ),
        (
            vec![": mesh \"", "\" not loaded\""],
            "| `{entity}: mesh {uri} not loaded` |",
        ),
        (
            vec![": material \"", "\" not rendered\""],
            "| `{entity}: material {feature} not rendered` |",
        ),
    ] {
        for fragment in fragments {
            assert!(
                native.contains(fragment),
                "native.cc no longer builds {row}"
            );
        }
        assert!(features.contains(row), "scene.md lacks the row {row}");
    }
    for feature in ["\"pbr\"", "\"script\"", "\"normal_map\""] {
        assert!(native.contains(feature));
        assert!(features.contains(&format!("`{}`", feature.trim_matches('"'))));
    }
    for feature in [
        "box",
        "sphere",
        "cylinder",
        "plane",
        "mesh",
        "STL",
        "DAE",
        "OBJ",
        "`scale`",
        "directional",
        "point",
        "spot",
        "`diffuse`",
        "`specular`",
        "`attenuation`",
        "`direction`",
        "`cast_shadows`",
        "`ambient`",
        "`background`",
    ] {
        assert!(
            features.contains(feature),
            "scene.md does not name {feature}"
        );
    }
    // The old refusal is gone from the worker.
    assert!(!native.contains("scene lights unsupported"));
}
