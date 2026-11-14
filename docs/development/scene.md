# Native scene stream

`rosm-scene` implements the bounded primitive-scene increment of issue #51. The
Rust/GPUI process loads no Gazebo library. `SceneSession` launches a Python adapter
and native renderer under the existing supervisor/guardian/reaper. The renderer
connects to an explicitly selected existing world and partition; it never starts,
pauses, resets, or otherwise changes physics or sensor cameras.

## Build and check

Use the separate installed prefix matching `runtime-inputs/harmonic/pixi.lock`.
No packages are installed and no shell profiles or global interpreters change.

`python3 scripts/build-natives.py` runs this build, with the other two
workers, into `target/debug` beside `rosm2-app` (#236; see
[workbench.md](workbench.md)). By hand, the same build is:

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
saturation, selected-renderer SIGKILL, and the `meshes` and `burger` cases
(`ROSM_RESOURCE_PATH` selects the models folder for `burger`). It verifies duplicate-release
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
validated `FrameDescriptor`. `command` accepts orbit, pan, zoom, focus, follow, pick,
resize, visibility and camera reset intents. Picking uses normalized coordinates
and the displayed frame sequence; the last four acquired camera/pose snapshots are retained, and evicted picks are explicitly marked stale. Resize, visibility changes and camera reset clear this history. `scene`
returns actual IDs, names, hierarchy, world poses and declared sensor extrinsics
from the native source, plus the camera position and the followed entity
(`following`, null when none).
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
or independently reinterpret a source SDF: it renders what the simulator reports
and resolves only the mesh URIs the simulator reports. Live geometry/material or
hierarchy mutation and unknown geometry types produce explicit unsupported errors.
These limits are visible failures, not replacement geometry.

## Supported features and diagnostics

Geometry: box, sphere, cylinder, Z-normal plane and mesh visuals. A mesh is
loaded by gz-common's loaders (STL, DAE, OBJ as they support them) through a
gz-rendering `MeshDescriptor`; `scale` applies, and `submesh` and
`center_submesh` are passed on. A mesh URI is resolved by `workers/scene/resolve.hh`
through the list in the worker's `GZ_SIM_RESOURCE_PATH`, which is the list the
coordinator launched the server with (`SceneConfig::resource_paths`, from the
coordinator's `scene_connection`; a `scene_connection` without the list refuses
the scene session): `model://authority/path`, any other
`scheme://authority/path` such as `package://` (#338), and a relative path
are searched under each entry in order, as gz-common's `FindFileURI` does, `file://` and an absolute path name the
file. The lookups never throw. The resolved path is logged once per URI in the worker's stderr. The
server reports the mesh of an `<include>`d model as the absolute path it
resolved, and the mesh of a spawned model as its URI verbatim (`model://`, or
`package://` in the nav2 TurtleBot3 SDF, which resolves through the
`<ros_prefix>/share` entry its spawn launch file appends); the resolver takes
all of them.

Materials: plain colour (`ambient`, `diffuse`, `specular`, `emissive`,
transparency) as the visual reports it; a mesh without a material keeps its own
colours. A `pbr`, `script` or `normal_map` material falls back to the plain
colour and is named in the diagnostics.

Lights: `directional`, `point` and `spot` lights of the world and of links, with
their pose, `diffuse`, `specular`, `attenuation` (constant, linear, quadratic,
range), `direction`, `cast_shadows` and the spot cone; shadows are what
gz-rendering's Ogre2 gives by default for a shadow-casting light. The world's
`<scene>` `ambient` and `background` set the scene's ambient light and
background colour.

The `scene` state carries a `diagnostics` list of strings, one per feature an
entity shows approximately or not at all. The entity stays in the tree and keeps
its pose; a diagnostic is never a worker exit. The window appends them, counted,
to the Scene view's status line, and the run record stores them as
`scene_diagnostics`. The list holds at most 32 entries, then one entry counts the
rest: the state rides one 64 KiB response line.

| Diagnostic | When |
| --- | --- |
| `{entity}: mesh {uri} not found` | no entry of the resource path list holds the mesh, or a searched (`scheme://` or relative) URI has a `..` segment, which would leave the roots (an absolute path with `..` names its file, #314); the entity is undrawn |
| `{entity}: mesh {uri} not loaded` | gz-common's loader rejected the file; the entity is undrawn |
| `{entity}: material {feature} not rendered` | the material carries `pbr`, `script` or `normal_map`; the plain colour is drawn |
| `scene sync: {error}` | a filesystem fault (an unreadable resource root, a symlink loop) during a periodic scene sync; the entities keep their last state |
| `and {n} more` | the 33rd and later diagnostics, counted |

Not drawn, as decided in #183: textures, PBR shading, normal maps, skyboxes,
heightmaps, polylines and sensor cameras.

`workers/scene/meshes.sdf` and `burger.sdf` are the fixture worlds of the
ignored native cases `meshes` (a binary STL cube from `model://cube` under
`workers/scene/fixtures`, a directional sun and a PBR box: the centre pixel is
lit, the pick at the centre is the mesh and the PBR box is the one diagnostic)
and `burger` (the TurtleBot3 Burger by `model://turtlebot3_burger`, with
`--resource-path` naming the example environment's `turtlebot3_gazebo/models`
folder: its four mesh visuals are in the tree with no diagnostic). The cube is a
binary STL because gz-common's ASCII STL reader gave the side faces unlit normals
in Ogre2 on this Mac.

Capture timestamps and frame/drop counters are measurement hooks, not release
performance qualification. The preview ring is separate from physics, ROS
messages, sensor delivery and recording. The fixed sensor in the check world verifies
unchanged authoritative extrinsics; it does not claim generated sensor images. This increment does not claim a typed
ROS–Harmonic bridge, sensor fidelity, LAN interoperability or signed distribution.

The implementation was checked against the installed gz-rendering 8.2.2 and
Gazebo message headers and the upstream [SceneBroadcaster architecture](https://gazebosim.org/docs/harmonic/architecture/)
and [Ogre2 renderer source](https://github.com/gazebosim/gz-rendering/blob/gz-rendering8/ogre2/src/Ogre2RenderEngine.cc).
