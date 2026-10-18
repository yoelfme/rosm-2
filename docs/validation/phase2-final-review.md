# Phase 2 final review validation

Implementation commits: `d4cedae` (six review corrections, historical recording
semantics and cold observer startup), merged with root `b598106` at `0c7bfd9`, then
`62e216c` (canonical context identity for independently compiled consumers).
The final native receipts use clean `62e216c`. Root performs its complete workspace
matrix and actual GUI/AX walkthrough separately.

The immutable local archive is
`.reference/phase2-final-review-2026-10-18`: **2,723 files**, 199,577,554 bytes.
Its `sha256-manifest.json` digest is
`fbe29968988045a647a6d8860ba85758ebb40ea640f434edc4b3a3e5e4b8a5bb`.
Every listed file was reread and verified after copying. Installed ROS/Harmonic
prefixes and colcon build caches are excluded; custom-interface install outputs,
original colcon logs, source archive, final binaries and failed attempts remain.
Symlink origins and nonregular/cache exclusions are explicit retention metadata.

| Final evidence directory under archive `target/` | Observed result |
| --- | --- |
| `final-review-canonical-workspace` | Exact preview/evidence/argv/cwd/environment equals executed build and program command; no launch during preview; real custom message; Stop preserves the same workspace observer and an independently started native ROS peer; fresh graph and historical reload |
| `final-review-canonical-simulation` | Unmodified native ROS/Gazebo adapters; actual IMU sample with publisher/source metadata; supervisor SIGKILL; cleanup receipt before Reset; retained fault; paused next generation; explicit bridge restart; Stop/history |
| `final-review-canonical-delayed` | Same native behavior with an explicitly labeled test-only owned descendant ignoring signals; Reset waits through the guardian's full escalation schedule, then succeeds without erasing the transport fault |
| `final-review-canonical-daemon` | Public workspace CLI launches a fast setsid/double-fork/exec program; inherited private token survives; normally exiting parent leaves no owned daemon after cleanup; token absent from public command/context/operation/output metadata |

All **24** cleanup receipts across these four final cases report complete.
`final-review-canonical-provenance.json` records source and binary hashes; those
hashes remained unchanged through the native runs. Workbench examples were built
with GPUI dependencies and the supervisor/CLI separately, intentionally testing
the serde_json feature boundary. The canonical identity fix is necessary because
JSON object insertion order previously changed the same effective context's ID.

Local targeted checks passed: 19 workbench/workspace/bridge tests (two native tests
remain explicitly ignored in that default command), eight of which are public
lifecycle regressions; the observer startup/heartbeat test; and the public context
identity test both with GPUI feature unification and with standalone runtime.
All-target clippy for the three changed consumer crates passed with warnings denied.
Native evidence above is a separate declared subset, not an interpretation of
ignored tests as passes. The parent root's broader matrix covers remaining checks.

Original failures are retained. In particular, `bridge-negative-002` restored the
old bridge client and failed on **Reset dispatched before authoritative cleanup**.
The fixed client passes that same delayed native fixture. The first detached-child
case showed the missing token; the topic race showed A under B; the startup test
lost history before correction. The final public startup regression SIGKILLs its
controller process before Ready and reopens the interrupted historical record.
Historical recording tests retain `active: true` only as last observed, never as
current recording or an invented finalized-bag receipt.

The fresh recorder observer's truthful Ready at **5.80 seconds** demonstrates why
its initial budget is now 12 seconds. Its live heartbeat remains three seconds.
This does not qualify any release startup-time target. Failed harness attempts,
the original cold-start failure, stale retained-build rejection and the
mixed-feature context mismatch are preserved with their original messages.

The detached-child program's parent exits normally; required guardian escalation
may make the overall CLI outcome unsuccessful. Its acceptance claim is cleanup
and token hygiene. The old negative-control binary was not retained or hashed;
its restored client source and original failure output were retained. Final
binaries have exact hashes and are retained.

These results do not expand the accepted Phase 2 scope or establish signing,
independent Ubuntu LAN, general ROS/sensor breadth, or scientific-fidelity gates.

### Follow-up: real Clock recording and discovery waits

The final root run with `record_topics: ["/clock"]` retained a real 608-message
Clock bag but exposed an inspection bug: the reader decoded every record as
`std_msgs/msg/String`. Inspection now resolves each topic's declared recorded
message type and reports `type`, structured `fields`, and the native timestamp.
The existing String `data` field remains compatible. Missing native type support
and corrupt CDR still fail inspection; neither produces a fabricated successful
finalization receipt. `scripts/check-bag-types.py` exercises the CLI with a native
mixed String/Clock/IMU bag and both negative cases using the selected recorder
Python/environment. Original failed native bags and stderr are retained.

A separate native-driver failure watched a cached graph: `check-workbench`
requested graphs for 7.5 seconds, then waited without requesting new observations.
The actual root GUI subsequently discovered the native publisher after explicit
Refresh. Both workbench and simulation drivers now actively refresh throughout
their existing bounded validation wait (180 and 120 seconds respectively), and
write `*-discovery.json` with elapsed time, request count, matched result and the
actual final snapshot. These are validation budgets, not a discovery latency
qualification. Production discovery scope, middleware settings and observer
liveness deadlines are unchanged. The root supervisor also passed the existing
native ordinary-context check unchanged. Exact final rerun receipts follow in a
separate evidence supplement.

The bag API was checked against Context7 `/ros2/rosbag2` and the installed Jazzy
`rosbag2_py` stubs, including `SequentialReader.get_all_topics_and_types`,
`TopicMetadata`, and the native writer/reader interfaces.

Follow-up receipts at code `c68c344` are retained in
`.reference/phase2-recording-discovery-2026-10-18` (1,362 files, 162,021,839
bytes). Its verified `sha256-manifest.json` digest is
`b59e72f102a2fb973dda72236d2c5c4f5b39bf93b1d0612a1b51a63d8be51411`.
The original root failures, both pre-fix native recording failures, mixed-type
red/green and negative bags, source archive, new driver binaries and raw logs are
included. Installed ROS/Harmonic closures and colcon build caches are excluded;
selection/lock/artifact identities, installed custom interfaces and original logs
are retained.

The fixed domain-96 simulation passed with actual IMU discovery in 507 ms across
two submitted graph requests, native sample/pause/resume/reset/explicit restart,
and Stop/history. Its finalized native bag has 308 decoded Clock records and all
12 cleanup receipts are complete. The ordinary domain-95 controller also passed
with 252 ms/one request, real custom-message sampling, independent observer/peer
survival after Stop, and three complete cleanup receipts. That ordinary diagnostic
used a root supervisor path subsequently rebuilt by the parent: before/after
hashes differ and are disclosed in `diagnosis/provenance.json`; it is supporting
behavior evidence, not an independently pinned binary qualification. The fixed
simulation used unchanged retained task supervisor bytes. Final permanent-root
acceptance is recorded separately by the parent.

These observations establish successful native discovery in the tested runs,
not its transport-level timing cause or a new latency qualification. The original
self-only snapshots and timeouts remain failures. No production networking or
scope policy was changed to make them pass.
