# Runtime foundation

The accepted [specification](../../SPEC.md), [runtime contract](../product/runtime-architecture.md)
and [release gates](../product/release-gates.md) govern this engineering foundation.
Implementation status and remaining work belong to the [shared foundation issue](https://github.com/yoelfme/rosm-2/issues/19)
and the [Phase 1 parent](https://github.com/yoelfme/rosm-2/issues/18).

## Build and exercise

Use Rust/Cargo 1.93.0, rustfmt, Clippy and Python 3.11 or newer for the verification
scripts. `rust-toolchain.toml` selects the repository compiler for rustup users.
Existing installations can be used when `scripts/check-inputs.py` confirms the
exact version. No global toolchain selection, shell profile or developer-directory
change is required.

```sh
python3 scripts/check-inputs.py
cargo fmt --all --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

The integration test launches an actual Python fixture and helper process through
the Rust executable. Every process attempt, including failures, is retained under
`target/foundation-evidence/`. CI uploads that directory even on failure. Its macOS
and Linux jobs check portable infrastructure behavior; they do not qualify a ROSM-2
platform, a native payload, an independent LAN peer or a release gate.

An explicit native Python interpreter can be exercised without making it the
global default. Choose a new output directory for every attempt:

```sh
cargo build --locked --workspace
python3 scripts/check-foundation.py \
  --worker-python /absolute/path/to/selected/runtime/bin/python3.12 \
  --output /absolute/path/to/new-evidence-directory
```

This fixture is an infrastructure probe. It does not import `rclpy`, claim ROS
compatibility, run a simulator, or implement a user's program.

## Process ownership

```text
UI or CLI (owns supervisor stdin)
  supervisor (public control and event boundary)
    guardian (independent process, leader of owned process group)
      selected worker / launcher
        helper descendants in the owned group
```

EOF on either ownership pipe triggers cleanup. The guardian survives supervisor
SIGKILL; the supervisor supplies a fallback if the guardian dies. Group ownership
is established before the guardian executes, covering the startup window. The
guardian ignores group INT/TERM while the worker restores default handlers.
Normal shutdown signals the launcher once, waits five seconds, then sends TERM to
the owned group, and after another two seconds sends KILL. In the last case the
guardian also dies; an independent observer must verify final process absence.
Inventories preserve process IDs, parent IDs, groups and zombie state. Inventory
commands run outside the owned group so they cannot count themselves as survivors.

This implementation covers descendants that retain the owned process group.
Daemonized descendants that deliberately create a new session/group, simultaneous
loss of both supervisor and guardian, full cross-role dependencies and real
Harmonic reset recovery require further work and evidence on the foundation issue.
Do not generalize these probes to the complete C15/G7 cleanup contract.

## Private control protocol

`rosm-supervisor run <launch.json> <new-evidence-directory>` validates a typed
`LaunchSpec`, snapshots it into a private evidence directory, then starts the
guardian from that snapshot. The spec supplies an absolute executable and working
directory, argv, an exact environment, a selected closure and lock digest, required
operations, observation-context identity/generation and optional run identity.
Environment inheritance is cleared. Do not put credentials into a launch record
or publish private environment values as evidence.

Control is newline-delimited JSON, limited to 64 KiB per frame and 64 queued or
pending items. JSON control is not a bulk sensor transport. Request IDs are positive,
strictly increasing decimal strings for one supervisor session. Commands include
the complete identity, operation, object arguments and a 1–60,000 ms completion
deadline. A worker's first message is a version-1 handshake with matching role,
identity, required operations and selected runtime-lock digest. The worker declares
its dependency versions. Unsupported major versions and missing capabilities fail
visibly; minor additions remain compatible only within the strict schema.

Every worker observation carries its identity, monotonic timestamp, optional
simulation stamp and origin. Public events have an `EventEnvelope` with an explicit
supervisor observation stamp. Guardian observations and original worker frames
remain in the journal; timestamps from different processes are not a total order.
Acknowledgement only records receipt. Completion resolves the matching pending
request. Stale epochs and unknown completions cannot update current state. A
timeout invalidates the session and stops execution with unknown operation state.
The three-second handshake/heartbeat deadline is an infrastructure health policy,
not a sensor freshness policy.

`advance_generation` invalidates prior observations and pending work, then stops
this worker. It requires an explicit replacement with a new identity. It is not a
simulator reset command, pause confirmation, or automatic restart. The fixture's
`reset_probe` deliberately leaves a request in flight to test owner loss during
that interval; actual world reset remains an integration case.

The `launch.json`, `guardian.jsonl`, `supervisor.jsonl`, raw worker protocol,
worker stderr and guardian stderr retain execution context and original errors.
Malformed/oversized protocol input retains the captured prefix and faults; it
cannot grow an unbounded control-frame allocation. Per-stream log rotation,
stderr chunk timestamps and persistent run-history indexing need their own
implementation before the full diagnostics contract is complete.

## Evidence integrity

The Rust evidence types encode the accepted manifest fields, outcome enums,
conditional reference/peer/registration identities and explicit non-applicability
reasons. A versioned index lists required cases and checksummed manifest artifacts.
Each manifest indexes its raw artifact paths, byte lengths and SHA-256 digests.
Execution and peer references must resolve to indexed files. Traversal, absolute
paths, symlink escapes, duplicates, missing/modified files, unsupported schemas and
zero-sample metrics fail validation.

```sh
target/debug/rosm-supervisor evaluate /absolute/path/to/index.json
```

The command emits a machine-readable integrity report. It always exits nonzero
with `gate_result: blocked`: integrity is not case acceptance. Registered numeric
analysis, approval verification, complete semantic provenance validation and the
fixed G1–G7 aggregate matrix are not yet implemented. The evaluator cannot promote
a reported `pass` or a hand-selected case subset into a release claim. The
black-box evidence tests construct valid and intentionally damaged bundles to
check that boundary through the CLI.
