# Bounded supervision evaluation

`rosm-supervisor evaluate <index.json>` verifies the existing schema-v1 manifest
and artifact index, then computes each supported case from original observations.
JSON goes to stdout; the artifact-linked human explanation goes to stderr. The
command still exits nonzero with `gate_result: blocked`: a bounded process case
does not qualify C15/G7, the full failure matrix, or any G1–G7 release aggregate.

A manifest may add `supervision_artifact`, the indexed path to a schema-v1 case
selection. Existing manifests without that field retain valid integrity and a
blocked, unimplemented semantic case; reference captures are not interpreted as
supervision observations. Reported manifest results and metric estimates never
establish the computed outcome. Every read used by the semantic analyzer is
checked against its indexed hash and byte count.

The registered deterministic ruleset is `supervision-v1`. Its selection contains:

- `schema_version: 1`, `ruleset: supervision-v1`, and the affected protocol
  `identity` (context and optional run, each with its generation).
- `journal_artifact`: the original, complete guardian JSONL journal.
- `worker_artifact`: original worker protocol JSONL, including rejected stale
  responses. Its relative worker clock is not subtracted from guardian time.
- `worker_capture`: required indexed bounded-capture status from diagnostic
  collectors, or an explicit non-applicability reason for uncapped legacy/contract
  inputs. EOF, closure, retained bytes and zero dropped bytes/records are required
  when the collector is bounded. A complete final JSON line alone is insufficient.
- `ownership_artifact`: the original PID/birth/version registry and launcher.
- `observations_artifact`: schema-v1 independent before/after inventories,
  `CLOCK_MONOTONIC`, host boot-session identity, interval start, stop/loss trigger
  and interval end timestamps, and `trigger: normal_stop` or `owner_loss`.
  Each process observation has `identity` and `state: live`, `Z`, or `absent`.
- `pending_requests`, `external_processes`, and `stale_results`: the existing
  `Applicable` shape with nonempty `required` values (request IDs, stable process
  identities, request IDs respectively), or an explicit nonempty non-applicability
  reason. Original observations must agree with that coverage declaration.

The before/after inventories must account for the complete declared owned and
external process partition. PID alone is insufficient: matching uses PID plus
kernel birth identity, with the signal generation retained separately because an
exec can change that generation without creating a different process. Dispatched
signals must target owned birth identities. External controls must remain live.
A zombie counts as exited, not as reaped; this bounded case does not claim kernel
reaping of every descendant. Cleanup requires original repeated inventory and
completion observations plus a terminal stop event.

The journal's explicit absolute monotonic origin must agree with every relative
row, row order, and the capture interval. Other clock domains, missing identity,
unsupported observation kinds, truncated JSONL, missing required records and
unindexed references block the case. This revision supports one complete guardian
journal only. Authority takeover, multi-host clock alignment, pre-trigger process
exit, and per-process descendant exit codes need separate analyzers/coverage;
loss or a gap in this journal is blocked, never inferred from a harness verdict.

The fixed graceful policy is one INT step that reaches the launcher and every
other surviving owned process at once, five full seconds from its completion,
then TERM to every survivor, then five full seconds from actual TERM completion
before KILL. Before #129 the INT went to the launcher alone and the terminate
wait was two seconds; captures from that time under `docs/validation/` stay as
history and do not pass the current evaluator. The original schedule, actual signal returns, inventory observations,
trigger-to-graceful detection time and dispatch lateness are reported separately.
No nine-second harness watchdog or measured candidate trace becomes an acceptance
margin. Early escalation or a changed interval fails. A live owned process
observed past the TERM deadline without escalation fails. Otherwise, observed
escalation lateness without an approved observation/dispatch allowance blocks
qualification; normal Stop can pass when absence is actually observed within
the five-second grace interval.

Pending requests derive from original requests and terminal events, not the
selection's claim alone. Invalidation must identify the affected generation;
pending requests must terminate and a result after invalidation cannot succeed.
Accepted successes must match original worker responses from the selected
generation. Injected stale responses require rejection observations. A confirmed
semantic failure remains `fail` even if another rule is blocked; integrity failure
blocks the entire index. Both rules remain visible rather than averaged together.

The report identifies the ruleset revision, SHA-256 of the compiled analyzer,
evidence-integrity and protocol source bytes (concatenated in that order), and
SHA-256 of the executable actually running. Input `analysis` metadata remains
provenance only; it cannot select different rules or overwrite analyzer identity.

Reproduce the public-boundary contract cases and a fresh native capture:

```sh
cargo build --locked --workspace
python3 scripts/check-supervision-evidence.py target/debug/rosm-supervisor \
  --output /tmp/rosm-supervision-contract-new
python3 scripts/capture-supervision-evidence.py \
  --binary target/debug/rosm-supervisor --output /tmp/rosm-supervision-native-new
```

Every destination must be new. The contract matrix reseals negative fixtures so
semantic failures cannot be attributed merely to checksum rejection. The native
capture runs the existing infrastructure worker, rejects an original stale
response, leaves a request pending, stops, observes stable owned identities and
an external control, preserves the original journals, and then calls the public
evaluator. It is a process-policy capture, not ROS, Harmonic, LAN or reset proof.

## Launch runs

A launch specification with a `launch` field is the launch kind (#130). The
field carries the launch description, and the specification has no
`executable` and no `args`: no launcher and no Python sit between the
supervisor and the processes. The guardian starts every process of the
description itself, in order. Each process gets the context environment plus
its own additions in order, the ownership marker, a closed stdin, and the
default interrupt and terminate handlers. The guardian records each pid with
its process name as `launch_process_started` in `guardian.jsonl`, and the
first process stands in for the launcher in `ownership.json`. The output of a
process is never read as protocol frames, so a launch run has no hello or
heartbeat deadline. Descendants of a process are owned through the marker and
the parent chain, like the descendants of a launcher.

When a process with `on_exit: shutdown` exits, or any process when the
description has an event handler, every other process gets the one stop
schedule at once. Stop applies the same schedule to the whole set. The run
ends when every process has exited; the guardian then waits for the owner's
stop, like a program run.

The record is the parent of the supervisor folder:

| Path | Contents |
| --- | --- |
| `stdout.log` | One merged stream: every line of every process, stdout and stderr, prefixed `[name] ` as launch prints it. The Run output tab reads it. |
| `exit.json` | The run's `returncode`, written once every process has exited: the code of the process whose exit shut the run down, else the first nonzero code in start order, else 0. |
| `processes/<name>/stdout.log` | The process's stdout, unprefixed. |
| `processes/<name>/stderr.log` | The process's stderr, unprefixed. |
| `processes/<name>/exit.json` | The process's `returncode`; a process ended by a signal has the negative signal number. |
