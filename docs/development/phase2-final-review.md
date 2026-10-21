# Phase 2 final review corrections

Review baseline: `9d5799f`. This follow-up preserves the source-build/local-check
policy and the accepted Phase 2 boundary. It does not qualify deferred signing,
LAN interoperability, general ROS interfaces, sensors/assets, or scientific fidelity.

| Finding | Result | Public regression surface |
| --- | --- | --- |
| Workspace ownership marker lost across selected environment | Forward the inherited marker only into the live child environment; public command/context records remain token-free | `scripts/check-workspace-descendant.py`: real public CLI, fast double fork/setsid/exec, parent exits normally, daemon absent after guardian cleanup |
| Bridge supervisor exit mistaken for cleanup | Require the guardian/reaper's atomic `cleanup.json.complete`; preserve the original transport fault separately | `check-simulation` with supervisor SIGKILL; delayed-cleanup fault fixture adds one real signal-resistant owned descendant to an otherwise native ROS/Gazebo session |
| Obsolete topic preview paints under new selection | Correlate request ID, topic, type and context; queue latest selection; discard obsolete completion; UI guards and names the actual returned topic | `workbench_lifecycle::latest_topic_selection_requeues_and_never_accepts_an_obsolete_sample` |
| Stop closes independent workspace observer | Ordinary program Stop preserves observer/graph/context; owned simulation Stop invalidates its observer | Native `check-workbench` retains context and successfully refreshes graph after Stop |
| Startup interruption loses simulation history | Flush starting record before launch; coordinator uses fresh child evidence directory; reopened unfinished record stays historical/interrupted | Public controller child is SIGKILLed before Ready, then history is reopened |
| Preview does not describe upcoming execution | Reserve real build/run evidence paths and identities; resolve exact command/argv/cwd/environment before enabling Start; retry retains or replaces valid reservation | Native `check-workbench` compares previews against executed command metadata and verifies no operation directory before the action |
| Historical bag metadata looks live | Keep last-observed recording flags separately, clear current recording on finish/reload, and label parent identity/history in Recordings | Public live-active recording fixture then Stop without a finalization observation; no fabricated finalization receipt |
| Independently built consumers derive different context IDs | Recursively sorted object keys before hashing, independent of Cargo feature unification | Public `context::resolve` compared against an independent Python canonical serializer; run with and without GPUI feature unification; mixed-feature native supervisor/GUI driver proof |
| Cold native observer cannot reach Hello | Observer-only 12-second startup budget; truthful Hello follows actual imports/context/middleware validation; live heartbeat remains 3 seconds | Public protocol test covers ordinary worker timeout, initializing state, real Hello transition, live timeout, and bounded startup; fresh selected recorder native receipt |

The bridge cleanup fixture is explicitly test-only. `make-bridge-cleanup-fixture.py`
copies the adapters and pinned inputs, adds one inherited-token subprocess that
ignores shutdown signals, and selects the copy through the existing repository
configuration. ROS/Gazebo messages remain real. This makes the documented cleanup
schedule observable without weakening or adding fault controls to production
workers. The ordinary native case separately uses the unmodified adapters.

The three supervisor clients still serve different scene-ring, bridge-pump and
presentation lifecycles. A broad shared-client refactor would add unrelated risk to
this correction. The bridge's narrow cleanup boundary now consumes the existing
shared supervisor authority; duplication can be reconsidered with a separately
specified lifecycle interface.

Native commands (explicit selected installations; run from repository root):

```sh
cargo test --locked -p rosm-runtime --test observer_startup
cargo test --locked -p rosm-workbench --test workbench_lifecycle
cargo build --locked -p rosm-workbench --examples -p rosm-runtime --bin rosm-supervisor
ROSM_CHECK_BRIDGE_SUPERVISOR_DEATH=1 target/debug/examples/check-simulation /absolute/startup.json /absolute/simulation.json /absolute/new-evidence
python3 scripts/make-bridge-cleanup-fixture.py /absolute/startup.json /absolute/new-fixture
ROSM_CHECK_BRIDGE_SUPERVISOR_DEATH=1 target/debug/examples/check-simulation /absolute/new-fixture/startup.json /absolute/simulation.json /absolute/new-delayed-evidence
target/debug/examples/check-workbench /absolute/workspace /absolute/selection.json /absolute/workspace/src/package/program.py /absolute/rosm-supervisor /absolute/new-evidence
```

Original red tests, failed harness attempts, negative controls and final native
receipts are retained separately from build caches. An attempted macOS test that
suspended a process before orphaning its process group was rejected as a timing
proof: the OS delivered HUP/CONT and cleanup completed immediately. It was not
counted as evidence for deferred cleanup. Likewise, fixture configuration failures
are preserved rather than relabeled as product passes.
