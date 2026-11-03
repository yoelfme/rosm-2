# Runtime foundation

The accepted [specification](../../SPEC.md), [runtime contract](../product/runtime-architecture.md)
and [release gates](../product/release-gates.md) govern this engineering foundation.
Implementation status and remaining work belong to the [shared foundation issue](https://github.com/yoelfme/rosm-2/issues/19)
and the [Phase 1 parent](https://github.com/yoelfme/rosm-2/issues/18).

## Build and exercise

The [source-build/local-validation policy](local-validation.md) is the current
development gate. Developer ID signing and hosted checks are deferred.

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
`target/foundation-evidence/` and `target/descendant-evidence/`. Retain these with local results.
The optional manual CI workflow uploads both directories even on failure. Its macOS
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
    guardian (owns worker protocol and reaper lease)
      reaper (separate process group; ready before launcher starts)
      selected worker / launcher
        helpers, including new sessions and reparented descendants
```

EOF triggers cleanup without destructor unwinding. Guardian and supervisor can
both disappear while the reaper completes cleanup. The guardian handles reaper
loss; the supervisor handles simultaneous guardian/reaper loss. All three share
an OS file lock and a persisted monotonic shutdown schedule. If the active cleanup
process dies, another takes the released lock without restarting the grace period
or repeating the single graceful attempt. A death between recording that attempt
and the syscall is indeterminate; takeover records the claim and proceeds to the
existing escalation deadlines rather than sending a duplicate graceful request.

Every owned survivor receives INT once, the launcher first. After five seconds,
owned survivors receive TERM; after a full further five seconds from actual TERM
dispatch they receive KILL (#129). The original nominal ten-second target and actual TERM-based KILL deadline are
retained separately; takeover does not restart either completed grace interval.
After the first KILL dispatch finishes, a persisted two-second observation window
allows asynchronous kernel teardown to finish. Fresh inventories still discover
and signal owned identities born across the earlier snapshot. Takeover reuses
that observation deadline; two fresh empty snapshots confirm cleanup, while live
identities at the deadline remain an explicit cleanup failure. An escalated stop is
reported as unsuccessful, with escalation evidence. `CLOCK_MONOTONIC` timestamps
record configured deadlines, actual dispatch and observed absence separately;
the test driver's nine-second watchdog is not a release tolerance.

Each launch adds a fresh `ROSM_OWNERSHIP_TOKEN` to the selected environment. A
matching inherited token establishes membership even after immediate setsid,
intermediate-parent exit and reparenting. Observed ancestry is also retained using
parent birth identity. The registry remembers birth identity across exec and
reparenting. macOS uses the kernel's unique process identity and PID generation;
signalling uses `proc_signal_with_audittoken`, preventing PID reuse from redirecting
a signal. Linux uses process start ticks and pidfds. Executable names and ROS
domains never establish membership. Other processes' environments are compared
only in memory; no unrelated argv/environment values are journaled.

Idle discovery retains its 25 ms polling interval. macOS lists effective-user PIDs
with `proc_listpids(PROC_UID_ONLY)` and reads stable identity/ancestry with
`PROC_PIDT_BSDINFOWITHUNIQID`; Linux reads `/proc` directly. Neither starts `ps`.
macOS caches only successful negative marker comparisons, keyed by PID, birth and
kernel exec version; failed reads are retried and exec invalidates the entry.
Linux does not cache negative reads because its recorded birth identity does not
include an exec version. Ownership is saved only when membership/identity changes,
and the idle reaper journals only changed owned-process snapshots. Cleanup keeps
its repeated original inventories and timing records.

The public-process regressions retain original attempts under
`target/supervision-review-evidence/` and can be run independently:

```sh
python3 scripts/check-supervision-idle-and-kill.py \
  --binary target/debug/rosm-supervisor \
  --output /absolute/path/to/new-supervision-review-evidence
```

They check unchanged idle journal/registry behavior, real late-born descendants
at the KILL boundary, and (on macOS) same-PID/birth exec with changed marker
visibility and kernel version. These are infrastructure checks, not native ROS,
Harmonic fidelity or release qualification.

This is ordinary same-user supervision, not a security sandbox. A descendant
that erases the token and escapes/reparents before any ancestry observation is
outside the qualified discovery boundary. Losing all three cleanup authorities
simultaneously is unsupported without an independent OS service; the probe
retains the surviving owned PIDs as `unsupported`, not as a cleanup pass. Runtime
identity API denial, setuid transitions, boot/reboot, exhausted evidence storage,
and actual OS PID wrap/reuse are not qualified by the retained native run. No
complete C15/G7 or real Harmonic reset claim follows from this infrastructure
probe. The reset-shaped command only checks pending failure and epoch invalidation.

Run the fault matrix separately with:

```sh
python3 scripts/check-descendant-cleanup.py \
  --binary target/debug/rosm-supervisor \
  --output /absolute/path/to/new-descendant-evidence
```

The matrix retains both independent whole-host inventories, original signal
observations, implementation/binary identity, same-named external controls and an
independent run that still answers its protocol request. Per-case `--case` values
include `supervisor-reset`, `supervisor+guardian-startup`, `takeover-reset` and
`all-authorities-reset`. The final case deliberately demonstrates the unsupported
failure boundary and retains evidence before test-only forced cleanup.

## Private control protocol

`rosm-supervisor run <launch.json> <new-evidence-directory>` validates a typed
`LaunchSpec`, writes redacted metadata into a private evidence directory, and
transfers the exact launch to the guardian over its inherited private pipe. The spec supplies an absolute executable and working
directory, argv, an exact environment, a selected closure and lock digest, required
operations, observation-context identity/generation and optional run identity.
Environment inheritance is cleared; only the private per-run ownership token is
added. See [diagnostic privacy and recovery](diagnostics.md) for launch redaction,
opaque positional credentials and the private original-output policy.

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
The three-second live heartbeat deadline is an infrastructure health policy, not
a sensor freshness policy. Initial handshake also defaults to three seconds.
The native `ros_observer` and `harmonic` roles receive a bounded twelve-second
initial handshake budget for cold imports, selected-artifact validation and native
dynamic linking. They emit no Ready until real native initialization succeeds.
The `workspace_operation` role (builds and program runs) gets the same budget,
because a cold Python start under machine load can exceed three seconds (#249).
Their post-Hello heartbeat remains three seconds. Harmonic also bounds its native
readiness wait at ten seconds with cancellation checks every 50 ms; it starts no
world server after observed cancellation. See the [startup repair evidence](../validation/phase2-harmonic-startup.md).
The fresh recorder-prefix regression observed truthful Ready at 5.80 seconds,
which exceeded the former initial budget. This changes no release startup target;
release readiness and sensor freshness require their own measurements.

`advance_generation` invalidates prior observations and pending work, then stops
this worker. It requires an explicit replacement with a new identity. It is not a
simulator reset command, pause confirmation, or automatic restart. The fixture's
`reset_probe` deliberately leaves a request in flight to test owner loss during
that interval; actual world reset remains an integration case.

The `launch.json`, `ownership.json`, `cleanup.json`, `reaper.jsonl`,
`guardian.jsonl`, `supervisor.jsonl`, raw worker protocol,
worker stderr and guardian stderr retain execution context and original errors.
Malformed/oversized protocol input retains the captured prefix and faults; it
cannot grow an unbounded control-frame allocation. [Diagnostic recovery](diagnostics.md)
adds bounded original stdout/stderr with per-stream source/clock/index metadata and
a snapshot-only historical CLI. Ownership/lifecycle journal rotation and the
Phase 2 Runs view remain outside that bounded capture slice.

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

The command emits machine-readable integrity and scoped case results plus a human
explanation. It always exits nonzero with `gate_result: blocked`: bounded case
acceptance does not establish release qualification. The
[supervision evaluator](supervision-evidence.md) computes registered deterministic
process rules from original observations. Statistical calibration, approval
verification, other case analyzers and the fixed G1–G7 aggregate matrix remain
unimplemented. A reported `pass` or hand-selected case subset cannot establish a
release claim. The public CLI tests exercise both integrity and semantic failures.
