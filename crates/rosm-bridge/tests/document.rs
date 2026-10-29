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
