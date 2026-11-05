//! Simulation configuration v3 (#321, spec #320): the v2 fields in YAML, in
//! a `*.sim.yaml` file. Every serde-saphyr call is in this module, so a
//! change of YAML crate changes this file only (docs/research/yaml-deep-dive.md
//! section 8). The types use no `flatten`, no `untagged` and no untyped
//! value, so each refusal keeps its line and column.
use crate::bridge_format::MappingSet;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

/// The first line of each file the writer gives. The editor reads the
/// schema from it; `schema/simulation-v3.schema.json` is the same file.
// shortcut: the repository is private, so an editor outside the repository
// cannot load this URL; the `yaml.schemas` setting in reset.md covers files in it.
pub const MODELINE: &str = "# yaml-language-server: $schema=https://raw.githubusercontent.com/yoelfme/rosm-2/main/schema/simulation-v3.schema.json\n";

/// The v3 configuration. The fields and their order are those of the v2
/// field table in docs/development/reset.md.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Configuration {
    /// Always 3; version 2 is a JSON file.
    #[schemars(range(min = 3, max = 3))]
    pub version: u32,
    pub world: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_state: Option<Vec<InitialPose>>,
    pub scope_topics: Vec<String>,
    pub record_topics: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harmonic_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<Model>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helpers: Vec<Helper>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resource_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge: Option<MappingSet>,
}

/// A float that refuses `.inf` and `.nan` while it is read, so the refusal
/// has the line and the column of the value.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Finite(pub f64);
impl<'de> Deserialize<'de> for Finite {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = f64::deserialize(deserializer)?;
        if value.is_finite() {
            Ok(Finite(value))
        } else {
            Err(serde::de::Error::custom(format!(
                "{value} is not a finite number"
            )))
        }
    }
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InitialPose {
    pub name: String,
    pub position: [Finite; 3],
    /// Quaternion x, y, z, w in the world frame.
    pub orientation: [Finite; 4],
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    pub position: [Finite; 3],
    /// Quaternion x, y, z, w in the world frame.
    pub orientation: [Finite; 4],
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub name: String,
    pub source: String,
    pub pose: Pose,
}

/// A v2 helper with the optional start order `after` (spec #320 Q17).
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Helper {
    pub name: String,
    pub argv: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<After>,
}

/// `{helper: <name>, on: exit}` or `{model: <name>, on: spawned}`.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct After {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub on: AfterEvent,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AfterEvent {
    Exit,
    Spawned,
}

/// The name of a configuration file without `.sim.yaml`, or without its
/// extension: the window label and the run ID of `obstacles.sim.yaml` read
/// `obstacles` (#321 follow-up).
pub fn stem(path: &std::path::Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy();
    match name.strip_suffix(".sim.yaml") {
        Some(stem) if !stem.is_empty() => Some(stem.to_owned()),
        _ => path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned()),
    }
}

/// Reads a v3 file. A refusal starts with `line L column C: `.
pub fn read(text: &str) -> Result<Configuration, String> {
    // serde-saphyr 2.1.1 changes what empty input gives (#264); this check
    // keeps the refusal the same on each version.
    if text
        .trim_start_matches('\u{feff}')
        .lines()
        .all(|line| line.trim().is_empty() || line.trim_start().starts_with('#'))
    {
        return Err("line 1 column 1: the simulation configuration is empty".into());
    }
    let options = serde_saphyr::options! {
        strict_booleans: true,
        reject_unsupported_tags: true,
        reject_tagged_field_names: true,
        duplicate_keys: serde_saphyr::options::DuplicateKeyPolicy::Error,
        merge_keys: serde_saphyr::options::MergeKeyPolicy::Error,
        with_snippet: false,
    };
    let configuration: Configuration =
        serde_saphyr::from_str_with_options(text, options).map_err(|error| {
            let message = error.to_string();
            match error.location() {
                Some(at) => {
                    let (line, column) = (at.line(), at.column());
                    let suffix = format!(" at line {line}, column {column}");
                    let text = message.strip_suffix(&suffix).unwrap_or(&message);
                    format!("line {line} column {column}: {text}")
                }
                None => message,
            }
        })?;
    if configuration.version != 3 {
        return Err(format!(
            "a .sim.yaml simulation configuration is version 3; this file is version {}, and version 2 is a JSON file",
            configuration.version
        ));
    }
    if let Some(helper) = configuration.helpers.iter().find(|h| h.after.is_some()) {
        return Err(format!(
            "helper {} has after; the start order comes in #325, so remove after",
            helper.name
        ));
    }
    Ok(configuration)
}

/// Writes a v3 file with the default options: deterministic, and quoted so
/// that YAML 1.1 readers such as PyYAML read the same values.
pub fn write(configuration: &Configuration) -> String {
    let body = serde_saphyr::to_string(configuration)
        .expect("a v3 configuration has only strings, numbers, sequences and mappings");
    format!("{MODELINE}{body}")
}

/// The JSON Schema (draft-07, which yaml-language-server reads) of version 3.
pub fn schema() -> String {
    let schema = schemars::generate::SchemaSettings::draft07()
        .into_generator()
        .into_root_schema_for::<Configuration>();
    serde_json::to_string_pretty(&schema).expect("a schema is JSON") + "\n"
}
