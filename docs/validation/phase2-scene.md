# Phase 2 native scene evidence

Issue [#51](https://github.com/yoelfme/rosm-2/issues/51) implements the declared
primitive native scene slice. The native suite ran on source revision
`b964795` (scene implementation `637ebe1`), then integrated unchanged at
`e4dda33dffd0e0a7a5a8e969966b78aaa04ca584`.

The native test passed all three cases: actual rendering/camera/live transforms,
lease saturation, and selected-renderer SIGKILL. The first case verified actual
entity picking, a native falling body's changed world pose, unchanged declared
sensor extrinsics, hidden/zero-size capture suspension, size generations and slow
consumer drop reporting. The second held all three native leases and verified
byte stability, an empty fourth acquire, resize rejection until drain and
rejection of a duplicate release. The third observed live-data invalidation after
killing the selected owned renderer. Both portable descriptor tests passed;
Clippy and input-provenance checks passed. The portable native-test skip was
separately executed, never counted as a pass by itself.

Reproduction commands and the supported/unsupported scene features are in
[the development guide](../development/scene.md). The final invocation was:

```sh
ROSM_HARMONIC_PREFIX=<selected-locked-prefix> \
ROSM_HARMONIC_NATIVE=<built-harmonic-native> \
ROSM_SCENE_NATIVE=<built-scene-native> \
cargo test --locked -p rosm-scene --test native -- --ignored --nocapture
```

The sealed local archive is
`.reference/phase2-scene-2026-10-18/evidence.tar.gz`, SHA-256
`41721b915a57396a82a7aab7be15b1b15e6d1bbe2c1bc888144996567fa7a3c5`.
Its manifest identifies 540 retained files, including exact source snapshots,
native and Rust binary hashes, original invocation logs, supervisor ownership
journals, real frame bytes and descriptors, and successful and failed attempts.
Build caches are excluded. The failures retain cold-start timeout, macOS backing
size rounding, native resource initialization, and the test harness's ARM64
variadic-call correction; none was rewritten as an original success.

This is local implementation evidence. It does not qualify generic assets,
lights/PBR/meshes, generated sensor images, ROS/Harmonic bridging, independent
LAN, signed distribution or release presentation performance. Camera commands
never become simulation control, and the preview ring is not a sensor/recording
transport.

The presented-frame picking correction at `dcee8e9` retains four bounded acquired
camera/pose snapshots. Its native regression first failed with the previous
single-frame cache, then passed: two newer acquisitions preserve the displayed
frame's hit, while four newer acquisitions evict it and return stale. Both runs,
source and binary hashes are sealed separately at
`.reference/phase2-scene-picking-2026-10-18/evidence.tar.gz`, SHA-256
`4b4b00a6617b5425aabd74364cd5957e29cc5a8a549fcc3e9121f6a554479d91`.
The original scene archive above remains unchanged.
