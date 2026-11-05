# YAML for simulation configuration version 3: deep dive

Status: research note, 2026-11-05. Sections 1 to 7 give facts. Each fact has a
source key (section 10) or a prototype key (appendix A). Section 8 lists risks.
Section 9 gives one recommendation with the label **Recommendation**. The owner
decides.

Question: the owner leans toward YAML for version 3. Version 3 is YAML only.
Version 2 stays JSON. The reader deserializes into typed serde structs with
`deny_unknown_fields`, through serde-saphyr with `strict_booleans`, and refuses
unknown tags. schemars generates a published JSON Schema. A converter from
launch files writes the files. This note lists every reason for and against
that plan that the author could check.

Method. The author read the serde-saphyr and granit-parser source at the
commits in S1 and S2. The author built a prototype in a scratch cargo project
with rustc 1.93.0 and cargo 1.93.0, the version that `rust-toolchain.toml`
pins (L1). The prototype is outside the repository. Appendix A has its exact
outputs. Statements marked "not checked" are open.

Terms. "Strict options" means `strict_booleans: true` and
`reject_unsupported_tags: true`. "Defaults" means `Options::default()`.

## 1. Short answer

- serde-saphyr 2.1.0 does what the plan needs: typed refusals with line,
  column and a source snippet, strict booleans, tag refusal, duplicate-key
  refusal, an alias budget, a deterministic emitter, and exact f64 round
  trips (P1 to P6).
- The emitter's default output reads back to the same values in PyYAML
  (both loaders) and yaml-cpp, the two parsers of the ROS tools (P7, P8).
- Three gaps exist: one maintainer, frequent major releases, and a quoted
  scalar such as `"16"` that fills a number field (sections 2.1, 2.7).
- The official-organisation fork `yaml_serde` is stricter on quoted scalars.
  But its emitter writes `on`, `yes` and `12:30` without quotes, and PyYAML
  then reads booleans and integers (P11).

## 2. serde-saphyr in depth (question 1)

### 2.1 Maintainers, bus factor, cadence, issues, security

- **Repository.** Created 2025-09-27, owner type "User", 242 stars,
  32 forks, not archived, last push 2026-11-04 [W1].
- **One person writes almost all commits.** 1223 commits at `ef4862b`. The
  authors "Bourumir Wyngs" (731), "audrius" (339) and "Bourumir" (63) give
  1133 commits, 92.6 %. The GitHub profile of `bourumir-wyngs` says: "My real
  name is Audrius Meškauskas. I work as a research software engineer at ETH
  Zurich" [W2]. 24 e-mail addresses appear in the log. 45 commits come from
  other people, excluding dependabot [S1 `git log`].
- **One crates.io owner.** `bourumir-wyngs` is the only owner of serde-saphyr
  and of granit-parser [W3].
- **Release cadence.** 39 versions from 0.0.1 (2025-09-27) to 2.1.0
  (2026-11-03). 1.0.0 is from 2026-07-31. 2.0.0 is from 2026-10-13 [W3].
  The 2.1.0 changelog announces a further change of default: "This setting
  will be default in next major release" (`reject_tagged_field_names`) [S1
  `CHANGELOG.md`].
- **A regression in the newest release.** Issue #264 "Breaking change: empty
  YAML files cannot be parsed anymore". The owner answered "Confirmed, will be
  fixed on 2.1.1". The fix is in "Unreleased" [W4, S1 `CHANGELOG.md`].
- **Issues.** 101 issues: 1 open, 100 closed. For 96 closed issues by other
  people, the median time from open to close is 0.85 days, the 90th percentile
  10.3 days [W5, computed from the GitHub issues API]. The open issue is #231,
  tagged enum variants named after reserved YAML tags.
- **Downloads and users.** 12.29 M downloads in 90 days, 582 reverse
  dependencies on crates.io [W3]. CI builds nushell as a downstream project
  [S1 `.github/workflows/downstream-nushell.yml`].
- **Security.** No RustSec advisory exists for serde-saphyr or granit-parser
  (no folder under `crates/` in advisory-db) [W6]. The GitHub security
  advisory list of the repository is empty [W1]. `SECURITY.md` says "supports
  only the latest released version" and "we do not backport fixes" [S1].
  Both crates set `#![forbid(unsafe_code)]` [S1 `src/lib.rs` line 1, S2
  `src/lib.rs` line 168].

### 2.2 The parser: granit-parser

- **Origin.** The README says: "This crate started as a fork of saphyr-parser
  that descends from yaml-rust ... The project has since diverged
  significantly and is now maintained as an independent project" [S2
  `README.md`]. The git history starts with yaml-rust's first commit of
  2015-05-24 [S2 `git log`].
- **Maintainer.** Same person as serde-saphyr. Since 2026-04-30, 206 of 213
  commits are by that person [S2 `git log`]. First crates.io release
  2026-05-01. 2.1.0 is from 2026-11-02. MSRV 1.81.0 [W3].
- **Relation to saphyr and yaml-rust2.** yaml-rust2 "will receive only basic
  maintenance and keep a stable API" [W7]. saphyr-parser is in the
  `saphyr-rs/saphyr` repository. Issue #102 "New release" (2026-01-13) shows
  a gap in saphyr releases. A user wrote on 2026-06-24: "I switched to
  https://github.com/bourumir-wyngs/granit-parser fork which so far has been
  actively maintained" [W8]. saphyr-parser 0.3.3 is from 2026-10-27 [W3].
- **Goals.** The README lists "compliance with the yaml-test-suite" and
  "quickly incorporate the changes we need for the upstream dependency
  serde-saphyr" [S2 `README.md`].

### 2.3 YAML test-suite conformance

- granit-parser has the official suite as a git submodule
  (`tests/yaml-test-suite`, commit `45db50a`). It has a test harness
  `tests/yaml-test-suite.rs` that compares parser events. CI runs it after
  `git submodule update --init` [S2 `.gitmodules`, `Cargo.toml` lines 51–52,
  `.github/workflows/ci.yml` lines 63–69]. CI on master passed on
  2026-11-01 [W9]. The author did not run this harness, because it is code
  from a cloned repository.
- The serde-saphyr README claims: "all 350 active test IDs and all 402 active
  cases from the data-2022-01-17 release are represented (9C9N is
  intentionally relaxed to keep the library compatible with PyYAML and
  ruamel.yaml)" [S1 `README.md` line 60].
- **Own measurement (P10).** The author wrote a harness in the prototype. It
  reads each of the 402 cases of the `data-2022-01-17` data release [W10] with
  `from_multiple_with_options::<serde_json::Value>`. It drops null documents
  and compares numbers as f64. This measures values, not parser events.
  Results with defaults:
  - Invalid YAML refused: 93 of 94. The one accepted case is 9C9N, the case
    the README names.
  - Value equal to the suite's `in.json`: 278 of 279. The one failure is
    565N, a `!!binary` value that a `serde_json::Value` string cannot hold.
  - Cases without `in.json`: 2 of 29 parse. The 27 others have null keys or
    collection keys, for example `: a` (2JQS) and `{ &a [a, &b b]: *b }`
    (X38W). A `serde_json::Value` cannot hold these keys. This is a limit of
    the harness target, not a parser refusal.
  - With strict options: 263 of 279 values equal. The 15 extra refusals are
    `unsupported tag` for local and application tags such as `!foo`,
    `!!set` and `!!omap`. That is the intended effect of
    `reject_unsupported_tags`.

### 2.4 Fuzzing

- serde-saphyr has eight cargo-fuzz targets in `fuzz/fuzz_targets`, for
  example `raw_deserialize`, `duplicate_keys`, `aliases_merges` and
  `serialize` [S1 `fuzz/README.md`]. The scheduled CI job runs "every fuzz
  target" three times a month ("1st, 11th, and 21st") [S1
  `.github/workflows/ci.yml` lines 5, 42–58]. The fuzz README says each target
  runs "for five minutes" in scheduled CI [S1 `fuzz/README.md`].
- granit-parser has ten fuzz targets. Its fuzz workflow runs on each pull
  request, on push to master and weekly, with `FUZZ_SECONDS: 1200` per target
  [S2 `.github/workflows/fuzz.yml`]. The last run on master passed on
  2026-11-01 [W9].
- serde-saphyr also runs its tests under Miri [S1 `.github/workflows/miri.yml`].
- Neither project is in OSS-Fuzz. `google/oss-fuzz` has no
  `projects/serde-saphyr` and no `projects/granit-parser` folder [W11].

### 2.5 MSRV

- serde-saphyr 2.1.0 declares `rust-version = "1.89"`. granit-parser declares
  1.81.0 [S1 `Cargo.toml`, W3]. ROSM-2 pins `channel = "1.93.0"` and
  `rust-version = "1.93"` [L1].
- The prototype builds and runs with rustc 1.93.0 (P0). No CI job in
  serde-saphyr tests the declared MSRV. The workflows install `stable` and
  `nightly` only [S1 `.github/workflows/rust.yml`, `miri.yml`].

### 2.6 Dependencies and build time

- With default features, serde-saphyr adds 16 crates to a project that has
  only `serde` (derive) and `serde_json` (12 crates to 28) [P9].
- 6 of these 16 crates are not in ROSM-2's `Cargo.lock` today:
  `annotate-snippets`, `anstyle`, `encoding_rs_io`, `granit-parser`,
  `arraydeque`, `nohash-hasher` [P9, L2].
- Clean build wall time on an Apple M4 Max, three runs each [P9]:

  | Project | Debug (s) | Release (s) |
  | --- | --- | --- |
  | serde + serde_json | 2.53, 2.63, 2.83 | 2.63, 2.66, 2.73 |
  | + serde-saphyr 2.1.0 | 2.82, 2.85, 2.86 | 4.79, 4.85, 5.09 |

- The crate says "Normal builds use core only, to allow building serde-saphyr
  in parallel with serde" [S1 `Cargo.toml`].

### 2.7 Errors and refusal behaviour (prototype, strict options)

All rows are from P1. Each refusal names the line and the column, and shows
a snippet with a caret.

| Input | Result |
| --- | --- |
| Unknown top-level field `wrold_name` | `` line 5 column 1: unknown field `wrold_name`, expected one of version, world, ... `` |
| Unknown nested field `frmae_id` in a bridge mapping | `` line 12 column 7: unknown field `frmae_id`, expected one of id, kind, ... `` |
| Missing `scope_topics` | `` line 3 column 1: missing field `scope_topics` `` |
| `depth: sixteen` | `line 5 column 119: invalid u16` |
| `kind: lidar` | `` line 5 column 47: unknown variant `lidar`, expected one of clock, pose, ... `` |
| `position: [1.0, 2.0]` | `line 8 column 12: invalid length 2, expected an array of length 3` |
| Duplicate top-level `world` | `line 5 column 1: duplicate mapping key: world, set DuplicateKeyPolicy in Options if acceptable` |
| Duplicate nested `name` | `line 7 column 5: duplicate mapping key: name, ...` |
| Tab used for indentation | `line 4 column 2: tabs disallowed within this context (block indentation)` |
| Sibling key indented by one space | `line 3 column 14: mapping values are not allowed in this context` |
| `version: 2.0` into `u32` | `line 1 column 10: invalid u32` |
| `!!python/object/apply:os.system [...]` | `` unsupported tag `!!python/object/apply:os.system` `` |
| `!custom w.sdf` | `` unsupported tag `!custom` `` |
| Two documents with `---` | `multiple YAML documents detected; use from_str_multiple ...` |
| Inline `$schema: x.json` key | `` line 1 column 1: unknown field `$schema`, ... `` |
| `#[serde(flatten)]` struct, extra key | `` unknown field `c` `` (no line, no column) |

Observations:

- **Quoted scalars fill typed fields.** `depth: "16"` gives `16`.
  `b: "true"` gives `true`. `f: '1.5'` gives `1.5`. With defaults,
  `b: 'yes'` gives `true` [P1, P2]. In YAML 1.2.2, a quoted scalar has the
  non-specific tag `!` and resolves to a string [W12 section 10.3.2]. PyYAML
  and rcl keep a quoted scalar as a string (P5, P7). The JSON Schema refuses
  `depth: "64"` (P6). So the editor and the reader disagree. No option
  changes this. `no_schema` only acts on plain scalars that go into string
  fields [S1 `README.md` line 409, `src/de/deserializer.rs` lines 1202–1215].
  `deserialize_bool` takes the scalar text and does not read its style [S1
  `src/de/deserializer.rs` lines 1091–1100]. No issue in the tracker reports
  this [W5].
- **Integers fill float fields.** `orientation: [0, 0, 0, 1]` reads as
  `[0.0, 0.0, 0.0, 1.0]` [P1].
- **Non-finite floats fill f64 fields.** `.inf`, `-.inf`, `.nan` and `.NaN`
  read as infinity and NaN in an `f64` field with strict options [P2]. The
  option `reject_non_finite_typeless_float` applies only to untyped values
  [S1 `src/de/options.rs` lines 475–491]. The v2 reader refuses non-finite
  poses by its own check [L3].
- **The snippet arrow column differs from the true column when the line is
  cropped.** For `depth: sixteen`, the header says `line 5 column 119` and the
  arrow line says `<input>:5:66` on a line cropped with `…`. With
  `crop_radius: 300`, the arrow line says `5:119` and the caret is under
  `sixteen` [P1]. Default `crop_radius` is 64 [S1 `src/de/options.rs` line 756].
- **Empty input.** An empty file gives `unexpected end of input at line 1,
  column 1`. A comment-only file gives the same error with a snippet [P1].
  The unreleased fix of #264 accepts empty input only for targets whose
  fields "can be omitted" [S1 `CHANGELOG.md`]. Version 3 has required fields,
  so empty input stays an error.
- **CRLF and a UTF-8 BOM** read correctly. JSON text reads as YAML: the v2
  `obstacles.json` reads into the v3 types without change [P1].

### 2.8 Options: unknown fields, flatten, untagged, duplicates, tags, aliases

- **`deny_unknown_fields`** works and gives the location (P1 rows 1 and 2).
- **`#[serde(flatten)]`** with `deny_unknown_fields` loses the location: the
  error is only `` unknown field `c` ``. `strict_booleans` still applies inside
  the flattened struct (`b: yes` is refused) [P1]. The option docs say that
  flatten and untagged enums take a buffered path [S1 `src/de/options.rs`
  lines 447–450].
- **Untagged enums** read `v: on` as `Text("on")` with strict options and as
  `Flag(true)` with defaults. `v: 0755` reads as `Num(755.0)`, a decimal
  [P1]. PyYAML, rcl and yaml-cpp `as<int>` read `0755` as 493 (P5, P7, P8).
- **Duplicate keys.** The default policy is `DuplicateKeyPolicy::Error`. Other
  policies are `FirstWins`, `LastWins` and `PassThrough` [S1
  `src/de/options.rs` lines 29–41, 742].
- **Merge keys.** The default is `MergeKeyPolicy::Merge`. `<<: *m` merges with
  strict options. `MergeKeyPolicy::Error` refuses it with `YAML merge keys are
  not allowed by configured policy` [P1, S1 `src/de/options.rs` lines 322–330].
- **Tags.** With defaults, a scalar tag such as `!!python/name:os.system w.sdf`
  is dropped and the field reads `w.sdf`. With `reject_unsupported_tags` it is
  refused. `!!str` stays accepted [P1]. serde-saphyr never executes a tag.
- **Alias bomb.** Nine levels of nine aliases (9^9 leaves) into a
  `serde_json::Value` stop after 90 ms with `budget breached: Nodes { nodes:
  250001 }`. The snippet shows where the alias is used and where the anchor
  is defined [P1]. Default limits include `max_nodes: 250_000`,
  `max_depth: 64`, `max_aliases: 50_000` and `max_total_replayed_events:
  1_000_000` [S1 `src/de/budget.rs` lines 277–304, `src/de/options.rs` lines
  187–195]. The replay limit is checked in the event layer, so it does not
  depend on the target type [S1 `src/de/live_events.rs` line 954]. 200 nested
  flow sequences stop at `budget breached: Depth { depth: 65 }` [P1]. In the
  typed v3 struct, a nested alias bomb cannot reach a `Vec<String>` field: the
  first nested alias gives `expected string scalar` [P1].

### 2.9 Serializer

- **Determinism.** 1000 emits of each example in one process are identical.
  A second process run gives the same SHA-1 for every emitted file [P3].
  Field order is the struct declaration order (appendix A.3).
- **Round trip.** Emitted YAML reads back equal to the source struct for both
  examples and for 55 risky strings [P3].
- **f64.** 200,000 finite f64 values (16 fixed edge values and pseudo-random
  bit patterns) emit and read back with 0 bitwise differences. The two
  quaternion values emit as `-0.7071080798594735` and `0.7071054825112363`
  [P4]. The emitter uses `zmij` and adds `.0` and an exponent sign to fit the
  YAML 1.1 float pattern: `1.0e-7`, `1.0e+21`, `5.0e-324` [P4, S1
  `src/ser/zmij_format.rs`].
- **Quoting.** With defaults (`yaml_12: false`), the emitter quotes every
  string that a YAML 1.1 or 1.2 reader can read as another type: `"on"`,
  `"yes"`, `"NO"`, `"y"`, `"1.0"`, `"0755"`, `"0o17"`, `"1e3"`, `".inf"`,
  `"~"`, `"null"`, `"12:30"`, `"2001-12-14"`, `"<<"`, `"="`. It leaves safe
  strings plain: `in:=/f1/camera`, `--ros-args`, `model://m`, `a:b` [P3].
  The option docs say this is to "preserve their type across readers" [S1
  `src/ser/options.rs` lines 155–168].
- **`yaml_12: true`** removes the quotes from `on`, `yes`, `NO`, `y`, `n`,
  `off`, `12:30`, `1:20:30`, `2001-12-14`, `<<` and `=` [P3]. PyYAML then
  fails on `<<` and `=` and reads the others as booleans, integers and a date
  [P5].
- **Style.** Maps and sequences emit in block style. A sequence of sequences
  emits as `- - 1`. Empty collections emit as `[]` and `{}`. The wrapper
  `FlowSeq` emits `position: [53.5, -9.0, 0.1]` on one line [P3]. Without it,
  each pose number takes one line (appendix A.3).

## 3. YAML 1.1 and 1.2, and ROS (question 2)

### 3.1 Who reads ROS YAML, and how

- `rcl_yaml_param_parser` (node parameters) uses libyaml and infers types in
  C. Plain `y`, `yes`, `on` and case variants are booleans. Integers go
  through `strtoll(value, &endptr, 0)`, so a leading `0` is octal. Quoted
  scalars skip inference [W13 lines 103–114, 150–154, 171–198]. The author
  tested version 9.2.11 from the local pixi environment (P7).
- `ros_gz_bridge` reads its config file with yaml-cpp: `YAML::Load(in)` and
  `yaml_node[kLazy].as<bool>()` [W14 lines 16, 207, 225]. The author tested
  yaml-cpp 0.8.0 (P8).
- `launch_yaml` uses PyYAML `yaml.safe_load` [W15]. PyYAML is "a complete
  YAML 1.1 parser" [W16]. The author tested PyYAML 6.0.3 with libyaml (P5).
- yaml-language-server defaults to YAML 1.2 (`yaml.yamlVersion`) [S3
  `README.md` lines 7, 40].

### 3.2 One token, six readers

Spec rows are from W17 (YAML 1.1 types) and W12 (YAML 1.2.2 core schema).
Tool rows are measured (P2, P5, P7, P8). "str" means the value stays a string.

| Plain token | YAML 1.1 | YAML 1.2 core | PyYAML 6.0.3 | rcl params 9.2.11 | yaml-cpp 0.8.0 | serde-saphyr strict, typed target |
| --- | --- | --- | --- | --- | --- | --- |
| `on`, `yes`, `NO`, `Off` | bool | str | bool | bool | `as<bool>` true/false | bool field: refused. str field: str |
| `y` | bool | str | str | bool | `as<bool>` true | bool field: refused. str field: str |
| `tRUE` | str | str | str | str | `as<bool>` error | bool field: refused (defaults: `true`) |
| `0755` | int 493 (base 8) | int 755 | 493 | integer 493 | `as<int>` 493, `as<double>` 755 | f64 field: 755.0. u32 field: refused |
| `0o755` | str | int 493 | str | str | error | u32 field: 493 |
| `1_000` | int 1000 | str | 1000 | str | error | u32 field: 1000 |
| `1e3` | str (no dot) | float 1000 | str | double 1000 | `as<double>` 1000 | f64 field: 1000.0 |
| `1.0e+3` | float | float | 1000.0 | double 1000 | 1000 | 1000.0 |
| `.inf` | float | float | inf | double inf | inf | f64 field: inf |
| `12:30` | int 750 (base 60) | str | 750 | str | str | str field: str. Number fields: refused |
| `2001-12-14` | timestamp | str | `datetime.date` | str | str | str |
| `~` | null | null | None | not checked | null | `None` in an `Option` field |
| `'yes'` (quoted) | str | str | `'yes'` | string | `as<bool>` true | bool field: refused (defaults: `true`) |
| `"16"` (quoted) | str | str | not checked | string `16` | `as<int>` 16 | u32 field: 16 |

### 3.3 What a user hits when they paste ROS YAML into a v3 file

With typed targets and strict options, the v3 reader refuses or keeps as a
string every case in the table, except these:

1. `yes`, `on`, `y` and `off` in a boolean field are refused. In ROS
   parameters they are booleans. The error names the line and says
   `invalid boolean (strict mode expects true/false)` [P2].
2. `0755` in a float field reads as 755.0. In ROS parameters it is 493. In an
   integer field it is refused [P2, P7].
3. `1e3` in a float field reads as 1000.0. PyYAML reads the string `"1e3"`
   [P2, P5].
4. `12:30` in a string field stays `"12:30"`. PyYAML reads 750 [P2, P5].
5. A quoted `"16"` in a number field reads as 16. rcl and PyYAML keep a
   string [P1, P7].
6. Anchors, aliases and merge keys work unless the owner sets
   `MergeKeyPolicy::Error` [P1]. rcl does not support anchors: issue
   ros2/rcl#563 is open [W18].

ROS itself had the boolean problem: ros2/rclcpp#1983 "'yes' and 'no' string
parameters are confused for bool parameters" [W19]. rcl added `!!str` support
in ros2/rcl#999, merged 2023-01-04 [W20]. serde-saphyr strict accepts `!!str`
on a string field [P1].

### 3.4 Can ROS tools read our output unchanged?

- **PyYAML.** Both emitted examples and the 55 risky strings load equal to
  the Rust values with `SafeLoader` and `CSafeLoader`. 200,000 floats load
  with 0 bitwise differences [P5].
- **yaml-cpp.** The scalar texts of the risky strings are identical. The
  quaternion texts are identical. 199,903 of 200,000 floats convert with
  `as<double>` and match bitwise. 97 subnormal values (below
  2.2250738585072014e-308, for example `5.0e-324`) fail with
  `bad conversion` [P8]. No ROSM-2 field holds such values today.
- **rcl.** A v3 file is not a parameter file (no `ros__parameters`), so rcl
  does not read it. The token table shows that the quoted output stays a
  string in rcl [P7].
- **Condition.** This holds only with `yaml_12: false`, the default. With
  `yaml_12: true`, PyYAML fails on the file (section 2.9).

## 4. Rust YAML crates today (question 3)

Version, date of the newest version, 90-day downloads and declared MSRV are
from the crates.io API [W3]. Status quotes are from each repository README or
from RustSec [W6, W21–W26].

| Crate | Newest | 90-day downloads | MSRV | Status and base |
| --- | --- | --- | --- | --- |
| serde-saphyr | 2.1.0, 2026-11-03 | 12.29 M | 1.89 | Pure Rust on granit-parser, `forbid(unsafe_code)`, active (section 2) |
| yaml_serde | 0.10.7, 2026-08-18 | 4.47 M | 1.82 | "the actively maintained fork of serde-yaml", on `libyaml-rs`, "libyaml translated from C to unsafe Rust" [W21, W21b] |
| serde_yaml | 0.9.34+deprecated, 2024-03-25 | 98.90 M | 1.64 | Archived, "no longer maintained" [W22]. ROSM-2 uses it for launch files [L2] |
| serde_norway | 0.9.42, 2024-12-21 | 10.37 M | 1.71.1 | "A hard-fork of Serde YAML", on unsafe-libyaml-norway [W23] |
| serde_yaml_ng | 0.10.0, 2024-05-26 | 14.19 M | 1.64 | "only follows the YAML specification 1.1", on unsafe-libyaml [W24] |
| serde_yml | 0.0.13, 2026-05-27 | 4.63 M | 1.85.0 | Archived. RUSTSEC-2025-0068 "unsound and unmaintained" [W6] |
| serde_yaml_bw | 2.5.8, 2026-09-07 | 0.19 M | none | Same maintainer as serde-saphyr. README recommends serde-saphyr. Not checked further |
| serde_yaml2 | 0.1.3, 2025-05-12 | 1.44 M | none | Serde on yaml-rust2. Not checked further |
| yaml-rust2 | 0.13.0, 2026-09-11 | 21.86 M | 1.85.0 | Parser only, "only basic maintenance" [W7] |
| saphyr, saphyr-parser | 0.3.3, 2026-10-27 | 1.17 M, 7.70 M | 1.85.0 | Parser and tree, "fully YAML 1.2 compliant", no serde crate yet ("soon-to-be `saphyr-serde`") [W25] |
| saphyr-serde | 0.0.0, 2024-04-02 | 0.00 M | none | Placeholder only [W3] |
| unsafe-libyaml | 0.2.11, 2024-03-17 | 85.94 M | 1.56 | RUSTSEC-2024-0449: "archived by its owner on 2024-03-25 and is read-only" [W6] |
| libyaml-safer | 0.3.0, 2025-12-22 | 0.04 M | 1.64 | Safe Rust translation of libyaml, parser and emitter, no serde [W26] |
| libyaml-rs | 0.3.0, 2026-03-11 | 4.38 M | 1.60 | Base of yaml_serde [W21b] |
| yaml-rust | 0.4.5, 2021-01-03 | 36.63 M | none | RUSTSEC-2024-0320, unmaintained [W6] |
| marked-yaml, yaml-peg | 0.8.0 / 1.0.9 | 0.16 M / 0.01 M | none | Small user base. Not checked further |

**yaml_serde, hands-on (P11).** The author ran the same probes through
`yaml_serde` 0.10.7:

- Better than serde-saphyr: a quoted `"16"` into `u16` is refused, with the
  path `bridge.mappings[0].qos.depth` and `line 5 column 119`. `on`, `yes` and
  `tRUE` into `bool` are refused by default. Quoted `'true'` into `bool` is
  refused.
- Worse than serde-saphyr: a duplicate key gives `` duplicate field `world` ``
  without line or column. `!!python/name:os.system w.sdf` is accepted as
  `w.sdf` and there is no option to refuse tags (not checked further). No
  snippet.
- **Emitter.** It writes `on`, `yes`, `NO`, `12:30`, `2001-12-14`, `<<` and `=`
  without quotes. PyYAML fails on `<<`. Without `<<` and `=`, PyYAML reads
  `[True, True, 'y', False, '0755', '1e3', 750, datetime.date(2001, 12, 14)]`
  for the strings `on, yes, y, NO, 0755, 1e3, 12:30, 2001-12-14`. So
  converter output from yaml_serde can change type in ROS tools.
- It depends on `libyaml-rs`. Its README says: "[libyaml] translated from C to
  unsafe Rust" and "a fork of the archived dtolnay/unsafe-libyaml" [W21b].

## 5. Schema tooling (question 4)

- **Draft.** schemars 1.2.3 emits `"$schema":
  "https://json-schema.org/draft/2020-12/schema"` with `$defs`. It can also
  emit draft-07 with `SchemaSettings::draft07()` [P6].
- **Strictness.** For each `deny_unknown_fields` struct the schema has
  `additionalProperties: false` (9 occurrences) [P6]. The `jsonschema` crate
  0.60.2 validates both YAML examples as valid. It refuses `wrold_name` with
  "Additional properties are not allowed ('wrold_name' was unexpected)" and an
  inline `$schema` key the same way [P6].
- **Vague errors under `Option`.** schemars writes `Option<MappingSet>` as
  `anyOf: [{$ref}, {type: null}]`. An error deep in the bridge, such as
  `depth: 70000` or `kind: lidar`, is reported at `/bridge` as "is not valid
  under any of the schemas listed in the 'anyOf' keyword" [P6].
- **yaml-language-server.** The README says: "Schema validation supports JSON
  Schema draft-04, draft-07, 2019-09, and 2020-12" [S3 `README.md` line 9].
  Support for 2019-09 and 2020-12 came in 1.20.0 [S3 `CHANGELOG.md` lines
  125–127]. The checked commit is version 2.1.0 [S3 `package.json`]. The VS
  Code extension `redhat-developer/vscode-yaml` 2.0.0 was released 2026-10-16
  and depends on `yaml-language-server` [W27]. The author did not run the
  language server or the extension.
- **Modeline.** `# yaml-language-server: $schema=<schema-url-or-path>`.
  "Relative paths in modelines are resolved from the YAML file's location"
  [S3 `README.md` lines 81–95]. The modeline regex is
  `^#\s+(?:yaml-language-server\s*:|\$schema:)` [S3
  `src/languageservice/services/modelineUtil.ts` line 30].
- **The modeline and the strict reader.** Both prototype files start with the
  modeline. They read into the typed structs with strict options and equal
  the JSON originals [P1]. A comment is not a field. An inline `$schema:` key
  is refused by the reader (section 2.7) and by the schema.
- **File-name association.** `*.sim.yaml` needs `yaml.schemas` with a glob in
  the user or workspace settings, or a SchemaStore catalog entry
  (`yaml.schemaStore.enable`, default true) [S3 `README.md` lines 55–58,
  107–122].

## 6. Precedents (question 5)

- **Kubernetes.** sigs.k8s.io/yaml "first converts YAML to JSON using go-yaml
  and then uses `json.Marshal` and `json.Unmarshal`" [W28]. "By default, the
  API server drops fields that it does not recognize". Validation levels are
  "`Ignore`, `Warn` (default), and `Strict`". Strict "rejects the request with
  a 400 Bad Request error when it detects any unknown or duplicate fields".
  kubectl defaults to `--validate=true`, "strict server-side field
  validation" [W29]. KEP-2885 reported that "sigs.k8s.io/yaml does not
  currently have a strict unmarshaling mechanism" [W30]. KEP-5295 (KYAML), an
  output format, lists "The Norway Bug" and "Wrongly indented YAML is
  syntactically valid but does not marshal properly" [W31].
- **Docker Compose.** The spec says boolean values "should be enclosed in
  quotes to ensure they are not converted to True or False by the YAML
  parser" [W32]. Unknown fields: "Compose ignores any fields that start with
  `x-`, this is the sole exception where Compose silently ignores
  unrecognized fields" [W33]. Its JSON Schema uses draft 2020-12 with
  `additionalProperties: false` at the root and allows only `^x-` extra keys
  [W32b].
- **GitHub Actions.** Anchors became available in 2025. The changelog of
  2025-09-18 says anchors help "ensure better conformance with the YAML spec"
  [W34].
- **ROS 2 launch YAML.** `launch_yaml` refuses unknown keys: "Unexpected
  key(s) found" [W15b]. The ROS docs call the choice between XML, YAML and
  Python "developer preference" (earlier study, W1 there).
- **ROS 2 parameters, MoveIt, Nav2.** Parameter files are typed by inference
  in rcl (section 3). MoveIt packages use `generate_parameter_library`, which
  generates declaration and validation from "declarative YAML" (subagent
  finding, not checked by the author). A MoveIt user reported a crash when
  `joint_limits.yaml` held ints: "variables are as ints and not as doubles,
  which causes the "move_group" process to crash", in moveit/moveit2#2738,
  "Robot Model not Loaded: MoveIt w/ RVIZ", closed [W35].
- **Gazebo.** The `ros_gz_bridge` config file is "a YAML array of maps", and
  "YAML config does not support any substitutions" [W36]. Gazebo worlds stay
  SDFormat XML (earlier study, E5). The subagent found no yaml-cpp in gz-sim.
  The author did not check this.
- **StrictYAML.** It "sidesteps this problem by ignoring key parts of the
  spec" for a "'zero surprises' parser" [W37].

Pattern: each project that uses YAML for strict typed config refuses unknown
fields in its own layer, publishes a JSON Schema, and tells users to quote
booleans or numbers that must stay strings.

## 7. Prototype results (question 6)

Prototype keys used above. Appendix A has the outputs.

- **P0** Build with rustc 1.93.0. Dependencies: serde-saphyr `=2.1.0`,
  schemars `=1.2.3`, serde_json with `float_roundtrip`, jsonschema `=0.60.2`,
  yaml_serde `=0.10.7`.
- **P1** Parse cases (A.1).
- **P2** Scalar probe: 35 tokens into `String`, `bool`, `f64`, `u32` fields,
  strict options and defaults (A.2).
- **P3** Emit: determinism, round trip, quoting, style (A.3).
- **P4** f64 round trip, 200,000 values (A.4).
- **P5** PyYAML 6.0.3 reads the emitted files (A.5).
- **P6** schemars schema and jsonschema validation (A.6).
- **P7** rcl_yaml_param_parser 9.2.11 type inference (A.7).
- **P8** yaml-cpp 0.8.0 reads the emitted files (A.8).
- **P9** Dependency count and build time (section 2.6).
- **P10** Own yaml-test-suite harness (A.9).
- **P11** yaml_serde 0.10.7 with the same probes (A.10).

## 8. Risks and mitigations

| Risk | Evidence | Mitigation |
| --- | --- | --- |
| One maintainer for the crate and its parser | 92.6 % of commits, sole crates.io owner (2.1) | Keep all serde-saphyr calls in one module with one read and one write function. Then a change of crate touches one file. yaml_serde is the fallback for reading (section 4) |
| Breaking releases every few months | 1.0.0 in July, 2.0.0 in October, next major announced, #264 regression (2.1) | Pin `=2.1.x`. Read the CHANGELOG at each bump. Run the refusal and golden tests at each bump |
| Quoted scalars fill number and bool fields | P1, P2 | Publish the schema so the editor flags them (P6). Report the behaviour upstream and ask for an option. Or accept and document it |
| Non-finite floats accepted in `f64` fields | P2 | Refuse non-finite values in the v3 reader for every float field, as v2 does for poses (L3) |
| Location lost under `flatten` | P1 | Do not use `#[serde(flatten)]` or `#[serde(untagged)]` in v3 types. Type the `bridge` block instead of a `Value` |
| ROS tools read the output differently | P5, P8, section 3 | Keep `yaml_12: false`. Add one test that loads golden output with PyYAML |
| Users paste YAML 1.1 values (`yes`, `on`, `0755`) | Section 3.3 | `strict_booleans` refuses them in bool fields with a location. Document the table in 3.3 |
| Cropped snippet shows a display column | P1 | Raise `crop_radius`, or show `Error::location()` in the window (S1 `src/de/error.rs` line 1801) |
| Alias and size attacks | P1 | Keep the default Budget. It stopped a 9^9 bomb in 90 ms |
| Vague schema errors under `Option` | P6 | Make `bridge` a non-`Option` field with a default, or post-process the schema |
| Empty file behaviour changes in 2.1.1 | #264 | Add a test that an empty v3 file is refused |
| Version `2.0` not accepted as an integer | P1 | Document that v3 needs `version: 3` |

## 9. Recommendation

**Recommendation: use YAML for version 3 through serde-saphyr, pinned, with
the conditions below.** The evidence answers the reasons the earlier study
gave against YAML. The active crate is pure safe Rust. Strict booleans are
one option. Refusals carry a line, a column and a snippet without a reader
change. The emitter output is deterministic, round-trips f64 exactly, and
reads the same in PyYAML and yaml-cpp. The main cost is a single maintainer.

Conditions:

1. Reader options: `strict_booleans: true`, `reject_unsupported_tags: true`,
   `reject_tagged_field_names: true`, `duplicate_keys:
   DuplicateKeyPolicy::Error` (set explicitly), default `Budget`. The owner
   decides `merge_keys`. `MergeKeyPolicy::Error` keeps one way to write each
   file.
2. Writer options: defaults (`yaml_12: false`). Optionally `FlowSeq` for
   `position` and `orientation`.
3. Types: no `flatten`, no `untagged`, no `serde_json::Value`. Type the bridge
   block. Refuse non-finite floats in the reader.
4. Dependency: `serde-saphyr = "=2.1.x"` (2.1.1 when it ships with the #264
   fix). One module owns all calls.
5. Tests: one refusal test per row of the table in 2.7 that asserts line and
   column. One golden-file test that compares converter output byte for byte.
   One test that PyYAML loads the golden file to equal values. One test that
   an empty file is refused. One scalar test for `yes`, `on`, `0755`, `1e3`,
   `.inf` in each field type.
6. Schema: generate with schemars, publish it, refer to it with the modeline,
   and add a `yaml.schemas` glob for `*.sim.yaml` to the workspace settings.
7. Upstream: report the quoted-scalar coercion and the cropped arrow column.

What would change this answer:

- The maintainer stops answering for several months, or a security issue
  stays open. Then move the one module to yaml_serde for reading and keep a
  local quoting check for writing, or go back to JSON.
- The owner requires that a quoted value never fills a number field, and
  upstream does not add an option. Then yaml_serde reads better, but its
  emitter needs a quoting layer (P11).
- ROS tools must read v3 files with YAML 1.2 rules, or a new reader such as
  rcl must read them. Then repeat the interop tests with that reader.

## 10. Sources

All web sources were read on 2026-11-05. Local sources are at commit
`bf50159` on `research/launch-corpus`.

Local:

- L1 `rust-toolchain.toml` line 2, `Cargo.toml` line 7
- L2 `Cargo.lock`, `crates/rosm-workspace/Cargo.toml` line 14
- L3 `crates/rosm-runtime/src/reset.rs` lines 79–122, and `docs/development/reset.md`

Source clones (read only, never run):

- S1 serde-saphyr, https://github.com/bourumir-wyngs/serde-saphyr, commit `ef4862b` (2026-11-04). Tag 2.1.0 is `38f4202`
- S2 granit-parser, https://github.com/bourumir-wyngs/granit-parser, commit `f8d30ef` (2026-11-01)
- S3 yaml-language-server, https://github.com/redhat-developer/yaml-language-server, commit `6cc5ba9` (2026-11-04)

Web:

- W1 GitHub API `repos/bourumir-wyngs/serde-saphyr` and `.../security-advisories`
- W2 GitHub API `users/bourumir-wyngs`
- W3 crates.io API `https://crates.io/api/v1/crates/<name>` and `.../owners`, `.../reverse_dependencies`
- W4 https://github.com/bourumir-wyngs/serde-saphyr/issues/264
- W5 GitHub API `repos/bourumir-wyngs/serde-saphyr/issues?state=all`
- W6 RustSec advisory-db, `https://github.com/rustsec/advisory-db/tree/main/crates/<name>`: RUSTSEC-2025-0068, RUSTSEC-2024-0449, RUSTSEC-2024-0320
- W7 https://raw.githubusercontent.com/Ethiraric/yaml-rust2/master/README.md
- W8 https://github.com/saphyr-rs/saphyr/issues/102
- W9 `gh run list -R bourumir-wyngs/granit-parser` and `-R bourumir-wyngs/serde-saphyr`
- W10 https://github.com/yaml/yaml-test-suite, branch `data-2022-01-17`
- W11 GitHub API `repos/google/oss-fuzz/contents/projects/<name>` (404 for both)
- W12 YAML 1.2.2 specification, section 10.3.2: https://yaml.org/spec/1.2.2/
- W13 https://raw.githubusercontent.com/ros2/rcl/jazzy/rcl_yaml_param_parser/src/parse.c
- W14 https://raw.githubusercontent.com/gazebosim/ros_gz/jazzy/ros_gz_bridge/src/bridge_config.cpp
- W15 https://raw.githubusercontent.com/ros2/launch/jazzy/launch_yaml/launch_yaml/parser.py
- W15b https://raw.githubusercontent.com/ros2/launch/jazzy/launch_yaml/launch_yaml/entity.py
- W16 https://pyyaml.org/wiki/PyYAML
- W17 YAML 1.1 types: https://yaml.org/type/bool.html, https://yaml.org/type/int.html, https://yaml.org/type/float.html, https://yaml.org/type/timestamp.html
- W18 https://github.com/ros2/rcl/issues/563
- W19 https://github.com/ros2/rclcpp/issues/1983
- W20 https://github.com/ros2/rcl/pull/999
- W21 https://raw.githubusercontent.com/yaml/yaml-serde/main/README.md
- W21b GitHub API `repos/yaml/libyaml-rs/readme`
- W22 https://github.com/dtolnay/serde-yaml
- W23 https://raw.githubusercontent.com/cafkafk/serde-norway/main/README.md
- W24 https://raw.githubusercontent.com/acatton/serde-yaml-ng/master/README.md
- W25 https://raw.githubusercontent.com/saphyr-rs/saphyr/master/README.md
- W26 https://raw.githubusercontent.com/simonask/libyaml-safer/main/README.md
- W27 GitHub API `repos/redhat-developer/vscode-yaml/releases/latest` and its `package.json`
- W28 https://raw.githubusercontent.com/kubernetes-sigs/yaml/master/README.md
- W29 https://raw.githubusercontent.com/kubernetes/website/main/content/en/docs/reference/using-api/api-concepts.md
- W30 https://raw.githubusercontent.com/kubernetes/enhancements/master/keps/sig-api-machinery/2885-server-side-unknown-field-validation/README.md
- W31 https://raw.githubusercontent.com/kubernetes/enhancements/master/keps/sig-cli/5295-kyaml/README.md
- W32 https://raw.githubusercontent.com/compose-spec/compose-spec/main/spec.md
- W32b https://raw.githubusercontent.com/compose-spec/compose-spec/main/schema/compose-spec.json
- W33 https://raw.githubusercontent.com/compose-spec/compose-spec/main/11-extension.md
- W34 https://github.blog/changelog/2025-09-18-actions-yaml-anchors-and-non-public-workflow-templates/
- W35 https://github.com/moveit/moveit2/issues/2738
- W36 https://raw.githubusercontent.com/gazebosim/ros_gz/ros2/ros_gz_bridge/README.md
- W37 https://hitchdev.com/strictyaml/why/implicit-typing-removed/

## Appendix A. Prototype outputs

The prototype is in the session scratchpad, `yaml-proto/` (source kept,
`target/` deleted). Outputs below are copied byte for byte from its `out/`
folder, except where a note says otherwise.

### A.0 Hand translations

`data/obstacles.sim.yaml`:

```yaml
# yaml-language-server: $schema=../schema/simulation-v2.schema.json
# Hand translation of examples/fsm-demo/sim/obstacles.json.
version: 2
world: worlds/obstacles.sdf
scope_topics: [/cmd_vel, /scan, /clock, /odom, /tf, /tf_static,
  /joint_states, /imu, /robot_description, /rosout, /parameter_events]
record_topics: [/scan, /cmd_vel]
models:
  - name: turtlebot3_burger
    source: model://turtlebot3_burger
    pose: {position: [0.0, 0.0, 0.01], orientation: [0.0, 0.0, 0.0, 1.0]}
helpers:
  - name: rsp
    node: /robot_state_publisher
    argv: [ros2, run, robot_state_publisher, robot_state_publisher, turtlebot3_burger.urdf]
bridge:
  version: 1
  mappings:
    - {id: clock, kind: clock, gz_topic: /world/obstacles/clock, ros_topic: /clock,
       qos: {reliability: best_effort, depth: 4}}
    - id: scan
      kind: laser_scan
      gz_topic: /scan
      ros_topic: /scan
      frame_id: base_scan
      qos: {reliability: best_effort, depth: 4}
      bulk: {buffers: 3, max_bytes: 4096}
    - {id: imu, kind: imu, gz_topic: /imu, ros_topic: /imu, frame_id: imu_link,
       qos: {reliability: best_effort, depth: 16}}
    - {id: odom, kind: odometry, gz_topic: /odom, ros_topic: /odom,
       frame_id: odom, child_frame_id: base_footprint,
       qos: {reliability: best_effort, depth: 16}}
    - {id: tf, kind: tf, gz_topic: /tf, ros_topic: /tf, qos: {reliability: reliable, depth: 16}}
    - {id: joints, kind: joint_state, gz_topic: /joint_states, ros_topic: /joint_states,
       qos: {reliability: best_effort, depth: 64}}
    - {id: cmd_vel, kind: twist, gz_topic: /cmd_vel, ros_topic: /cmd_vel, frame_id: body,
       qos: {reliability: reliable, depth: 16}}
```

`data/simple_circuit.sim.yaml`:

```yaml
# yaml-language-server: $schema=../schema/simulation-v2.schema.json
# Hand translation of examples/e2e-pilot/simple_circuit.json.
version: 2
world: ws/.rosm/install/share/f1_assets/worlds/simple_circuit.world
initial_state:
  - name: simple_circuit
    position: [0.0, 0.0, 0.0]
    orientation: [0.0, 0.0, 0.0, 1.0]
scope_topics:
  - /f1/cmd_vel
record_topics:
  - /f1/camera/image_raw/compressed
  - /f1/cmd_vel
  - /f1/odom
resource_paths:
  - ws/.rosm/install/share/f1_assets/models
models:
  - name: f1
    source: ws/.rosm/install/share/f1_assets/models/f1/f1.urdf
    pose:
      position: [53.5, -9.0, 0.1]
      orientation: [0.0, 0.0, -0.7071080798594735, 0.7071054825112363]
helpers:
  - name: rsp
    node: /robot_state_publisher
    argv: [ros2, run, robot_state_publisher, robot_state_publisher,
      ws/.rosm/install/share/f1_assets/models/f1/f1.urdf]
  - name: compressed
    node: /image_republisher
    argv:
      - ros2
      - run
      - image_transport
      - republish
      - --ros-args
      - -p
      - in_transport:=raw
      - -p
      - out_transport:=compressed
      - -p
      - out.compressed.jpeg_quality:=50
      - -p
      - qos_overrides./f1/camera/image_raw.subscription.reliability:=reliable
      - -r
      - in:=/f1/camera/image_raw
      - -r
      - out/compressed:=/f1/camera/image_raw/compressed
bridge:
  version: 1
  mappings:
    - id: clock
      kind: clock
      gz_topic: /world/default/clock
      ros_topic: /clock
      qos: {reliability: best_effort, depth: 4}
    - id: camera
      kind: image
      gz_topic: /f1/camera/image_raw
      ros_topic: /f1/camera/image_raw
      frame_id: camera_link
      bulk: {buffers: 8, max_bytes: 921600}
      qos: {reliability: reliable, depth: 16}
    - id: cmd_vel
      kind: twist
      gz_topic: /f1/cmd_vel
      ros_topic: /f1/cmd_vel
      frame_id: body
      qos: {reliability: reliable, depth: 16}
    - id: odom
      kind: odometry
      gz_topic: /f1/odom
      ros_topic: /f1/odom
      frame_id: odom
      child_frame_id: chassis_link
      qos: {reliability: best_effort, depth: 16}
```

### A.1 Parse cases (P1)

Command: `yaml-proto parse`. Strict options unless the label says otherwise.

```text
### obstacles: YAML (with schema comment line) == JSON as typed value: true

### simple_circuit: YAML (with schema comment line) == JSON as typed value: true

### unknown top-level field
ERR (0 ms):
error: line 5 column 1: unknown field `wrold_name`, expected one of version, world, world_name, initial_state, scope_topics, record_topics, harmonic_prefix, resource_paths, models, helpers, bridge
 --> <input>:5:1
  |
3 | scope_topics: [/a]
4 | record_topics: []
5 | wrold_name: x
  | ^ unknown field `wrold_name`, expected one of version, world, world_name, initial_state, scope_topics, record_topics, harmonic_prefix, resource_paths, models, helpers, bridge

### unknown nested field (bridge mapping)
ERR (0 ms):
error: line 12 column 7: unknown field `frmae_id`, expected one of id, kind, gz_topic, ros_topic, frame_id, child_frame_id, bulk, qos
  --> <input>:12:7
   |
10 |       gz_topic: /c
11 |       ros_topic: /c
12 |       frmae_id: odom
   |       ^ unknown field `frmae_id`, expected one of id, kind, gz_topic, ros_topic, frame_id, child_frame_id, bulk, qos
13 |       qos: {reliability: reliable, depth: 4}
   |

### missing required field
ERR (0 ms):
error: line 3 column 1: missing field `scope_topics`
 --> <input>:3:1
  |
1 | version: 2
2 | world: w.sdf
3 | record_topics: []
  | ^ missing field `scope_topics`

### wrong type: depth as word
ERR (0 ms):
error: line 5 column 119: invalid u16
 --> <input>:5:66
  |
3 | …
4 | …
5 | …z_topic: /c, ros_topic: /c, qos: {reliability: reliable, depth: sixteen}}]}
  |                                                                  ^ invalid u16

### wrong type: quoted number into u16
OK (0 ms): Configuration { version: 2, world: "w.sdf", world_name: None, initial_state: None, scope_topics: ["/a"], record_topics: [], harmonic_prefix: None, resource_paths: [], models: [], helpers: [], bridge: Some(MappingSet { version: 1, mappings: [Mapping { id: "c", kind: Clock, gz_topic: "/c", ros_topic: "/c", frame_id: None, child_frame_id: None, bulk: None, qos: Qos { reliability: Reliable, depth: 16 } }] }) }

### wrong type: unknown enum variant
ERR (0 ms):
error: line 5 column 47: unknown variant `lidar`, expected one of clock, pose, imu, twist, odometry, tf, joint_state, laser_scan, image
 --> <input>:5:47
  |
3 | scope_topics: [/a]
4 | record_topics: []
5 | bridge: {version: 1, mappings: [{id: c, kind: lidar, gz_topic: /c, ros_topic: /c, qos: {reliability: reliable, …
  |                                               ^ unknown variant `lidar`, expected one of clock, pose, imu, twist, odometry, tf, joint_state, laser_scan, image

### wrong length: position with 2 values
ERR (0 ms):
error: line 8 column 12: invalid length 2, expected an array of length 3
 --> <input>:8:12
  |
6 |   - name: m
7 |     source: m.sdf
8 |     pose: {position: [1.0, 2.0], orientation: [0, 0, 0, 1]}
  |            ^ invalid length 2, expected an array of length 3

### integer literal into f64 (orientation [0, 0, 0, 1])
OK (0 ms): Configuration { version: 2, world: "w.sdf", world_name: None, initial_state: None, scope_topics: ["/a"], record_topics: [], harmonic_prefix: None, resource_paths: [], models: [Model { name: "m", source: "m.sdf", pose: Pose { position: [1.0, 2.0, 3.0], orientation: [0.0, 0.0, 0.0, 1.0] } }], helpers: [], bridge: None }

### version: 2.0 into u32
ERR (0 ms):
error: line 1 column 10: invalid u32
 --> <input>:1:10
  |
1 | version: 2.0
  |          ^ invalid u32
2 | world: w.sdf
3 | scope_topics: [/a]
  |

### duplicate top-level key
ERR (0 ms):
error: line 5 column 1: duplicate mapping key: world, set DuplicateKeyPolicy in Options if acceptable
 --> <input>:5:1
  |
3 | scope_topics: [/a]
4 | record_topics: []
5 | world: other.sdf
  | ^ duplicate mapping key: world, set DuplicateKeyPolicy in Options if acceptable

### duplicate nested key
ERR (0 ms):
error: line 7 column 5: duplicate mapping key: name, set DuplicateKeyPolicy in Options if acceptable
 --> <input>:7:5
  |
5 | models:
6 |   - name: m
7 |     name: n
  |     ^ duplicate mapping key: name, set DuplicateKeyPolicy in Options if acceptable
8 |     source: m.sdf
9 |     pose: {position: [1.0, 2.0, 3.0], orientation: [0.0, 0.0, 0.0, 1.…
  |

### tab used for indentation
ERR (0 ms):
error: line 4 column 2: tabs disallowed within this context (block indentation)
 --> <input>:4:2
  |
2 | world: w.sdf
3 | scope_topics:
4 |     - /a
  |     ^ tabs disallowed within this context (block indentation)
5 | record_topics: []
  |

### tab after colon (separator, legal)
OK (0 ms): Configuration { version: 2, world: "w.sdf", world_name: None, initial_state: None, scope_topics: ["/a"], record_topics: [], harmonic_prefix: None, resource_paths: [], models: [], helpers: [], bridge: None }

### bad indent: sibling key indented by one
ERR (0 ms):
error: line 3 column 14: mapping values are not allowed in this context
 --> <input>:3:14
  |
1 | version: 2
2 | world: w.sdf
3 |  scope_topics: [/a]
  |              ^ mapping values are not allowed in this context
4 | record_topics: []
  |

### bad indent: sequence item dedented
ERR (0 ms):
error: line 5 column 2: while parsing a block mapping, did not find expected key
 --> <input>:5:2
  |
3 | scope_topics:
4 |   - /a
5 |  - /b
  |  ^ while parsing a block mapping, did not find expected key
6 | record_topics: []
  |

### !!python/object tag on a string field (strict)
ERR (0 ms):
error: line 2 column 40: unsupported tag `!!python/object/apply:os.system`
 --> <input>:2:40
  |
1 | version: 2
2 | world: !!python/object/apply:os.system ["echo hi"]
  |                                        ^ unsupported tag `!!python/object/apply:os.system`
3 | scope_topics: [/a]
4 | record_topics: []
  |

### !!python/object tag on a string field (defaults)
ERR (0 ms):
error: line 2 column 40: expected string scalar
 --> <input>:2:40
  |
1 | version: 2
2 | world: !!python/object/apply:os.system ["echo hi"]
  |                                        ^ expected string scalar
3 | scope_topics: [/a]
4 | record_topics: []
  |

### !!python/name scalar tag on a string field (strict)
ERR (0 ms):
error: line 2 column 32: unsupported tag `!!python/name:os.system`
 --> <input>:2:32
  |
1 | version: 2
2 | world: !!python/name:os.system w.sdf
  |                                ^ unsupported tag `!!python/name:os.system`
3 | scope_topics: [/a]
4 | record_topics: []
  |

### !!python/name scalar tag on a string field (defaults)
OK (0 ms): Configuration { version: 2, world: "w.sdf", world_name: None, initial_state: None, scope_topics: ["/a"], record_topics: [], harmonic_prefix: None, resource_paths: [], models: [], helpers: [], bridge: None }

### local !custom tag (strict)
ERR (0 ms):
error: line 2 column 16: unsupported tag `!custom`
 --> <input>:2:16
  |
1 | version: 2
2 | world: !custom w.sdf
  |                ^ unsupported tag `!custom`
3 | scope_topics: [/a]
4 | record_topics: []
  |

### !!str tag on a string field (strict)
OK (0 ms): Configuration { version: 2, world: "w.sdf", world_name: None, initial_state: None, scope_topics: ["/a"], record_topics: [], harmonic_prefix: None, resource_paths: [], models: [], helpers: [], bridge: None }

### anchor + alias reuse of a pose (strict)
OK (0 ms): Configuration { version: 2, world: "w.sdf", world_name: None, initial_state: None, scope_topics: ["/a"], record_topics: [], harmonic_prefix: None, resource_paths: [], models: [Model { name: "a", source: "a.sdf", pose: Pose { position: [1.0, 2.0, 3.0], orientation: [0.0, 0.0, 0.0, 1.0] } }, Model { name: "b", source: "b.sdf", pose: Pose { position: [1.0, 2.0, 3.0], orientation: [0.0, 0.0, 0.0, 1.0] } }], helpers: [], bridge: None }

### merge key << (strict)
OK (0 ms): Configuration { version: 2, world: "w.sdf", world_name: None, initial_state: None, scope_topics: ["/a"], record_topics: [], harmonic_prefix: None, resource_paths: [], models: [Model { name: "a", source: "a.sdf", pose: Pose { position: [1.0, 2.0, 3.0], orientation: [0.0, 0.0, 0.0, 1.0] } }, Model { name: "b", source: "a.sdf", pose: Pose { position: [1.0, 2.0, 3.0], orientation: [0.0, 0.0, 0.0, 1.0] } }], helpers: [], bridge: None }

### merge key << with MergeKeyPolicy::Error
ERR (0 ms):
error: line 7 column 5: YAML merge keys are not allowed by configured policy
 --> <input>:7:5
  |
5 | models:
6 |   - &m {name: a, source: a.sdf, pose: {position: [1.0, 2.0, 3.0], ori…
7 |   - <<: *m
  |     ^ YAML merge keys are not allowed by configured policy
8 |     name: b
  |

### two documents into from_str
ERR (0 ms):
error: line 6 column 1: multiple YAML documents detected; use from_str_multiple or from_str_multiple_with_options
 --> <input>:6:1
  |
4 | record_topics: []
5 | ---
6 | version: 2
  | ^ multiple YAML documents detected; use from_str_multiple or from_str_multiple_with_options
7 | world: w.sdf
8 | scope_topics: [/a]
  |

### inline $schema key instead of the comment
ERR (0 ms):
error: line 1 column 1: unknown field `$schema`, expected one of version, world, world_name, initial_state, scope_topics, record_topics, harmonic_prefix, resource_paths, models, helpers, bridge
 --> <input>:1:1
  |
1 | $schema: x.json
  | ^ unknown field `$schema`, expected one of version, world, world_name, initial_state, scope_topics, record_topics, harmonic_prefix, resource_paths, models, helpers, bridge
2 | version: 2
3 | world: w.sdf
  |

### empty file
ERR (0 ms):
unexpected end of input at line 1, column 1

### comment-only file
ERR (0 ms):
error: line 2 column 1: unexpected end of input
 --> <input>:1:40
  |
1 | # yaml-language-server: $schema=x.json
  |                                       ^ unexpected end of input

### CRLF line endings
OK (0 ms): Configuration { version: 2, world: "w.sdf", world_name: None, initial_state: None, scope_topics: ["/a"], record_topics: [], harmonic_prefix: None, resource_paths: [], models: [], helpers: [], bridge: None }

### UTF-8 BOM
OK (0 ms): Configuration { version: 2, world: "w.sdf", world_name: None, initial_state: None, scope_topics: ["/a"], record_topics: [], harmonic_prefix: None, resource_paths: [], models: [], helpers: [], bridge: None }

### JSON text is YAML (obstacles.json via serde-saphyr)
OK (0 ms): Configuration { version: 2, world: "worlds/obstacles.sdf", world_name: None, initial_state: None, scope_topics: ["/cmd_vel", "/scan", "/clock", "/odom", "/tf", "/tf_static", "/joint_states", "/imu", "/robot_description", "/rosout", "/parameter_events"], record_topics: ["/scan", "/cmd_vel"], harmonic_prefix: None, resource_paths: [], models: [Model { name: "turtlebot3_burger", source: "model://turtlebot3_burger", pose: Pose { position: [0.0, 0.0, 0.01], orientation: [0.0, 0.0, 0.0, 1.0] } }], helpers: [Helper { name: "rsp", node: Some("/robot_state_publisher"), argv: ["ros2", "run", "robot_state_publisher", "robot_state_publisher", "turtlebot3_burger.urdf"] }], bridge: Some(MappingSet { version: 1, mappings: [Mapping { id: "clock", kind: Clock, gz_topic: "/world/obstacles/clock", ros_topic: "/clock", frame_id: None, child_frame_id: None, bulk: None, qos: Qos { reliability: BestEffort, depth: 4 } }, Mapping { id: "scan", kind: LaserScan, gz_topic: "/scan", ros_topic: "/scan", frame_id: Some("base_scan"), child_frame_id: None, bulk: Some(Bulk { buffers: 3, max_bytes: 4096 }), qos: Qos { reliability: BestEffort, depth: 4 } }, Mapping { id: "imu", kind: Imu, gz_topic: "/imu", ros_topic: "/imu", frame_id: Some("imu_link"), child_frame_id: None, bulk: None, qos: Qos { reliability: BestEffort, depth: 16 } }, Mapping { id: "odom", kind: Odometry, gz_topic: "/odom", ros_topic: "/odom", frame_id: Some("odom"), child_frame_id: Some("base_footprint"), bulk: None, qos: Qos { reliability: BestEffort, depth: 16 } }, Mapping { id: "tf", kind: Tf, gz_topic: "/tf", ros_topic: "/tf", frame_id: None, child_frame_id: None, bulk: None, qos: Qos { reliability: Reliable, depth: 16 } }, Mapping { id: "joints", kind: JointState, gz_topic: "/joint_states", ros_topic: "/joint_states", frame_id: None, child_frame_id: None, bulk: None, qos: Qos { reliability: BestEffort, depth: 64 } }, Mapping { id: "cmd_vel", kind: Twist, gz_topic: "/cmd_vel", ros_topic: "/cmd_vel", frame_id: Some("body"), child_frame_id: None, bulk: None, qos: Qos { reliability: Reliable, depth: 16 } }] }) }

### flatten + deny_unknown_fields, extra key
ERR (0 ms):
unknown field `c`

### flatten + strict_booleans, b: yes
ERR (0 ms):
error: line 2 column 1: invalid type: string "yes", expected a boolean
 --> <input>:2:1
  |
1 | a: 1
2 | b: yes
  | ^ invalid type: string "yes", expected a boolean

### untagged enum, v: on (strict)
OK (0 ms): HoldsUntagged { v: Text("on") }

### untagged enum, v: on (defaults)
OK (0 ms): HoldsUntagged { v: Flag(true) }

### untagged enum, v: 0755 (strict)
OK (0 ms): HoldsUntagged { v: Num(755.0) }

### alias bomb 9^9 into serde_json::Value (default budget)
ERR (64 ms):
error: line 6 column 14: budget breached: Nodes { nodes: 250001 }
 --> <input>:6:14
  |
4 | d: &d [*c,*c,*c,*c,*c,*c,*c,*c,*c]
5 | e: &e [*d,*d,*d,*d,*d,*d,*d,*d,*d]
6 | f: &f [*e,*e,*e,*e,*e,*e,*e,*e,*e]
  |              ^ the value is used here
7 | g: &g [*f,*f,*f,*f,*f,*f,*f,*f,*f]
8 | h: &h [*g,*g,*g,*g,*g,*g,*g,*g,*g]
  |
  | This value comes indirectly from the anchor at line 5 column 7:
  |
3 | c: &c [*b,*b,*b,*b,*b,*b,*b,*b,*b]
4 | d: &d [*c,*c,*c,*c,*c,*c,*c,*c,*c]
5 | e: &e [*d,*d,*d,*d,*d,*d,*d,*d,*d]
  |       ^ defined here
6 | f: &f [*e,*e,*e,*e,*e,*e,*e,*e,*e]
7 | g: &g [*f,*f,*f,*f,*f,*f,*f,*f,*f]
  |

note: line 1 column 32: the error occurred here
 --> <input>:1:32
  |
1 | a: &a ["lol","lol","lol","lol","lol","lol","lol","lol","lol"]
  |                                ^ the error occurred here
2 | b: &b [*a,*a,*a,*a,*a,*a,*a,*a,*a]
3 | c: &c [*b,*b,*b,*b,*b,*b,*b,*b,*b]
  |

### alias bomb inside scope_topics (typed)
ERR (0 ms):
error: line 4 column 1: unknown field `x`, expected one of version, world, world_name, initial_state, scope_topics, record_topics, harmonic_prefix, resource_paths, models, helpers, bridge
 --> <input>:4:1
  |
2 | world: w.sdf
3 | record_topics: []
4 | x: &x [a,a,a,a,a,a,a,a,a]
  | ^ unknown field `x`, expected one of version, world, world_name, initial_state, scope_topics, record_topics, harmonic_prefix, resource_paths, models, helpers, bridge

### wrong type: depth as word, crop_radius 300
ERR (0 ms):
error: line 5 column 119: invalid u16
 --> <input>:5:119
  |
3 | scope_topics: [/a]
4 | record_topics: []
5 | bridge: {version: 1, mappings: [{id: c, kind: clock, gz_topic: /c, ros_topic: /c, qos: {reliability: reliable, depth: sixteen}}]}
  |                                                                                                                       ^ invalid u16

### alias bomb in known fields (typed, 9^9 leaves)
ERR (0 ms):
error: line 6 column 26: expected string scalar
 --> <input>:6:26
  |
4 | resource_paths: &a [x,x,x,x,x,x,x,x,x]
5 | helpers:
6 |   - {name: h0, argv: &b [*a,*a,*a,*a,*a,*a,*a,*a,*a]}
  |                          ^ the value is used here
7 |   - {name: h1, argv: &c [*b,*b,*b,*b,*b,*b,*b,*b,*b]}
8 |   - {name: h2, argv: &d [*c,*c,*c,*c,*c,*c,*c,*c,*c]}
  |
  | This value comes indirectly from the anchor at line 4 column 20:
  |
2 | world: w.sdf
3 | record_topics: []
4 | resource_paths: &a [x,x,x,x,x,x,x,x,x]
  |                    ^ defined here
5 | helpers:
6 |   - {name: h0, argv: &b [*a,*a,*a,*a,*a,*a,*a,*a,*a]}
  |


### 200 nested flow sequences into Value
ERR (0 ms):
error: line 1 column 67: budget breached: Depth { depth: 65 }
 --> <input>:1:66
  |
1 | … [[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[…
  |                                                                  ^ budget breached: Depth { depth: 65 }

```

### A.2 Scalar probe (P2)

Command: `yaml-proto scalars`. Each cell reads `<field>: <token>` into a struct with optional `String`, `bool`, `f64` and `u32` fields.

#### scalar probe, options = strict

| token | String field s | bool field b | f64 field f | u32 field i |
|---|---|---|---|---|
| `on` | Some("on") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `yes` | Some("yes") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `NO` | Some("NO") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `y` | Some("y") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `Off` | Some("Off") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `true` | Some("true") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `True` | Some("True") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `TRUE` | Some("TRUE") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `tRUE` | Some("tRUE") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `0755` | Some("0755") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | Some(755.0) | ERR error: line 1 column 4: invalid u32 |
| `0o755` | Some("0o755") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | Some(493) |
| `0x1F` | Some("0x1F") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | Some(31) |
| `1_000` | Some("1_000") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | Some(1000) |
| `1e3` | Some("1e3") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | Some(1000.0) | ERR error: line 1 column 4: invalid u32 |
| `1.0e+3` | Some("1.0e+3") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | Some(1000.0) | ERR error: line 1 column 4: invalid u32 |
| `.inf` | Some(".inf") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | Some(inf) | ERR error: line 1 column 4: invalid u32 |
| `-.inf` | Some("-.inf") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | Some(-inf) | ERR error: line 1 column 4: invalid u32 |
| `.nan` | Some(".nan") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | Some(NaN) | ERR error: line 1 column 4: invalid u32 |
| `.NaN` | Some(".NaN") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | Some(NaN) | ERR error: line 1 column 4: invalid u32 |
| `~` | None | None | None | None |
| `null` | None | None | None | None |
| `` | None | None | None | None |
| `12:30` | Some("12:30") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `1:20:30` | Some("1:20:30") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `2001-12-14` | Some("2001-12-14") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `'yes'` | Some("yes") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `"0755"` | Some("0755") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | Some(755.0) | ERR error: line 1 column 4: invalid u32 |
| `"true"` | Some("true") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `"16"` | Some("16") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | Some(16.0) | Some(16) |
| `'1.5'` | Some("1.5") | ERR error: line 1 column 4: invalid boolean (strict mode expects true/false) | Some(1.5) | ERR error: line 1 column 4: invalid u32 |
| `!!str yes` | Some("yes") | ERR error: line 1 column 10: invalid boolean | ERR error: line 1 column 10: invalid floating point | ERR error: line 1 column 10: invalid u32 |
| `!!str 16` | Some("16") | ERR error: line 1 column 10: invalid boolean | ERR error: line 1 column 10: invalid floating point | ERR error: line 1 column 10: invalid u32 |
| `!!int 16` | ERR error: line 1 column 10: cannot deserialize tagged scalar into string | ERR error: line 1 column 10: invalid boolean | ERR error: line 1 column 10: invalid floating point | Some(16) |
| `!!float 16` | ERR error: line 1 column 12: cannot deserialize tagged scalar into string | ERR error: line 1 column 12: invalid boolean | Some(16.0) | ERR error: line 1 column 12: invalid u32 |

#### scalar probe, options = defaults

| token | String field s | bool field b | f64 field f | u32 field i |
|---|---|---|---|---|
| `on` | Some("on") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `yes` | Some("yes") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `NO` | Some("NO") | Some(false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `y` | Some("y") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `Off` | Some("Off") | Some(false) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `true` | Some("true") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `True` | Some("True") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `TRUE` | Some("TRUE") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `tRUE` | Some("tRUE") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `0755` | Some("0755") | ERR error: line 1 column 4: invalid boolean | Some(755.0) | ERR error: line 1 column 4: invalid u32 |
| `0o755` | Some("0o755") | ERR error: line 1 column 4: invalid boolean | ERR error: line 1 column 4: invalid floating point | Some(493) |
| `0x1F` | Some("0x1F") | ERR error: line 1 column 4: invalid boolean | ERR error: line 1 column 4: invalid floating point | Some(31) |
| `1_000` | Some("1_000") | ERR error: line 1 column 4: invalid boolean | ERR error: line 1 column 4: invalid floating point | Some(1000) |
| `1e3` | Some("1e3") | ERR error: line 1 column 4: invalid boolean | Some(1000.0) | ERR error: line 1 column 4: invalid u32 |
| `1.0e+3` | Some("1.0e+3") | ERR error: line 1 column 4: invalid boolean | Some(1000.0) | ERR error: line 1 column 4: invalid u32 |
| `.inf` | Some(".inf") | ERR error: line 1 column 4: invalid boolean | Some(inf) | ERR error: line 1 column 4: invalid u32 |
| `-.inf` | Some("-.inf") | ERR error: line 1 column 4: invalid boolean | Some(-inf) | ERR error: line 1 column 4: invalid u32 |
| `.nan` | Some(".nan") | ERR error: line 1 column 4: invalid boolean | Some(NaN) | ERR error: line 1 column 4: invalid u32 |
| `.NaN` | Some(".NaN") | ERR error: line 1 column 4: invalid boolean | Some(NaN) | ERR error: line 1 column 4: invalid u32 |
| `~` | None | None | None | None |
| `null` | None | None | None | None |
| `` | None | None | None | None |
| `12:30` | Some("12:30") | ERR error: line 1 column 4: invalid boolean | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `1:20:30` | Some("1:20:30") | ERR error: line 1 column 4: invalid boolean | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `2001-12-14` | Some("2001-12-14") | ERR error: line 1 column 4: invalid boolean | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `'yes'` | Some("yes") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `"0755"` | Some("0755") | ERR error: line 1 column 4: invalid boolean | Some(755.0) | ERR error: line 1 column 4: invalid u32 |
| `"true"` | Some("true") | Some(true) | ERR error: line 1 column 4: invalid floating point | ERR error: line 1 column 4: invalid u32 |
| `"16"` | Some("16") | ERR error: line 1 column 4: invalid boolean | Some(16.0) | Some(16) |
| `'1.5'` | Some("1.5") | ERR error: line 1 column 4: invalid boolean | Some(1.5) | ERR error: line 1 column 4: invalid u32 |
| `!!str yes` | Some("yes") | ERR error: line 1 column 10: invalid boolean | ERR error: line 1 column 10: invalid floating point | ERR error: line 1 column 10: invalid u32 |
| `!!str 16` | Some("16") | ERR error: line 1 column 10: invalid boolean | ERR error: line 1 column 10: invalid floating point | ERR error: line 1 column 10: invalid u32 |
| `!!int 16` | ERR error: line 1 column 10: cannot deserialize tagged scalar into string | ERR error: line 1 column 10: invalid boolean | ERR error: line 1 column 10: invalid floating point | Some(16) |
| `!!float 16` | ERR error: line 1 column 12: cannot deserialize tagged scalar into string | ERR error: line 1 column 12: invalid boolean | Some(16.0) | ERR error: line 1 column 12: invalid u32 |


### A.3 Emit (P3)

Command: `yaml-proto emit`, then `shasum` after a second process run.

```text
obstacles: 1000 emits identical, read back equal
simple_circuit: 1000 emits identical, read back equal
risky strings read back by serde-saphyr strict: true
FlowSeq and nesting sample:
name: f1
pose:
  position: [53.5, -9.0, 0.1]
  orientation: [0.0, 0.0, -0.7071080798594735, 0.7071054825112363]
nested:
- - 1
  - 2
- []
maps:
- a: 1
- {}
```

SHA-1 after the first and second process runs (identical):

```text
cbc08f582dfb8f741553d914baee686868e09dfe  out/obstacles.emitted.yaml
822f750398b3d72ddc67d9e682dbeb571662f2a2  out/risky.emitted.yaml
3e6b7c34ed9b20981915c2326f576f79d9803a06  out/risky.yaml12.emitted.yaml
63cf9b368a34a8336343db85b6d790062e7c416e  out/simple_circuit.emitted.yaml
```

Emitted `simple_circuit` (defaults):

```yaml
version: 2
world: ws/.rosm/install/share/f1_assets/worlds/simple_circuit.world
initial_state:
- name: simple_circuit
  position:
  - 0.0
  - 0.0
  - 0.0
  orientation:
  - 0.0
  - 0.0
  - 0.0
  - 1.0
scope_topics:
- /f1/cmd_vel
record_topics:
- /f1/camera/image_raw/compressed
- /f1/cmd_vel
- /f1/odom
resource_paths:
- ws/.rosm/install/share/f1_assets/models
models:
- name: f1
  source: ws/.rosm/install/share/f1_assets/models/f1/f1.urdf
  pose:
    position:
    - 53.5
    - -9.0
    - 0.1
    orientation:
    - 0.0
    - 0.0
    - -0.7071080798594735
    - 0.7071054825112363
helpers:
- name: rsp
  node: /robot_state_publisher
  argv:
  - ros2
  - run
  - robot_state_publisher
  - robot_state_publisher
  - ws/.rosm/install/share/f1_assets/models/f1/f1.urdf
- name: compressed
  node: /image_republisher
  argv:
  - ros2
  - run
  - image_transport
  - republish
  - --ros-args
  - -p
  - in_transport:=raw
  - -p
  - out_transport:=compressed
  - -p
  - out.compressed.jpeg_quality:=50
  - -p
  - qos_overrides./f1/camera/image_raw.subscription.reliability:=reliable
  - -r
  - in:=/f1/camera/image_raw
  - -r
  - out/compressed:=/f1/camera/image_raw/compressed
bridge:
  version: 1
  mappings:
  - id: clock
    kind: clock
    gz_topic: /world/default/clock
    ros_topic: /clock
    qos:
      reliability: best_effort
      depth: 4
  - id: camera
    kind: image
    gz_topic: /f1/camera/image_raw
    ros_topic: /f1/camera/image_raw
    frame_id: camera_link
    bulk:
      buffers: 8
      max_bytes: 921600
    qos:
      reliability: reliable
      depth: 16
  - id: cmd_vel
    kind: twist
    gz_topic: /f1/cmd_vel
    ros_topic: /f1/cmd_vel
    frame_id: body
    qos:
      reliability: reliable
      depth: 16
  - id: odom
    kind: odometry
    gz_topic: /f1/odom
    ros_topic: /f1/odom
    frame_id: odom
    child_frame_id: chassis_link
    qos:
      reliability: best_effort
      depth: 16
```

Emitted risky strings (defaults):

```yaml
name: risky
argv:
- "on"
- "yes"
- "NO"
- "y"
- "n"
- "off"
- "true"
- "False"
- "null"
- "~"
- ""
- "1.0"
- "0755"
- "0o17"
- "0x1F"
- "1_000"
- "1e3"
- "+1"
- ".5"
- "1."
- ".inf"
- "-.inf"
- ".NaN"
- "12:30"
- "1:20:30"
- "2001-12-14"
- '-'
- "- x"
- "#c"
- "a #c"
- "a: b"
- a:b
- "' q"
- "@x"
- "`x"
- "%x"
- "!x"
- "*x"
- "&x"
- "|"
- "> x"
- "? x"
- "<<"
- "="
- " lead"
- "trail "
- |-
  multi
  line
- "tab\tx"
- ñandú
- in:=/f1/camera
- --ros-args
- model://m
- "[x]"
- "{x}"
- x,y
```

Difference with `yaml_12: true, no_lang_directive: true` (`diff default yaml_12`):

```text
3,8c3,8
< - "on"
< - "yes"
< - "NO"
< - "y"
< - "n"
< - "off"
---
> - on
> - yes
> - NO
> - y
> - n
> - off
26,28c26,28
< - "12:30"
< - "1:20:30"
< - "2001-12-14"
---
> - 12:30
> - 1:20:30
> - 2001-12-14
45,46c45,46
< - "<<"
< - "="
---
> - <<
> - =
```

### A.4 f64 round trip (P4)

Command: `yaml-proto floats`.

```text
f64 round trip: 200000 values, 0 differ bitwise
first 16 emitted lines:
- 0.1
- -0.0
- 1.0e-7
- 1.0e+21
- 1.0e+22
- 5.0e-324
- 1.7976931348623157e+308
- 2.2250738585072014e-308
- 1.2345678901234568e+17
- -0.7071080798594735
- 0.7071054825112363
- 53.5
- 1.0
- 100.0
- 1.0e+16
- 0.30000000000000004
```

### A.5 PyYAML (P5)

Command: `~/ros2-fsm-demo/.pixi/envs/default/bin/python -I pyyaml_check.py out`. The script compares `yaml.load` with each loader to the JSON that serde_json wrote from the same Rust value.

```text
PyYAML 6.0.3 libyaml True
obstacles SafeLoader: equal=True []
obstacles CSafeLoader: equal=True []
simple_circuit SafeLoader: equal=True []
simple_circuit CSafeLoader: equal=True []
risky SafeLoader: equal=True []
risky CSafeLoader: equal=True []
risky yaml_12 output under PyYAML: ERROR ConstructorError could not determine a constructor for the tag 'tag:yaml.org,2002:merge'   in "yaml-proto/out/risky.yaml12.emitted.yaml", line 45, column 3
(after quoting the << and = lines by hand)
risky yaml_12 output under PyYAML, changed values: [('on', True), ('yes', True), ('NO', False), ('off', False), ('12:30', 750), ('1:20:30', 4830), ('2001-12-14', datetime.date(2001, 12, 14))]
floats: 200000 values, 0 differ under PyYAML; first: []
pyyaml           'on' -> True
pyyaml          'yes' -> True
pyyaml           'NO' -> False
pyyaml            'y' -> 'y'
pyyaml          'Off' -> False
pyyaml         '0755' -> 493
pyyaml        '0o755' -> '0o755'
pyyaml          '1e3' -> '1e3'
pyyaml       '1.0e+3' -> 1000.0
pyyaml        '1_000' -> 1000
pyyaml         '.inf' -> inf
pyyaml            '~' -> None
pyyaml        '12:30' -> 750
pyyaml      '1:20:30' -> 4830
pyyaml   '2001-12-14' -> datetime.date(2001, 12, 14)
pyyaml         'tRUE' -> 'tRUE'
pyyaml        "'yes'" -> 'yes'
```

### A.6 Schema (P6)

Command: `yaml-proto schema`. Each line is cut at 300 characters. The YAML is read untyped into `serde_json::Value` and validated with jsonschema 0.60.2.

```text
$schema = "https://json-schema.org/draft/2020-12/schema"
draft07 $schema = "http://json-schema.org/draft-07/schema#"
data/obstacles.sim.yaml None: valid
data/simple_circuit.sim.yaml None: valid
data/obstacles.sim.yaml Some("world: worlds/obstacles.sdf\nwrold_name: x"): Additional properties are not allowed ('wrold_name' was unexpected) at 
data/obstacles.sim.yaml Some("depth: 70000"): {"mappings":[{"gz_topic":"/world/obstacles/clock","id":"clock","kind":"clock","qos":{"depth":4,"reliability":"best_effort"},"ros_topic":"/clock"},{"bulk":{"buffers":3,"max_bytes":4096},"frame_id":"base_scan","gz_topic":"/scan","id":"scan","kind":"laser_s
data/obstacles.sim.yaml Some("kind: lidar"): {"mappings":[{"gz_topic":"/world/obstacles/clock","id":"clock","kind":"clock","qos":{"depth":4,"reliability":"best_effort"},"ros_topic":"/clock"},{"bulk":{"buffers":3,"max_bytes":4096},"frame_id":"base_scan","gz_topic":"/scan","id":"scan","kind":"laser_sc
data/obstacles.sim.yaml Some("depth: \"64\""): {"mappings":[{"gz_topic":"/world/obstacles/clock","id":"clock","kind":"clock","qos":{"depth":4,"reliability":"best_effort"},"ros_topic":"/clock"},{"bulk":{"buffers":3,"max_bytes":4096},"frame_id":"base_scan","gz_topic":"/scan","id":"scan","kind":"laser_
data/obstacles.sim.yaml Some("version: 2\n$schema: ../schema/simulation-v2.schema.json"): Additional properties are not allowed ('$schema' was unexpected) at 
```

### A.7 rcl_yaml_param_parser 9.2.11 (P7)

A C program links `librcl_yaml_param_parser` from `~/ros2-fsm-demo/.pixi/envs/default`, calls `rcl_parse_yaml_file`, and prints the type of each parameter. Input:

```yaml
probe:
  ros__parameters:
    p_on: on
    p_yes: yes
    p_NO: NO
    p_y: y
    p_Off: Off
    p_true: true
    p_tRUE: tRUE
    p_0755: 0755
    p_0o755: 0o755
    p_0x1F: 0x1F
    p_1e3: 1e3
    p_1_0e3: 1.0e+3
    p_1_000: 1_000
    p_inf: .inf
    p_1230: 12:30
    p_qyes: 'yes'
    p_q16: "16"
```

Output:

| parameter | rcl type | value |
|---|---|---|
| p_on | bool | true |
| p_yes | bool | true |
| p_NO | bool | false |
| p_y | bool | true |
| p_Off | bool | false |
| p_true | bool | true |
| p_tRUE | string | tRUE |
| p_0755 | integer | 493 |
| p_0o755 | string | 0o755 |
| p_0x1F | integer | 31 |
| p_1e3 | double | 1000 |
| p_1_0e3 | double | 1000 |
| p_1_000 | string | 1_000 |
| p_inf | double | inf |
| p_1230 | string | 12:30 |
| p_qyes | string | yes |
| p_q16 | string | 16 |

### A.8 yaml-cpp 0.8.0 (P8)

A C++ program links `libyaml-cpp` from the same environment. Token probe with `YAML::Load("k: <token>")["k"]`:

| token | as<bool> | as<double> | as<int> | as<std::string> | Tag |
|---|---|---|---|---|---|
| `on` | true | ERR | ERR | on | ? |
| `yes` | true | ERR | ERR | yes | ? |
| `NO` | false | ERR | ERR | NO | ? |
| `y` | true | ERR | ERR | y | ? |
| `Off` | false | ERR | ERR | Off | ? |
| `tRUE` | ERR | ERR | ERR | tRUE | ? |
| `0755` | ERR | 755 | 493 | 0755 | ? |
| `0o755` | ERR | ERR | ERR | 0o755 | ? |
| `0x1F` | ERR | 31 | 31 | 0x1F | ? |
| `1e3` | ERR | 1000 | ERR | 1e3 | ? |
| `1.0e+3` | ERR | 1000 | ERR | 1.0e+3 | ? |
| `1_000` | ERR | ERR | ERR | 1_000 | ? |
| `.inf` | ERR | inf | ERR | .inf | ? |
| `.NaN` | ERR | nan | ERR | .NaN | ? |
| `~` | ERR | ERR | ERR | (null) |  |
| `12:30` | ERR | ERR | ERR | 12:30 | ? |
| `'yes'` | true | ERR | ERR | yes | ! |
| `"16"` | ERR | 16 | 16 | 16 | ! |

Emitted files:

```text
yaml-cpp 0.8.0 as<double>: 200000 floats, 97 conversion errors, 0 differ bitwise among the rest
error magnitudes: all subnormal = True examples ['ERR 5.0e-324', 'ERR 1.416034466407118e-308', 'ERR -6.173129311275477e-309']
yaml-cpp risky scalar texts identical to the Rust strings: True
quaternion texts in yaml-cpp dump: ['-0.7071080798594735', '0.7071054825112363']
```

### A.9 yaml-test-suite harness (P10)

Command: `suite <yaml-test-suite data-2022-01-17>` with defaults, then with `strict`.

Defaults:

```text
cases 402 | error cases refused 93/94 | JSON-equal 278/279 | no-JSON cases parsed 2/29
  2JQS (no in.json): rejected: error: line 1 column 1: cannot deserialize null into string; use Option<String>
  4FJ6 (no in.json): rejected: error: line 3 column 3: expected string scalar
  565N: rejected valid YAML: error: line 1 column 21: !!binary scalar is not valid UTF-8 so cannot be stored into string. If you just use !!binary for documentation/annotation, set ignore_binary_tag_for_string in Options
  6BFJ (no in.json): rejected: error: line 3 column 6: expected string scalar
  6M2F (no in.json): rejected: error: line 3 column 1: cannot deserialize null into string; use Option<String>
  6PBE (no in.json): rejected: error: line 3 column 3: expected string scalar
  9C9N: accepted invalid YAML
  9MMW (no in.json): rejected: error: line 3 column 5: expected string scalar
  CFD4 (no in.json): rejected: error: line 1 column 5: cannot deserialize null into string; use Option<String>
  DFF7 (no in.json): rejected: error: line 5 column 1: cannot deserialize null into string; use Option<String>
  FH7J (no in.json): rejected: error: line 3 column 9: cannot deserialize null into string; use Option<String>
  FRK4 (no in.json): rejected: error: line 3 column 3: cannot deserialize null into string; use Option<String>
  KK5P (no in.json): rejected: error: line 2 column 5: expected string scalar
  LX3P (no in.json): rejected: error: line 1 column 1: expected string scalar
  M2N8/00 (no in.json): rejected: error: line 1 column 5: expected string scalar
  M2N8/01 (no in.json): rejected: error: line 1 column 3: expected string scalar
  M5DY (no in.json): rejected: error: line 1 column 3: expected string scalar
  NHX8 (no in.json): rejected: error: line 1 column 1: cannot deserialize null into string; use Option<String>
  NKF9 (no in.json): rejected: error: line 3 column 1: cannot deserialize null into string; use Option<String>
  PW8X (no in.json): rejected: error: line 4 column 5: cannot deserialize null into string; use Option<String>
  Q9WF (no in.json): rejected: error: line 1 column 1: expected string scalar
  RZP5 (no in.json): rejected: error: line 8 column 2: expected string scalar
  S3PD (no in.json): rejected: error: line 2 column 1: cannot deserialize null into string; use Option<String>
  SBG9 (no in.json): rejected: error: line 1 column 13: expected string scalar
  SM9W/01 (no in.json): rejected: error: line 1 column 1: cannot deserialize null into string; use Option<String>
  UKK6/00 (no in.json): rejected: error: line 1 column 3: cannot deserialize null into string; use Option<String>
  V9D5 (no in.json): rejected: error: line 2 column 5: expected string scalar
  X38W (no in.json): rejected: error: line 1 column 6: expected string scalar
  XW4D (no in.json): rejected: error: line 8 column 2: expected string scalar
```

Strict options (cases without `in.json` left out, they are the same 27 as above):

```text
cases 402 | error cases refused 93/94 | JSON-equal 263/279 | no-JSON cases parsed 2/29
  2XXW: rejected valid YAML: error: line 5 column 1: unsupported tag `!!set`
  565N: rejected valid YAML: error: line 1 column 21: !!binary scalar is not valid UTF-8 so cannot be stored into string. If you just use !!binary for documentation/annotation, set ignore_binary_tag_for_string in Options
  5TYM: rejected valid YAML: error: line 3 column 10: unsupported tag `!m!light`
  6CK3: rejected valid YAML: error: line 3 column 10: unsupported tag `!local`
  6WLZ: rejected valid YAML: error: line 3 column 6: unsupported tag `!foo`
  7FWL: rejected valid YAML: error: line 2 column 11: unsupported tag `!<!bar>`
  9C9N: accepted invalid YAML
  9WXW: rejected valid YAML: error: line 2 column 6: unsupported tag `!foo`
  C4HZ: rejected valid YAML: error: line 5 column 1: unsupported tag `!shape`
  CC74: rejected valid YAML: error: line 3 column 8: unsupported tag `!e!foo`
  CUP7: rejected valid YAML: error: line 1 column 26: unsupported tag `!local`
  J7PZ: rejected valid YAML: error: line 9 column 1: unsupported tag `!!omap`
  M5C3: rejected valid YAML: error: line 6 column 2: unsupported tag `!foo`
  P76L: rejected valid YAML: error: line 3 column 7: unsupported tag `!!int`
  UGM3: rejected valid YAML: error: line 2 column 1: unsupported tag `!<tag:clarkevans.com,2002:invoice>`
  Z67P: rejected valid YAML: error: line 4 column 2: unsupported tag `!foo`
  Z9M4: rejected valid YAML: error: line 3 column 10: unsupported tag `!e!foo`
```

### A.10 yaml_serde 0.10.7 (P11)

Command: `alt`, then PyYAML `safe_load` of the emitted block.

```text
unknown field: ERR unknown field `wrold_name`, expected one of `version`, `world`, `world_name`, `initial_state`, `scope_topics`, `record_topics`, `harmonic_prefix`, `resource_paths`, `models`, `helpers`, `bridge` at line 5 column 1
duplicate key: ERR duplicate field `world`
quoted "16" into u16: ERR bridge.mappings[0].qos.depth: invalid type: string "16", expected u16 at line 5 column 119
!!python/name tag: OK Configuration { version: 2, world: "w.sdf", world_name: None, initial_state: None, scope_topics: ["/a"], record_topics: [], harmonic_prefix: None, resource_paths: [], models: [], helpers: [], bridge: None }
b: on: ERR b: invalid type: string "on", expected a boolean at line 1 column 4
f: on: ERR f: invalid type: string "on", expected f64 at line 1 column 4
b: yes: ERR b: invalid type: string "yes", expected a boolean at line 1 column 4
f: yes: ERR f: invalid type: string "yes", expected f64 at line 1 column 4
b: True: OK Probe { s: None, b: Some(true), f: None, i: None }
f: True: ERR f: invalid type: boolean `true`, expected f64 at line 1 column 4
b: tRUE: ERR b: invalid type: string "tRUE", expected a boolean at line 1 column 4
f: tRUE: ERR f: invalid type: string "tRUE", expected f64 at line 1 column 4
b: 0755: ERR b: invalid type: string "0755", expected a boolean at line 1 column 4
f: 0755: OK Probe { s: None, b: None, f: Some(755.0), i: None }
b: 1e3: ERR b: invalid type: floating point `1000.0`, expected a boolean at line 1 column 4
f: 1e3: OK Probe { s: None, b: None, f: Some(1000.0), i: None }
b: .inf: ERR b: invalid type: floating point `inf`, expected a boolean at line 1 column 4
f: .inf: OK Probe { s: None, b: None, f: Some(inf), i: None }
b: 'true': ERR b: invalid type: string "true", expected a boolean at line 1 column 4
f: 'true': ERR f: invalid type: string "true", expected f64 at line 1 column 4
emit:
name: r
argv:
- on
- yes
- y
- NO
- '0755'
- '1e3'
- 12:30
- 2001-12-14
- <<
- =
simple_circuit quaternion lines: ["    - -0.7071080798594735", "    - 0.7071054825112363"]
PyYAML ERROR: ConstructorError could not determine a constructor for the tag 'tag:yaml.org,2002:merge'
PyYAML without << and = lines: {'name': 'r', 'argv': [True, True, 'y', False, '0755', '1e3', 750, datetime.date(2001, 12, 14)]}
```
