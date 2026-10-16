# Harmonic control, native Apple Silicon

Implementation: `5ffff898919c6f4876fd6cc49f628aca8da58b09`, based on foundation
`9b23c91ba631464792296c648e1c84bb2de374ad`. Reproduction and the exact control contract
are in [the development guide](../../development/harmonic.md). This directory
retains original successes **and** failures. It is bounded Phase 1 C15/G7 foundation
evidence, not a release-gate qualification, sensor/viewport demonstration, reset
implementation, independent ROS interoperability result, or G4/G5 pass.

The selected native payload is Python 3.12.15, Gazebo Sim 8.10.0, Transport 13.5.0,
Msgs 10.3.2. Its 267 installed package URL/hash records exactly match the preserved
Harmonic lock; no packages were installed and no ROS closure was loaded. See
`selected-package-records.json`, `provenance.json` and `native_linkage.json`.

| Acceptance behavior | Retained evidence | Result |
| --- | --- | --- |
| Selected native worker handshake, clock advance, accepted pause, stable clock, resume advance | `final-control/`, `native-suite/control/` | Pass |
| Wall-time health across 3.5 seconds paused | Same control runs; original worker heartbeat frames | Pass |
| Spontaneous stalled simulator is unknown/fault, never successful pause | `native-suite/stall/`, `red-stall/`, `green-stall-03/` | Pass after red |
| Original native rejected service result fails and invalidates | `native-suite/rejection/`, `red-rejection/`, `green-rejection/` | Pass after red |
| Native unavailable service returns original `executed: false`; no retry | `native-suite/transport_timeout/` | Pass |
| Native pause accepted, confirmation deadline too short, timeout invalidates | `native-suite/completion_timeout/` | Pass |
| SIGKILL worker fails pending control and cleans owned group | `native-suite/worker_kill/` | Pass |
| Old-generation real completion is stale, pending command times out | `native-suite/stale/`; original and modified frames both retained | Pass |
| Independent real simulator survives and advances clock after owned stop | `native-suite/external/`, `check-external/` | Pass |
| Forged launch lock cannot claim readiness | `red-lock/`, `green-lock/`, `native-suite/lock_mismatch/` | Pass after red |
| Unexpected external resume invalidates a previously confirmed pause | `red-unexpected/`, `green-unexpected/` | Pass after red |

The executable integration test passed its nine-case suite in 50.25 seconds before
the additional external-resume guard; the final source was then checked against
`green-unexpected` and `final-control`. The test source now includes all ten cases.
No skipped native case is counted as passed. The portable locked Rust tests,
rustfmt, Clippy with warnings denied, Python syntax check and pinned-input check
also passed. The portable test explicitly reports the native suite as ignored;
`native-suite.log` records its separate explicit native invocation.

`red-01` failed before an implementation existed. `green-01` is a retained failed
attempt: a cold native start exceeded the test's initial four-second observation
deadline and Python's buffered daemon input reader produced a shutdown error. The
worker now uses bounded unbuffered input and the cold-start observation request has
a ten-second deadline. `green-stall` and `green-stall-02` preserve test timing/cleanup
failures before the bounded six-second invalidation assertion was corrected to
include child teardown; `green-stall-03` is the passing run. Directory names are
historical attempt labels, never the source of outcome truth; read `result.json`.

The service-rejection case is an explicit native boundary fault responder, not a
claim that an ordinary valid pause naturally returns false. The real world and its
clock continue independently. The stale case changes a real completion's run
generation in a test-only relay and preserves the original frame. Native protobuf
responses, stderr, clock/statistics samples, request correlation, context/run
identities and monotonic stamps remain in each run's journal and `worker.stderr`.
Full PID/PPID/process-group inventories exclude command-line secrets.

The artifact index hashes every retained file except itself. `provenance.json`
separately identifies the compiled native helpers, supervisor, lock and relevant
source hashes. Native package records establish package provenance, not an audit
of every extracted dependency byte. The earlier accepted experiment remains a
runtime input; none of its disposable bridge code is used as a production bridge.
