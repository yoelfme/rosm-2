# Recoverable run diagnostics

Run an explicit launch and reopen its private history in a separate process:

```sh
cargo build --locked
target/debug/rosm-supervisor run /absolute/path/to/launch.json /new/private/run-directory
# After completion or interruption:
target/debug/rosm-supervisor recover /new/private/run-directory > /private/history.json
```

`recover` reads a snapshot. It never checks PID liveness, starts a process, sends a
command, replays a request, updates a record, or presents the run as live. Exit zero
means the snapshot was produced, **not** that the run succeeded or the evidence is
complete. Inspect `state`, `termination` and `incomplete`. An unknown terminal
outcome is `interrupted`; an observed unsuccessful Stop is `failed`. A successfully
stopped run can still have incomplete diagnostics. A missing worker exit status
stays null when the cleanup authority that could reap it was lost.

`run.json` records context/run generations, selected runtime lock and closure,
argv/cwd, selected non-secret environment paths (including ordered overlays), and
the implementation source revision, dirty flag and executable digest. The source
revision is embedded at build time; the digest identifies the actual executable.
Worker launch identities include OS PID/birth/version, separately from context/run
identity. Guardian, supervisor and reaper journals retain lifecycle observations and
termination reasons. They remain distinct streams; there is no invented total
order among independent processes.

The worker's original stdout and stderr remain byte-exact in
`worker.stdout.jsonl` and `worker.stderr`. Stdout is the worker's protocol pipe,
so arbitrary non-protocol text there still causes the existing protocol failure.
Each stream also has an index and an atomically replaced capture status file.
Index records identify offset, length, per-stream sequence and `CLOCK_MONOTONIC`
read-completion time. This is the collector's time on its host boot, not a claim
about when an individual writer emitted the bytes. Descendants may inherit the
launcher pipe; their individual authorship cannot be inferred. The source metadata
records that uncertainty rather than attributing every byte to a particular PID.

Each original stream retains at most **1 MiB and 4,096 read records**, then drains
and counts discarded bytes/reads. The status gives bytes seen, retained and dropped,
record counts and whether EOF was observed. A partial final chunk can be retained
up to the byte limit. These limits bound original stream capture, not the existing
ownership/lifecycle journals. Recovery limits each journal/metadata read to 16 MiB
and reports a truncated view. Long-lived ownership-journal retention/rotation is a
separate policy; these limits are not a release throughput or latency claim.

Raw bytes and index records are written directly to kernel file descriptors in
order, with an atomically replaced counter snapshot. Completion explicitly syncs
the raw stream, index and final status. Per-read fsync is deliberately avoided
to prevent diagnostic traffic from forcing a storage barrier for every chunk. Recovery preserves
valid earlier records and flags a partial JSONL tail, malformed record, missing
artifact, counter disagreement, absent EOF or capture overflow. EOF absence means
bytes not read before collector death are unknown, not zero. `raw_hex` is the
machine-readable original content; `text_preview` is explicitly a lossy UTF-8
preview for human inspection. Capture backpressure is bounded by the inherited
pipes; capture is not a lossless recorder guarantee under storage failure or
collector death. Process death retains kernel-written records; abrupt host power loss and disk-full behavior are not qualified
by the current process-crash fixtures.

The run directory is created with mode `0700`, and existing directories are
refused. A fresh generation needs a fresh directory. Recovery cannot append new
live state into earlier history. While another process is still writing, a
snapshot can report an incomplete tail; retry after that process settles if a
final historical snapshot is needed.

## Private launch data and original output

Exact argv and environment are sent to the guardian through its inherited private
pipe before it creates a worker. A partial launch transfer cannot start that
worker. The durable launch snapshot is redacted. Environment values are retained
only for the documented loader/ROS/Gazebo selection keys in `public_launch`; other
values are replaced. Credential-named arguments, credential-bearing URLs and
arguments containing redacted environment values are also replaced. Callers must
set `secret_argument_indices` (zero-based positions in `args`) for opaque
positional credentials that cannot be inferred. Each process of a launch
description keeps only its executable: every later argument is replaced, because
a given `name:=value` can land in any of them. Executable/cwd and selected paths
are intentional provenance, not credential storage. Never put credentials in
those paths. The source launch file belongs to the caller and is not rewritten.

Original stdout/stderr and protocol observations **can contain user-emitted
secrets**. They are private diagnostic records and are not automatically sanitized
or published: alteration would destroy original-byte evidence. Inspect an export
before sharing. Durable launch metadata redaction is not a guarantee that arbitrary
user output is safe to publish. The validation fixtures use synthetic canaries
only; even their failed pre-redaction observations remain available as explicit
negative evidence.

## Verification

```sh
python3 scripts/check-diagnostics.py \
  --binary target/debug/rosm-supervisor \
  --output /new/private/diagnostic-attempt
# Optional focused reproduction, using a substring of the case name:
python3 scripts/check-diagnostics.py \
  --binary target/debug/rosm-supervisor --case 'worker death' \
  --output /new/private/worker-death-attempt
cargo test --locked --test diagnostics_contract
```

The fixture is a real Python subprocess supervised by the production Rust CLI.
Fresh recovery processes inspect normal output, worker/owner/supervisor SIGKILL,
startup owner loss, truncated/missing artifacts, private launch canaries and two
concurrent generations with overflow. It does not simulate ROS APIs, claim a
native simulator reset, provide the Phase 2 Runs view, or qualify full C15/G7.
