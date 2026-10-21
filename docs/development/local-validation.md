# Source builds and local validation

## Current development policy

On 2026-10-18 the project owner chose to do development and checks locally and let
users clone and build the source. Developer ID signing and hosted CI are not
prerequisites for this stage. This explicitly supersedes their earlier placement
as Phase 1 blockers; it does not report either check as passed.

The [accepted amendment](https://github.com/yoelfme/rosm-2/issues/18#issuecomment-6246717320) records the decision
and current dependencies. Signing/custom-interface qualification and signing
access remain deferred work in [the signing proof](https://github.com/yoelfme/rosm-2/issues/35)
and [release prerequisites](https://github.com/yoelfme/rosm-2/issues/23).
[Hosted CI restoration](https://github.com/yoelfme/rosm-2/issues/25) is deferred too.

This policy changes how the current engineering increment is built and accepted.
The future signed/notarized binary distribution contract and G1–G7 release gates
remain separate. Local or ad-hoc signatures do not establish Developer ID,
Gatekeeper, notarization, clean-install or qualified-OS coverage. Local checks also
do not establish the separate-host Ubuntu/Jazzy LAN proof or scientific calibration.
Independent implementation can continue while those claims remain unqualified.

## Build and check

Use Rust/Cargo **1.93.0**, its rustfmt and Clippy components, Python **3.11+**, and
the platform's native linker/build tools. On macOS the build needs Apple command
line developer tools. The repository's `rust-toolchain.toml` selects the compiler
for rustup users; no Developer ID certificate is needed for the following commands.

After cloning the repository and checking out the desired implementation revision,
run from its root:

```sh
python3 scripts/check-inputs.py
cargo fmt --all --check
cargo build --locked --workspace
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

The build produces `target/debug/rosm-supervisor` and, on macOS,
`target/debug/rosm2-app`, the window binary built from the `rosm-workbench` crate; the bare `rosm2` name is reserved for the command line. The separate `rosm` executable remains the development
assembly launcher. The [workbench guide](workbench.md) describes the implemented
workspace and simulation paths; this build does not provision native ROS/Harmonic
closures or establish the complete release contract. See [foundation](foundation.md), [ROS contexts](ros-contexts.md),
[Harmonic](harmonic.md) and [reset](reset.md) for their explicit prerequisites and
commands. Tests marked ignored require those native environments and must be run
explicitly before claiming their results. An ordinary Cargo pass is not a native
integration pass. Dependency downloads may be needed on a fresh checkout.

## Retain evidence

For each reviewed revision retain the commit ID (and any working-tree changes),
OS/architecture, tool versions, command exit codes and original output. Keep failed
attempts. Process tests write evidence under `target/foundation-evidence/` and
`target/descendant-evidence/`; preserve it when assessing those process claims.
Link the scoped results from the owning GitHub issue. A Mac run establishes only
that host's result; it does not imply the Ubuntu or release OS matrix passed.

The Foundation workflow keeps the existing macOS/Ubuntu jobs available through
`workflow_dispatch` for a future explicit run. Automatic push and pull-request
triggers are disabled. Manual dispatch requires this workflow to be present on the
default branch; no hosted run is required or started by this policy change.
See [GitHub's manual-workflow documentation](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow).
