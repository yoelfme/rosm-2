# Contributing to ROSM-2

Thank you for your interest in ROSM-2. This guide tells you how to build the project, run its checks and send a change.

Everyone who takes part agrees to the [code of conduct](CODE_OF_CONDUCT.md). To report a vulnerability, do not open an issue. Follow [SECURITY.md](SECURITY.md).

## Ways to contribute

- **Report a bug.** Open a [bug report](https://github.com/yoelfme/rosm-2/issues/new?template=bug_report.yml). Give the commit, your macOS version and the steps that show the bug.
- **Report a ROS package that does not work.** ROSM-2 measures compatibility package by package. A package that fails is useful data. Use the [compatibility report](https://github.com/yoelfme/rosm-2/issues/new?template=compatibility_report.yml).
- **Propose a feature.** Open a [feature request](https://github.com/yoelfme/rosm-2/issues/new?template=feature_request.yml) before you write a large change, so the design is agreed first.
- **Improve the documentation.** Small fixes go straight to a pull request.
- **Pick an issue.** Issues labeled [`good first issue`](https://github.com/yoelfme/rosm-2/labels/good%20first%20issue) and [`help wanted`](https://github.com/yoelfme/rosm-2/labels/help%20wanted) are open for contributors. Comment on the issue before you start, so that two people do not do the same work.

## Set up the development environment

You need the tools in the README [requirements](README.md#requirements): a Mac with Apple silicon, the Apple command-line tools, rustup, Python 3.11 or later and pixi.

```sh
git clone https://github.com/yoelfme/rosm-2.git
cd rosm-2
cargo build --locked --workspace
```

rustup reads `rust-toolchain.toml` and installs Rust 1.93.0 with rustfmt and Clippy.

To work on the simulation, build the native workers once:

```sh
python3 scripts/build-natives.py
```

## Run the checks

Run these commands from the repository root before you open a pull request. A pull request is merged only when all of them pass.

```sh
python3 scripts/check-inputs.py
cargo fmt --all --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

`cargo test` also runs the Python worker tests under `scripts/` and the drift tests that compare the documentation with the code. When a drift test fails after a UI string change, update the document that it names.

Tests marked `#[ignore]` need a native ROS or Gazebo environment. Run them explicitly when your change touches that area, and say so in the pull request. The [local validation guide](docs/development/local-validation.md) gives the full policy.

## Project layout

| Path | What it holds |
| --- | --- |
| `crates/` | The six Rust crates. The [README](README.md#how-it-works) gives the role of each. |
| `workers/` | Python and C++ workers that run inside the ROS environment. |
| `scripts/` | Build helpers, checks and the Python unit tests. |
| `examples/` | Worked examples. Each one is a complete ROS workspace. |
| `docs/` | Guides, product contracts, decision records and validation evidence. See the [documentation index](docs/README.md). |
| `fixtures/`, `runtime-inputs/`, `schema/` | Test fixtures, pinned runtime inputs and JSON schemas. |

## Send a change

1. Fork the repository and make a branch from `main`.
2. Make one logical change per pull request. Add or update a test that shows the behavior.
3. Update the documentation in the same pull request when the behavior that a user sees changes.
4. Run the checks above.
5. Open a pull request. Fill in the template, and link the issue with `Closes #<number>`.

### Commit messages

The project uses [Conventional Commits](https://www.conventionalcommits.org) with the crate or area as the scope. The subject states the behavior after the change, not the activity:

```text
fix(runtime): a diagnostic capture error no longer ends the worker pipe (#370)
feat(bridge): a bridge takes up to 32 mappings (#369)
docs(scene): package:// mesh URIs resolve under the resource path list (#338)
```

Use the types `feat`, `fix`, `docs`, `test`, `refactor` and `chore`.

### Words

The [glossary](GLOSSARY.md) defines the project's terms, such as *owned process*, *run record* and *workspace environment*. Use these terms in code, UI strings and documentation.

## Design decisions

Large decisions are recorded as [architecture decision records](docs/adr) and in the GitHub issue that settled them. The [tracker conventions](docs/agents/issue-tracker.md) describe how the maintainers use issues. Read the related ADR before you change a boundary that it describes.

## License

ROSM-2 is dual-licensed under MIT or Apache-2.0. Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as in the [README](README.md#license), without any additional terms or conditions.
