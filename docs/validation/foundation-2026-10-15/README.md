# Phase 1 infrastructure probe

Implementation revision: [`9f83ebf30a69d97d8d8bda0c7f18f4716b22893e`](https://github.com/yoelfme/rosm-2/commit/9f83ebf30a69d97d8d8bda0c7f18f4716b22893e).
Collected on 2026-10-15 in America/Guatemala (2026-10-16 UTC). Owning work:
[shared runtime foundation](https://github.com/yoelfme/rosm-2/issues/19).

The final run passed **20 process/protocol scenarios** on the native Apple Silicon
host using Python 3.12 from the preserved ROS experiment environment. A separate
CLI suite passed **24 evidence-integrity checks**. Rust formatting, locked workspace
tests and Clippy with warnings denied passed locally. This is an infrastructure
probe with a real worker and helper, not ROS communication, a simulator reset,
full C15/G7 coverage or a release-gate pass.

[summary.json](summary.json) records counts, the implementation revision and the
archive digest. [attempts.tar.gz](attempts.tar.gz) retains the final native run,
earlier development attempts (including the failed run), raw events, original
diagnostics, process inventories, injected-failure results and toolchain/host/binary
provenance. [archive-index.json](archive-index.json) lists the size and SHA-256 of
every archived file; all 1,123 members were read back and verified after creation.
This archive index is an integrity inventory, not a completed release manifest.

## Observations

- Correlated acknowledgement/completion, rejected duplicate IDs and unsupported
  operations, stale context/run responses, observer-only identity, original stderr
  and normal stop passed.
- Wrong protocol major, wrong runtime-lock identity, missing capabilities,
  malformed/oversized frames and absent heartbeat failed visibly and cleaned up.
- An acknowledged request with no observed completion timed out and invalidated
  the session. Epoch advance failed pending work and required explicit replacement.
- UI-owner and supervisor SIGKILL were injected during worker startup, operation
  and an in-flight `reset_probe`. The latter tests protocol ownership only; it
  does not claim an actual world reset.
- Guardian and worker death were tested with and without pending requests. The
  surviving owner failed pending work and cleaned up the owned group.
- A stubborn helper forced escalation after the declared five-second grace and
  additional two-second TERM interval. Final native end-to-end cleanup observations
  for the escalation cases were approximately 7.13–7.24 seconds, including process
  observation overhead; the harness uses a nine-second outer failure deadline.
  These observations do not independently establish every release timing gate.
- Separately launched external control processes survived every injected-death
  case. Final inventories verified no live fixture process/group remained.
- Valid artifact integrity still produced `gate_result: blocked` and a nonzero
  evaluator exit. Missing/corrupt artifacts, missing cases, invalid fields,
  traversal/symlink escapes and incomplete evidence could not produce a pass.

## Retained failure and correction

The first, uncommitted development attempt failed normal-stop verification. Its
process inventory command inherited the guardian's group and counted itself as a
surviving helper, causing unnecessary escalation. The correction creates an
independent group for the inventory command. Later attempts pass. The original
raw failure is retained under `development-attempts/test-93925-1792121476637968000/`;
there is no immutable source revision for that pre-commit exploratory attempt.
Final executable evidence is tied to the implementation revision above.

## Reproduction and boundaries

See the [foundation development guide](../../development/foundation.md) for the
commands and protocol. The archive's `records/provenance.json` identifies the exact
binary, Cargo lock, compiler and host. `native-python-312/host.json` retains the
actual invocation and selected interpreter; every launch records its environment.
Native dependency input origins remain in [runtime-inputs](../../../runtime-inputs/README.md).

The [first hosted CI attempt](https://github.com/yoelfme/rosm-2/actions/runs/38848499434)
did not execute any job steps: GitHub reported an account billing/spending-limit
restriction. Local success is not hosted macOS/Linux CI verification.

This probe covers descendants that retain the managed process group. Escaped
sessions/groups, simultaneous loss of guardian and supervisor, complete per-stream
diagnostics/history, actual ROS/simulation worker integration and the full evidence
analyzers remain on the implementation issue. Signed relocation, a real independent
Ubuntu LAN peer and generic reference/calibration construction have separate Phase 1
issues. No accepted scope, threshold, architecture or roadmap decision changed.
