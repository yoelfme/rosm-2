# Phase 2 typed bridge evidence

Issue [#56](https://github.com/yoelfme/rosm-2/issues/56) implements explicit native
Clock, PoseStamped, Imu and body-frame Twist mappings across isolated Jazzy and
Harmonic adapters. Implementation `55b819b` was integrated at `d330e76`; lifecycle
correction `447d4fc` additionally confirms cleanup after a transport fault.

The full five-case native suite passed at both `d330e76` and `447d4fc` (final run:
102.42 seconds). An ordinary external ROS node commanded a real native
VelocityControl body and received native simulation clock, changed model pose and
actual IMU angular velocity. The assertions require repeated samples, more than
0.3 m observed model movement, commanded 0.25 rad/s angular response within 0.02,
unchanged declared frame IDs and nondecreasing native stamps. The remaining cases
verified owned native-adapter SIGKILL, explicit reliable IMU queue saturation,
stale run-generation rejection and malformed IMU vector rejection by the actual
ROS worker. After SIGKILL, stop confirmed cleanup while preserving the fault; the
external ROS node continued running. Portable mapping validation, Clippy, format,
Python syntax and preserved-input checks passed. The ignored native test was
explicitly executed; its portable skip was never counted as a pass.

The final command was:

```sh
ROSM_ROS_PREFIX=<selected-locked-Jazzy-prefix> \
ROSM_HARMONIC_PREFIX=<selected-locked-Harmonic-prefix> \
ROSM_HARMONIC_NATIVE=<built-harmonic-native> \
ROSM_BRIDGE_NATIVE=<built-bridge-native> \
cargo test --locked -p rosm-bridge --test native -- --ignored --nocapture
```

Build instructions, mapping schemas, QoS, ownership and limitations are in
[the bridge development guide](../development/bridge.md).

The sealed local archive is
`.reference/phase2-bridge-2026-10-18/evidence.tar.gz`, SHA-256
`73108296fdfe6fafead192a3dc12970876bd32062c579caa26c00f6a4df174ee`.
Its manifest identifies 1,473 retained files, including source snapshots for both
pinned suites, native/Rust binary hashes, original invocations and supervision
journals, ordinary ROS peer observations, 16 successful runs and four original
failed runs. Failures retain the initial ROS endpoint deadline, early-exit error
reporting race, cold ROS import handshake deadline and stop-after-fault
regression. The portable red mapping check is also retained. Build caches and
installed native prefixes are excluded; original failed attempts are unchanged.

This is local same-host implementation evidence for the declared four schemas.
It does not qualify independent LAN interoperability, generic ROS type bridging,
bulk image/depth/point-cloud delivery, recording loss guarantees, arbitrary frame
conversion or release performance. Best-effort drops remain visible counters;
reliable queue saturation is an explicit fault. Camera preview loss policies do
not govern this separate typed path.
