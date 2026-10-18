# Native scene stream

`rosm-scene` implements the bounded primitive-scene increment of issue #51. The
Rust/GPUI process loads no Gazebo library. `SceneSession` launches a Python adapter
and native renderer under the existing supervisor/guardian/reaper. The renderer
connects to an explicitly selected existing world and partition; it never starts,
pauses, resets, or otherwise changes physics or sensor cameras.

## Build and check

Use the separate installed prefix matching `runtime-inputs/harmonic/pixi.lock`.
No packages are installed and no shell profiles or global interpreters change.

```sh
export ROSM_HARMONIC_PREFIX=/absolute/path/to/harmonic/.pixi/envs/default
"$ROSM_HARMONIC_PREFIX/bin/cmake" -S workers/scene -B target/scene-native -G Ninja \
  -DCMAKE_MAKE_PROGRAM="$ROSM_HARMONIC_PREFIX/bin/ninja" \
  -DCMAKE_PREFIX_PATH="$ROSM_HARMONIC_PREFIX"
"$ROSM_HARMONIC_PREFIX/bin/cmake" --build target/scene-native
# Build harmonic-native as described in harmonic.md.
export ROSM_HARMONIC_NATIVE="$PWD/target/harmonic-native/harmonic-native"
export ROSM_SCENE_NATIVE="$PWD/target/scene-native/scene-native"
cargo build --locked --workspace
cargo test --locked -p rosm-scene --test native -- --ignored --nocapture
```

The native test runs camera/transform/sensor-pose preservation, three-slot lease
saturation, and selected-renderer SIGKILL cases. It verifies duplicate-release
and resize-with-live-lease rejection and byte stability while all slots are leased.
The native test is explicitly ignored in portable tests; a skip is not a pass.
`workers/scene/check.py` starts a separate supervised physics world and exercises
`rosm-scene check CONFIG.json`. Each output directory is new. Its original worker
logs, native payload hashes, physics events, frame descriptor/hash, raw first BGRA
frame, and assertions remain under `target/scene-evidence/`.

## Public boundary

`SceneConfig` selects absolute supervisor, native adapter, Harmonic prefix,
repository and new evidence paths; full context/run identity; Gazebo partition
and world name; initial width/height. World names currently accept ASCII letters,
digits and underscores. The selected world must expose SceneBroadcaster's scene
service and pose topic. The library's blocking bounded methods belong on a GUI
backend thread, never its render thread. Startup has a separate 10-second native
initialization deadline; ordinary requests allow 2 seconds.

`SceneSession::frame` returns an optional `OwnedFrame` with BGRA pixels and a
validated `FrameDescriptor`. `command` accepts orbit, pan, zoom, focus, pick,
resize, visibility and camera reset intents. Picking uses normalized coordinates
and the displayed frame sequence; the last four acquired camera/pose snapshots are retained, and evicted picks are explicitly marked stale. Resize, visibility changes and camera reset clear this history. `scene`
returns actual IDs, names, hierarchy, world poses and declared sensor extrinsics
from the native source.
`stop` requests owned shutdown; dropping the session closes its ownership pipe
and a waiter reaps the supervisor. Process escalation stays with the existing
birth-identity cleanup authority. Any observed worker loss invalidates live data;
callers must clear live presentation on an error, retaining old frames only as
history. Reset requires closing this generation and explicitly opening the new
run generation after the reset coordinator confirms it.

`rosm-scene serve CONFIG.json` exposes the same seam as JSONL: `scene`, `frame`,
`camera` with serialized `CameraCommand` arguments, and `stop`. CLI frame results
contain descriptors and hashes; bulk pixels never appear in JSON.

## Ownership and bounds

The initial ring has exactly three POSIX shared-memory slots, each sized for
1920 x 1080 x 4 bytes (24,883,200 logical bytes total). macOS may round its backing
object to a page boundary. The name uses exclusive creation and mode 0600 and is
unlinked once both peers have mapped it. A producer descriptor grants an explicit
slot/lease. No leased slot can be overwritten. The consumer validates protocol,
slot, sequence, run/size generation, dimensions, tight stride, byte length, BGRA8,
sRGB and opaque alpha before copying. It releases the lease only after the
immutable owned copy exists. GPUI owns that copy through presentation.

Ready frames are superseded rather than queued indefinitely. Drops are visible.
Resize drains leases, invalidates ready frames, and advances size generation.
Hidden or zero-size views suspend capture. Scene metadata is limited to 512
entities, hierarchy depth 32, and 60 KB per response; input/control queues are
bounded. Picking retains bounded transform snapshots associated with the acquired
frame so newer world poses cannot be mislabeled as the displayed frame.

The adapter forwards the user's actual existing `HOME` because the selected
upstream Ogre package writes its normal `~/.gz/rendering/ogre2.log`. It does not
redirect or rewrite HOME. Explicit `OGRE2_RESOURCE_PATH` and
`GZ_RENDERING_RESOURCE_PATH` select this prefix's resources; the preserved package
can report a failed compiled default path before the explicit path succeeds.
Native library console output is separated from protocol stdout and retained.

## Declared scope and evidence limits

Geometry and hierarchy come from `/world/<name>/scene/info`, with live relative
poses from `/world/<name>/pose/info`. Periodic full snapshots detect creation,
deletion and world loss even when physics is paused. The renderer does not parse
or independently reinterpret a source SDF. This increment supports box, sphere,
cylinder and Z-normal plane visuals with ordinary color materials and ambient
illumination. Meshes, PBR/scripts/normal maps, lights and live geometry/material or
hierarchy mutation produce explicit unsupported diagnostics. These limits are
visible failures, not replacement geometry. Broader accepted asset support stays
in the later generic-simulation work.

Capture timestamps and frame/drop counters are measurement hooks, not release
performance qualification. The preview ring is separate from physics, ROS
messages, sensor delivery and recording. The fixed sensor in the check world verifies
unchanged authoritative extrinsics; it does not claim generated sensor images. This increment does not claim a typed
ROS–Harmonic bridge, sensor fidelity, LAN interoperability or signed distribution.

The implementation was checked against the installed gz-rendering 8.2.2 and
Gazebo message headers and the upstream [SceneBroadcaster architecture](https://gazebosim.org/docs/harmonic/architecture/)
and [Ogre2 renderer source](https://github.com/gazebosim/gz-rendering/blob/gz-rendering8/ogre2/src/Ogre2RenderEngine.cc).
