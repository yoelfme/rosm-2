# Workbench bridge and sensor-preview validation

Two local native controller checks passed at clean revision
`236c510e8153e5b285882df88a21b145c6c10e2b` on macOS 27.0.1 arm64. No hosted CI,
signing credential or synthetic ROS/Gazebo implementation was used.

- `controller-bridge-004`: real native scene, actual typed bridge publication,
  exact coordinator ROS prefix/domain/run identity, graph discovery and a decoded
  **best-effort IMU** sample with source timestamp and verified publisher; observed
  pause/resume, camera/resize, bridge cleanup before reset, paused next generation,
  bridge remaining stopped until explicit Start, successful generation-2 restart,
  final Stop and preserved stopped history.
- `controller-reliable-001`: original arbitrary two-package workspace build,
  generated custom interface, owned Python publisher, native graph and a decoded
  **reliable custom-message** sample, Stop and historical reload.

Both sample receipts declare the actual preview policy: KEEP_LAST depth 1,
BEST_EFFORT reliability and VOLATILE durability. The preview deliberately accepts
loss; it does not change publisher QoS or promise complete stream delivery.
Before the change, `controller-bridge-003` discovered the best-effort IMU but its
reliable preview subscription timed out. That original failure is retained.
`controller-bridge-002` passed the earlier clock-only lifecycle check; attempt 001
was interrupted after relative evidence paths prevented the strict native clients
from starting. The driver now resolves its input/output paths absolutely.

The four public lifecycle regressions exercise stop-before-ready, success followed
by invalidation/stop and final history, invalidation followed by late success
without a Stop, and UI snapshots while measurement storage is blocked by a FIFO.
Restoring the old mutex-across-write behavior makes the FIFO regression fail; that
negative-control log is retained. Existing history/state tests also passed, as did
`cargo clippy --locked -p rosm-workbench --all-targets -- -D warnings`.

Reproduce with the source-built examples and explicit native paths:

```sh
cargo build --locked -p rosm-workbench --examples -p rosm-runtime --bin rosm-supervisor
./target/debug/examples/check-simulation /absolute/startup.json /absolute/simulation.json /new/bridge-evidence
./target/debug/examples/check-workbench /absolute/workspace /absolute/selection.json /absolute/program.py /absolute/rosm-supervisor /new/workspace-evidence
cargo test --locked -p rosm-workbench --tests
```

The bridge proof uses `workers/bridge/world.sdf` and the declared mappings in
`workers/bridge/mappings.json`, preserving their original best-effort IMU QoS.
Startup selects `bridge_native`, `bridge_mappings`, `scene_native`, repository and
supervisor paths. The separate `rosm-workbench` binary preserves the Phase 1
relocatable `rosm` launcher name.

Original inputs, results, worker output, native observations and exact executable
hashes are retained under
`.reference/phase2-workspace-2026-10-18/controller-integration/` and covered by its
parent SHA-256 manifest. Build caches are excluded. The real GUI walkthrough and
VoiceOver/keyboard review remain separate from these shared-controller checks.

The QoS API was checked through Context7 against the
[canonical rclpy QoS reference](https://github.com/ros2/rclpy/blob/rolling/_autodocs/api-reference/qos.md)
and verified against `rclpy/qos.py` in the exact pinned recorder closure. Its native
compatibility checker returned OK for both reliability modes when automatic
liveliness was explicitly resolved for that check; the two native message receipts
above establish actual behavior with the selected runtime's defaults.
