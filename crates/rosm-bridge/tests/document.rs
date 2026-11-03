//! The bridge document's kinds table and the code agree (#209, spec #185):
//! the `## Declared mappings` table lists exactly the mapping kinds, by
//! their serialized names.
use rosm_bridge::MappingKind;
use std::{collections::BTreeSet, fs, path::Path};

#[test]
fn the_declared_mappings_table_lists_exactly_the_mapping_kinds() {
    let document = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/bridge.md"),
    )
    .unwrap();
    let section = document
        .split("## Declared mappings")
        .nth(1)
        .expect("the section is missing")
        .split("\n## ")
        .next()
        .unwrap();
    let documented: BTreeSet<String> = section
        .lines()
        .filter_map(|line| line.strip_prefix("| "))
        .filter_map(|line| line.split('|').next())
        .map(str::trim)
        .filter(|cell| *cell != "Mapping" && !cell.starts_with("---"))
        .map(str::to_owned)
        .collect();
    let kinds: BTreeSet<String> = MappingKind::ALL
        .iter()
        .map(|kind| serde_json::to_value(kind).unwrap())
        .map(|name| name.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(documented, kinds, "the table and MappingKind disagree");
}

/// The `## Exchange budget` section (#212): its limits table states every
/// bound the code enforces (batch, line, pump sleep, mappings, depth), and its
/// rates table names every mapping kind once. The rates themselves are
/// measured by the lab native test, not by this check.
#[test]
fn the_exchange_budget_tables_state_the_code_s_limits_and_name_every_kind() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let document = fs::read_to_string(root.join("docs/development/bridge.md")).unwrap();
    let section = document
        .split("## Exchange budget")
        .nth(1)
        .expect("the section is missing")
        .split("\n## ")
        .next()
        .unwrap();
    let rows: Vec<Vec<String>> = section
        .lines()
        .filter_map(|line| line.strip_prefix("| "))
        .map(|line| {
            line.trim_end_matches('|')
                .split('|')
                .map(|cell| cell.trim().trim_matches('`').to_owned())
                .collect()
        })
        .filter(|cells: &Vec<String>| !cells[0].starts_with("---"))
        .collect();
    let limit = |name: &str| {
        rows.iter()
            .find(|cells| cells[0] == name)
            .unwrap_or_else(|| panic!("no {name} row"))[1]
            .clone()
    };
    let common = fs::read_to_string(root.join("workers/bridge/common.py")).unwrap();
    assert!(
        common.contains(&format!("MAX_BATCH = {}", limit("messages per exchange"))),
        "common.py's MAX_BATCH differs from the document"
    );
    assert_eq!(
        limit("pump sleep"),
        format!("{} ms", rosm_bridge::PUMP_SLEEP_MS)
    );
    let line = limit("bytes per line");
    assert!(
        common.contains(&format!("MAX_LINE = {line}")),
        "common.py's MAX_LINE differs from the document"
    );
    let native = fs::read_to_string(root.join("workers/bridge/native.cc")).unwrap();
    assert!(
        native.contains(&format!("text.size() > {line}")),
        "native.cc's line bound differs from the document"
    );
    assert_eq!(limit("mappings"), rosm_bridge::MAX_MAPPINGS.to_string());
    assert_eq!(
        limit("queue depth per mapping"),
        format!(
            "{}–{}",
            rosm_bridge::QUEUE_DEPTH.start(),
            rosm_bridge::QUEUE_DEPTH.end()
        )
    );
    let header = rows.iter().position(|cells| cells[0] == "Kind").unwrap();
    let documented: BTreeSet<String> = rows[header + 1..]
        .iter()
        .map(|cells| cells[0].clone())
        .collect();
    let kinds: BTreeSet<String> = MappingKind::ALL
        .iter()
        .map(|kind| serde_json::to_value(kind).unwrap())
        .map(|name| name.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        documented, kinds,
        "the rates table and MappingKind disagree"
    );
}

/// The `## Bulk transport` section (#213, spec #184): its limits table
/// states the ring bounds the validator enforces.
#[test]
fn the_bulk_transport_limits_table_states_the_ring_bounds_the_code_enforces() {
    let document = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/bridge.md"),
    )
    .unwrap();
    let section = document
        .split("## Bulk transport")
        .nth(1)
        .expect("the section is missing")
        .split("\n## ")
        .next()
        .unwrap();
    let limit = |name: &str| {
        section
            .lines()
            .filter_map(|line| line.strip_prefix("| "))
            .map(|line| {
                line.trim_end_matches('|')
                    .split('|')
                    .map(|cell| cell.trim().trim_matches('`').to_owned())
                    .collect::<Vec<_>>()
            })
            .find(|cells| cells[0] == name)
            .unwrap_or_else(|| panic!("no {name} row"))[1]
            .clone()
    };
    assert_eq!(
        limit("buffers per ring"),
        format!("1–{}", rosm_bridge::BULK_MAX_BUFFERS)
    );
    assert_eq!(
        limit("default buffers"),
        rosm_bridge::BULK_DEFAULT_BUFFERS.to_string()
    );
    assert_eq!(
        limit("bytes per buffer"),
        format!("1–{}", rosm_bridge::BULK_MAX_BYTES)
    );
    assert_eq!(limit("element encoding"), "float32, stride 4");
    // The bridge ROS adapter's own Fast DDS segment (#247).
    assert_eq!(
        limit("ROS shared-memory segment"),
        rosm_bridge::ROS_SHM_SEGMENT_BYTES.to_string()
    );
    // The full-ring policy's declared count (#215).
    assert_eq!(
        limit("default fault_after"),
        rosm_bridge::BULK_DEFAULT_FAULT_AFTER.to_string()
    );
    // The image encodings row names every key of common.py's table (#214).
    let common = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workers/bridge/common.py"),
    )
    .unwrap();
    let table = common
        .lines()
        .find_map(|line| line.strip_prefix("IMAGE_ENCODINGS = {"))
        .expect("IMAGE_ENCODINGS in common.py");
    let encodings: BTreeSet<String> = table
        .split('\'')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    let documented: BTreeSet<String> = limit("image encodings")
        .split(", ")
        .map(str::to_owned)
        .collect();
    assert_eq!(
        documented, encodings,
        "the image encodings row and common.py disagree"
    );
}

/// The startup budget sentences (#224): bridge.md's `## Build and native
/// verification` and reset.md state the pre-Hello budget, its roles, the
/// heartbeat budget and the owner's Ready wait as the code has them.
#[test]
fn the_startup_budget_sentences_state_the_code_s_budgets_and_roles() {
    use rosm_runtime::{
        protocol::{HEALTH_TIMEOUT, STARTUP_BUDGET, STARTUP_ROLES},
        worker::READY_TIMEOUT,
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let document = fs::read_to_string(root.join("docs/development/bridge.md")).unwrap();
    let section = document
        .split("## Build and native verification")
        .nth(1)
        .expect("the section is missing")
        .split("\n## ")
        .next()
        .unwrap()
        .replace('\n', " ");
    let states = |phrase: &str| assert!(section.contains(phrase), "bridge.md lacks {phrase:?}");
    states(&format!(
        "{} seconds before Hello",
        STARTUP_BUDGET.as_secs()
    ));
    states(&format!(
        "the {}-second heartbeat budget",
        HEALTH_TIMEOUT.as_secs()
    ));
    states(&format!(
        "waits {} seconds for Ready",
        READY_TIMEOUT.as_secs()
    ));
    for role in STARTUP_ROLES {
        states(&format!("`{role}`"));
    }
    let reset = fs::read_to_string(root.join("docs/development/reset.md")).unwrap();
    assert!(reset.replace('\n', " ").contains(&format!(
        "handshake budget is {} seconds",
        STARTUP_BUDGET.as_secs()
    )));
}

/// #274: reset.md states the first observation's cold-start budget as the
/// coordinator has it.
#[test]
fn reset_md_states_the_first_observation_s_cold_start_budget() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let reset = fs::read_to_string(root.join("docs/development/reset.md")).unwrap();
    let phrase = format!(
        "The first `observe` of the world waits up to {} seconds",
        rosm_runtime::reset::FIRST_OBSERVE_BUDGET.as_secs()
    );
    assert!(
        reset.replace('\n', " ").contains(&phrase),
        "reset.md lacks {phrase:?}"
    );
}
