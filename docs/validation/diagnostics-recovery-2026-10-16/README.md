# Interrupted-run diagnostic recovery

This is scoped Phase 1 evidence for [issue 30](https://github.com/yoelfme/rosm-2/issues/30),
using real supervised subprocesses and a fresh `recover` CLI process. The accepted
specification and runtime/ownership decisions are unchanged. This does not pass
full C15/G7 or any release gate.

Implementation: `20b88b2`, with integration inputs merged at
`3e78dd718ccfee7ad7d3f828ef755dd666677ee1`. The final compiled binary embeds that
merged revision with `source_dirty: false`; its SHA-256 is
`6c7f195abb9871ec405ef1d5955d67dba8bfbff3bfbc445836fe0e1899e52ddc`.
The final evidence-only commit does not change those implementation inputs.

Captures span local **2026-10-15 and 2026-10-16** in America/Guatemala, on
2026-10-16 UTC. Original attempt paths and stamps are retained. `provenance.json`
records the actual archive time and file timestamp range; timestamps are not
rewritten to match this directory's date.

## Observations

The final diagnostic suite exercises eight scenario groups:

- Byte-exact stdout/stderr, including CRLF, NUL, invalid UTF-8 and a final non-newline
  write. Source metadata identifies the worker launcher and collector. Index
  ordering is per stream, with explicit collector `CLOCK_MONOTONIC` timestamps.
- Private launch transfer preserves actual argv/environment while durable metadata
  excludes synthetic environment, named-argument, URL and explicitly declared
  positional secret canaries. Selected overlay order, cwd, runtime lock, context/run
  identities and implementation/binary provenance remain inspectable.
- Worker, supervisor and application-owner SIGKILL preserve original diagnostics,
  failed pending requests and historical state. Worker SIGKILL reports signal 9
  when the guardian survives to reap it. Fresh recovery leaves all files unchanged
  and never executes or replays a command.
- Application-owner death during startup leaves no revived execution or durable
  private launch values.
- A partial final lifecycle/index record and a removed stderr artifact produce
  explicit incompleteness while preserving earlier observations. Reusing the run
  directory is rejected without changing its contents.
- Two simultaneous generations remain isolated. The overflow stream contains
  **3,600,070 observed bytes**, retains **1,048,576 bytes**, and reports
  **2,551,494 dropped bytes**, with EOF observed. It is incomplete diagnostics,
  despite a successful Stop; drops are not relabelled as recording success.

The final `cargo test --locked` run passed: eight diagnostic groups, 20 foundation
cases, the evidence CLI checks and 27 supported descendant scenarios. Its separate
all-authorities-loss case remained explicitly unsupported with two owned survivors
before test-only cleanup; it is not counted as a supported pass. The descendant
regression completed in 238.51 seconds. The native ROS/Harmonic suites remain explicitly ignored in that default
run; a separate **ordinary native Jazzy context** check verifies the changed launch
transfer, graph/sample path and selected environment. No native Harmonic repeat is
claimed here. The previously failed combined-loss reset passed in the final run at 7.252 seconds
from injection to absence. That measured duration does not change the declared
shutdown intervals or turn the 9-second harness watchdog into a release tolerance.

## Failed observations retained

All attempts, including negative controls and failed intermediate implementations,
remain in `attempts.tar.gz`:

- `01-normal-red`: the baseline had no historical recovery command.
- `03-secret-red` / `04-secret-red`: missing provenance and synthetic secret values
  in the old durable launch file. `05-secret-green` confirms the corrected private
  transfer and redaction boundary.
- `07-incomplete-overflow`: the first stress fixture flooded stderr before its
  handshake and exceeded the existing health deadline. The revised fixture sends
  its handshake and maintains heartbeats while emitting the flood; no runtime
  deadline was increased.
- `09-exit-status-red`: recovery lacked the actual reaped worker exit status.
- The initial full descendant matrix stopped after 23 supported successes when
  `owner+supervisor+guardian-reset` exceeded its unchanged 9-second harness watchdog.
  Its OS inventory shows the reaper and independent-run authorities in macOS `U`
  (uninterruptible wait). A fallback parser also encountered a live peer's partial
  JSON record. The original failed journals, inventory and traceback remain intact.
- A separate two-second sample of the original flood implementation shows repeated
  `Capture::record` / status snapshots in `File::sync_all → fcntl/__fcntl`. That
  confirms excessive per-read synchronization, but does **not** establish the exact
  syscall in the earlier cleanup stall. Concurrent packaging/reference work was
  active on the same host; the disk-pressure explanation remains a hypothesis.

Capture now writes bytes and indexes through kernel file descriptors, atomically
replaces counters, and explicitly syncs final stream/index/status records. It no
longer forces a storage barrier on every read. Process-crash recovery remains
verified; host power-loss durability is unqualified. The focused combined-loss
case passed both before and after that change. The harness now retains malformed
live tails, continues inspecting valid records, and checks its test-owned process
markers/authority paths before fallback cleanup. No ownership or 5-second grace /
2-second post-TERM scheduling threshold was changed.

## Reproduce

From the implementation checkout, with the pinned Rust toolchain:

```sh
cargo build --locked
python3 scripts/check-diagnostics.py \
  --binary target/debug/rosm-supervisor --output /new/diagnostic-attempt
python3 scripts/check-descendant-cleanup.py \
  --binary target/debug/rosm-supervisor \
  --case owner+supervisor+guardian-reset --output /new/combined-loss-attempt
cargo test --locked
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
python3 scripts/check-inputs.py
```

The separately captured native check used the existing locked prefix read-only:

```sh
python3 scripts/check-ros-contexts.py \
  --binary target/debug/rosm-supervisor \
  --prefix /Users/yoel/Code/side-projects/rosm-2/.worktrees/native-feasibility/experiments/native-feasibility/.pixi/envs/default \
  --case ordinary --output /new/native-ordinary-attempt
```

Reopen an extracted run directory with
`target/debug/rosm-supervisor recover /path/to/evidence`. The report is a historical
snapshot even if a terminal event is missing; it is never a liveness probe. See
[the developer contract](../../development/diagnostics.md) for field semantics,
privacy, capture limits and caller-declared positional credentials.

`archive-index.json` records the archive digest. The archive's `members.json`
indexes every original member's size and SHA-256. `archive-audit.json` records a
separate decompression/readback verification. The archive includes synthetic
credential canaries and private per-run ownership markers for already terminated
fixtures, never real credentials. Arbitrary user stdout/stderr must be inspected
before any export; the product preserves their original bytes rather than
claiming automatic output sanitization.

Limits: stdout/stderr have bounded prefix retention; existing lifecycle/ownership
journal rotation is a separate policy. Recovery reports bounded journal reads,
missing artifacts and unknown unread bytes. This is not a lossless ROS bag,
power-failure/disk-full qualification, native throughput benchmark, signed app
proof, LAN interoperability proof or GPUI Runs view. The normal pipeline still
requires its existing external signing, independent-peer and hosted-CI inputs.
