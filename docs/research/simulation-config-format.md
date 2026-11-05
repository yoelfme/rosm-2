# Simulation configuration file format: JSON or another format?

Status: research note, 2026-11-05. Sections 1 to 3 give facts, and each fact
has a source. Section 4 gives one recommendation with the label
**Recommendation**. The owner decides.

Question: is JSON the best file format for the simulation configuration of
ROSM-2? Today the format is version 2. Version 3 is planned. A converter from
launch files will write version 3, with an optional bridge `frame_id`, helper
`after` ordering and namespaces.

Source keys are in section 5. Local sources are at commit `2ef49ac` on
`research/launch-corpus`. All web sources were read on 2026-11-05.

## 1. Facts: ROSM-2 today

- **F1. The reader is serde_json with manual checks.** `read_configuration`
  reads the file into a `serde_json::Value`. It checks the moved, removed and
  unknown top-level fields by hand. Then it converts the `Value` with
  `serde_json::from_value` into a struct with `#[serde(deny_unknown_fields)]`
  [L1 lines 81–110, 235–277].
- **F2. Refusals about fields have no line and column.** serde_json prints
  "at line {} column {}" only when the line is not 0
  [L4 `src/error.rs` lines 405–416]. `from_value` reads a `Value`, which has
  no position. The manual unknown-field check prints only the name
  [L1 lines 268–270]. serde_json can attach a position when it reads from text
  (`fix_position`, [L4 `src/de.rs` lines 316–441]).
- **F3. The bridge block is an untyped `Value`.** The configuration carries
  `bridge` "as written" [L1 lines 103–106]. The bridge crate validates it with
  its own `deny_unknown_fields` types [L5].
- **F4. Key order depends on the build.** serde_json keeps insertion order only
  with the feature `preserve_order` [L4 `Cargo.toml.orig` lines 62–65]. In this
  workspace only `gpui` turns it on [L7 `cargo tree -e features -i
  serde_json`]. ROSM-2 does not ask for it in `[workspace.dependencies]` [L6].
- **F5. Float parsing is "best-effort".** The feature `float_roundtrip` is off
  in this workspace [L7]. Without it, serde_json parses floats with "default
  best-effort precision". With it, "f64 -> JSON -> f64 produce output identical
  to the input" [L4 `Cargo.toml.orig` lines 66–74]. The e2e example has 16-digit
  quaternion values [L3].
- **F6. Other serde crates are already in Cargo.lock.** `serde_yaml
  0.9.34+deprecated` is a direct dependency of `rosm-workspace`. It reads YAML
  launch files [L6, L8]. `toml`, `schemars 1.2.3` and `serde_json_lenient` are
  in the lock as dependencies of `gpui` and `cbindgen` [L7].
- **F7. The drift test reads the field table.**
  `the_reset_document_field_table_matches_the_reader` compares the table in
  reset.md with `FIELDS` [L9 lines 480–520]. 618 lines of reader tests write
  JSON with `serde_json::json!` [L9]. Seven example files are JSON: three in
  `examples/fsm-demo/sim`, four in `examples/e2e-pilot` [L2, L3].
- **F8. The run id comes from the file stem.** It is the file name without its
  extension [L10 "Selected input and commands"]. A change of extension does
  not change the run id.

## 2. Facts: the ROS 2 and Gazebo ecosystem

- **E1.** "ROS 2 launch files can be written in XML, YAML, and Python." The
  choice "comes down to developer preference" [W1].
- **E2.** The `ros_gz_bridge` `config_file` is a "YAML file". It "must be a
  YAML array of maps" [W2]. In the corpus, 9 of 40 launch files use a bridge
  YAML file and 19 use CLI arguments [L11 section 3].
- **E3.** Node parameters are set "in the form of yaml files" with a
  `ros__parameters` key [W3]. `rcl_yaml_param_parser` depends on
  `libyaml_vendor` [W4]. `launch_yaml` loads files with `yaml.safe_load`
  [W5 line 48]. PyYAML is "a complete YAML 1.1 parser" [W6].
- **E4.** YAML 1.1 reads `y|Y|yes|Yes|YES|n|N|no|No|NO|...|on|On|ON|off|Off|OFF`
  as booleans [W7]. The YAML 1.2.2 core schema reads only
  `true|True|TRUE|false|False|FALSE` as booleans [W8 section 10.3.2]. Tabs must
  not be used for indentation [W8 section 6.1]. Anchors, aliases and local
  `!` tags are part of the language [W8 sections 3.2.1.2, 3.3.1].
- **E5.** Gazebo worlds and models are SDFormat, an XML format with the root
  element `<sdf>` [W9].

## 3. Facts: candidates against the criteria

Crate data is from the crates.io API [W10]: newest version, date of the newest
publish, downloads in the last 90 days. Criterion 6 (ecosystem fit) is
section 2. Criterion 8 (migration) is F7 and the note after the table.

| Candidate | 1 Hand writing | 2 Deterministic output | 3 Strict refusal with position | 4 Schema and editor | 5 Rust crate | 7 Safety |
| --- | --- | --- | --- | --- | --- | --- |
| JSON (today) | No comments, quotes on every key | `to_writer_pretty` [L1 line 354]. F4, F5 apply | `deny_unknown_fields` [W11]. Line and column from text [L4], lost by F2 | JSON Schema 2020-12 [W12]. VS Code `json.schemas` with `fileMatch` [W13] | serde_json 1.0.154, 2026-10-11, 405 M | Data only |
| JSONC | `//` and `/* */` comments, trailing commas with a warning [W13] | As JSON, comments are lost on rewrite | `serde_json_lenient`, a Google fork of serde_json [W14] | VS Code jsonc mode [W13] | serde_json_lenient 0.2.4 (in lock) [L7] | Data only |
| JSON5 | Comments, unquoted keys, single quotes, hex, `Infinity`, `NaN` [W15] | `Infinity` and `NaN` are valid values [W15] | Not checked | Not checked | json5 1.3.7, 2026-10-31, 17.7 M | Data only |
| YAML | Comments. 1.1 booleans (E4). No tabs in indentation [W8] | Many spellings of one value [W7, W8] | Depends on the crate (column 5) | yaml-language-server: modeline `# yaml-language-server: $schema=`, drafts 04 to 2020-12 [W16] | serde_yaml archived 2024-03-25, "no longer maintained" [W17]. serde_yml: RUSTSEC-2025-0068, "unsound and unmaintained" [W18]. serde_yaml_ng 0.10.0, 2024-05-26, 14.1 M. serde_norway 0.9.42, 2024-12-21, 10.3 M. serde-saphyr 2.1.0, 2026-11-03, 12.2 M: for a `bool` target it reads YAML 1.1 values such as `y`, `on`, `n`, `off` by default, a `strict_booleans` option stops this, no `unsafe` in the crate [W19] | Anchors and tags. serde-saphyr budgets are "intentionally quite permissive" [W19] |
| TOML | `#` comments. Only lowercase `true`/`false`. Duplicate keys invalid [W20] | One spelling per boolean [W20] | `toml::de::Error` has `span()`. Display shows "line 1, column 10" and a caret [W21] | Taplo `#:schema` header [W22] | toml 1.2.0, 2026-11-04, 296 M | Data only |
| KDL | Comments [W23] | Documents "fully roundtrip" [W23] | kdl-rs has spans and miette errors, no serde [W23] | Not checked | kdl 6.7.1, 2026-05-31, 1.6 M. knuffel (serde-like) 3.2.0, 2023-04-15 | Data only |
| RON | Comments, Rust syntax [W24] | Round trip through `ron::Value` "not guaranteed" [W24] | Error positions not stated [W24] | Editor plugins, no schema [W24] | ron 0.12.3, 2026-10-28, 22.9 M | Data only |
| XML (SDF-like) | Familiar from SDF (E5) | Attribute order and whitespace are free | roxmltree is in use for launch XML [L8], no serde path checked | XSD, not checked | Not checked | Entity expansion, not checked |
| Python / Starlark | Full language | Starlark is "deterministic and hermetic" [W25] | Errors are program errors | Not applicable | starlark 0.14.2, 2026-06-05, 3.2 M | Python runs code. Starlark has no side effects by default [W25] |
| CUE, Nickel, Jsonnet, Pkl, Dhall | Typed configuration languages [W26–W29] | Evaluation output | Language contracts, not serde | Own tools | CUE installs with Go [W26]. nickel-lang-core 0.19.0, 82 k. jrsonnet-evaluator 0.4.2, 322 k. serde_dhall 0.13.0, 42 k. rpkl needs the `pkl` binary [W30] | Dhall "forbids arbitrary side effects" [W27]. Jsonnet "side-effect free" [W28] |

Notes on criterion 4: VS Code's in-file `$schema` key "changes the JSON itself"
[W13]. The ROSM-2 reader refuses unknown fields (F1), so it refuses a
`$schema` key today. schemars 1.2.3 emits `"additionalProperties": false` for
a `deny_unknown_fields` struct [L12 `schema_exprs.rs` lines 440, 755].

Notes on criterion 8: the serde derive in F1 does not depend on the format
[W11]. A second format needs a second deserializer, a dispatch on the file
extension, the manual checks of F1 on a second value type, and the refusal
tests of F7 twice.

## 4. Recommendation

**Recommendation: keep strict JSON for version 3. Fix the reader. Publish a
JSON Schema.** The owner decides on comments (option B below).

The work for version 3:

1. Read the file text with `serde_json::from_slice` into the typed struct.
   Keep the version check and the moved and removed checks first. Then the
   `deny_unknown_fields` and missing-field refusals carry line and column,
   by the source read in F2. No test has run this yet.
2. Turn on `preserve_order` and `float_roundtrip` in `[workspace.dependencies]`
   (F4, F5). Then converter output does not depend on which crates are in the
   build, and pose values round-trip exactly.
3. The converter writes with `to_writer_pretty` from typed structs, fields in
   declaration order, one trailing newline (the `save` pattern, [L1 line 354]).
   A golden-file test can then compare output byte for byte.
4. Generate a JSON Schema with schemars from the same structs, including the
   bridge types (F3). Associate it through `json.schemas` and `fileMatch` in
   the example folders, not through a `$schema` key (section 3 notes). The
   alternative is to add `$schema` as one known, ignored field.

Why JSON wins on these criteria:

- Criteria 3, 5 and 8 favour JSON. serde_json is the most used crate in the
  set (W10). The reader, the bridge crate, the tests and seven examples are
  JSON (F6, F7). Precise refusals need a reader change, not a new format (F2).
- Criterion 2: JSON has one spelling for `true`, `false` and `null`. The
  converter controls key order and float text with two feature flags (F4, F5).
- Criterion 7: JSON has no tags, anchors or code.

Trade-offs the owner accepts with this choice:

- **No comments.** This is the main cost for a ROS newcomer. The example
  READMEs carry the explanations today [L2].
- **Not the ROS file format.** ROS users know YAML from parameters, bridge
  config files and launch files (E2, E3). They can bring the bridge YAML they
  already have only through the converter, not by pasting it.
- **Quotes and commas by hand.** A missing comma is a syntax error. With item
  1 above, the error names the line and the column.

Option B, for the owner: accept comments with JSONC. `serde_json_lenient` is
already in the lock (F6). The cost: the reader also accepts trailing commas
[W14], documents need to say which syntax is valid, and the converter cannot
keep a person's comments when it rewrites a file.

Why not the others:

- **YAML** fits the ecosystem best (E1 to E3). But the Rust crate that ROSM-2
  uses is archived (W17). One successor is unsound (W18). Two forks had no
  release since 2024 (W10). The active successor reads `y`, `on`, `n`, `off`
  as booleans for a `bool` field by default, and its README warns that an
  untyped value such as the `bridge` block (F3) can infer booleans
  incorrectly (W19). ROS users write YAML 1.1 already (E3). If the owner wants YAML later, the
  converter can read bridge YAML as input without a format change.
- **TOML** is the best second choice: comments, strict booleans, spans, a
  schema directive and a well-maintained crate (W20 to W22). The cost is a
  migration of seven files and the tests (F7), and deep nesting such as
  `bridge.mappings[].qos` needs `[[bridge.mappings]]` table headers [W20].
- **JSON5** allows `NaN` and `Infinity` (W15). The reader refuses non-finite
  poses today [L1 lines 225–230].
- **KDL** has no serde support in the reference crate (W23). **RON** is
  Rust-specific (W24). **XML** has no serde path in ROSM-2 (L8).
- **Python, Starlark and the configuration languages** make the file a
  program. A converter cannot write deterministic, refusable data into a
  program. CUE and Pkl need a non-Rust tool (W26, W30).

Two formats at once: possible (section 3 notes), but each refusal and each
example doubles. Do not do it for version 3.

## 5. Sources

Local (commit `2ef49ac`, read 2026-11-05):

- L1 `crates/rosm-runtime/src/reset.rs`
- L2 `examples/fsm-demo/sim/obstacles.json`, `examples/fsm-demo/sim/README.md`
- L3 `examples/e2e-pilot/simple_circuit.json`
- L4 serde_json 1.0.154 source, `~/.cargo/registry/src/*/serde_json-1.0.154/`
- L5 `crates/rosm-bridge/src/lib.rs` lines 60, 82, `crates/rosm-bridge/src/main.rs` line 23
- L6 `Cargo.toml`, `crates/rosm-workspace/Cargo.toml` line 14
- L7 `Cargo.lock`, and `cargo tree --offline -e features -i serde_json`
- L8 `crates/rosm-workspace/src/launch.rs` lines 149–200
- L9 `crates/rosm-runtime/tests/simulation_configuration.rs`
- L10 `docs/development/reset.md`
- L11 `docs/research/launch-to-simulation-corpus.md`
- L12 schemars_derive 1.2.3 source, `src/schema_exprs.rs`

Web (all read 2026-11-05):

- W1 ROS 2 docs (Jazzy source), Launch-file-different-formats.rst: https://raw.githubusercontent.com/ros2/ros2_documentation/jazzy/source/How-To-Guides/Launch-file-different-formats.rst
- W2 ros_gz_bridge README (jazzy): https://raw.githubusercontent.com/gazebosim/ros_gz/jazzy/ros_gz_bridge/README.md
- W3 ROS 2 docs (Jazzy source), Node-arguments.rst: https://raw.githubusercontent.com/ros2/ros2_documentation/jazzy/source/How-To-Guides/Node-arguments.rst
- W4 rcl_yaml_param_parser package.xml (jazzy): https://raw.githubusercontent.com/ros2/rcl/jazzy/rcl_yaml_param_parser/package.xml
- W5 launch_yaml parser.py (jazzy): https://raw.githubusercontent.com/ros2/launch/jazzy/launch_yaml/launch_yaml/parser.py
- W6 PyYAML: https://pyyaml.org/wiki/PyYAML
- W7 YAML 1.1 bool type: https://yaml.org/type/bool.html
- W8 YAML 1.2.2 specification: https://yaml.org/spec/1.2.2/
- W9 SDFormat specification: http://sdformat.org/spec
- W10 crates.io API, `https://crates.io/api/v1/crates/<name>` for each crate named
- W11 serde container attributes: https://serde.rs/container-attrs.html
- W12 JSON Schema specification: https://json-schema.org/specification
- W13 VS Code JSON editing: https://code.visualstudio.com/docs/languages/json
- W14 serde_json_lenient docs: https://docs.rs/serde_json_lenient/latest/serde_json_lenient/
- W15 JSON5 specification 1.0.0: https://spec.json5.org/
- W16 yaml-language-server: https://github.com/redhat-developer/yaml-language-server
- W17 serde-yaml repository: https://github.com/dtolnay/serde-yaml
- W18 RustSec serde_yml: https://rustsec.org/packages/serde_yml.html
- W19 serde-saphyr repository: https://github.com/bourumir-wyngs/serde-saphyr
- W20 TOML 1.1.0: https://toml.io/en/v1.1.0
- W21 toml crate error: https://docs.rs/toml/latest/toml/de/struct.Error.html
- W22 Taplo directives: https://taplo.tamasfe.dev/configuration/directives.html
- W23 kdl-rs repository: https://github.com/kdl-org/kdl-rs
- W24 RON repository: https://github.com/ron-rs/ron
- W25 Starlark specification: https://raw.githubusercontent.com/bazelbuild/starlark/master/spec.md
- W26 CUE repository: https://github.com/cue-lang/cue
- W27 Dhall: https://dhall-lang.org/
- W28 Jsonnet: https://jsonnet.org/
- W29 Nickel: https://nickel-lang.org/
- W30 rpkl repository: https://github.com/z-jxy/rpkl
