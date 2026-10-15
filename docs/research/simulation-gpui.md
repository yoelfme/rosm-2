# Native TurtleBot3 simulation and GPUI integration

Research date: 2026-10-14. Resolves the evidence question in **Investigate native TurtleBot3 simulation and GPUI integration**; it does not select an architecture. No simulator, GPUI application, prototype, build, installation, or performance experiment was run.

## Finding

There are two credible paths to investigate: keep a native Gazebo backend and replace its user interface, or implement a deliberately bounded planar simulator in Rust. The first retains much more of the course's assets and plugin behavior but inherits substantial native dependencies and an unverified macOS rendering/runtime combination. The second fits the visible geometry and FSM exercise, but would constitute a new simulator with explicit fidelity limits. A replaceable backend boundary can accommodate either; it does not itself implement simulator or ROS compatibility.

GPUI supplies a native UI and drawing primitives. It does not establish that a physics engine, ROS runtime, SDF/plugin loader, or Gazebo viewport can be embedded. Its current CoreVideo surface implementation has a restrictive pixel-format requirement that makes a generic external-renderer integration an experiment, not an established feature. The following evidence separates these concerns.

## Sources and version discipline

- Course snapshot: [`Invimann/robotica-PIA@2f01664321ba9a90516ee93c12f6a9afd1acead8`, `fsm_demo`](https://github.com/Invimann/robotica-PIA/tree/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo).
- Burger asset inspected: [`ROBOTIS-GIT/turtlebot3_simulations` Jazzy branch at `45633014a14e8f438495b532a723e4ad45cbbd31`](https://github.com/ROBOTIS-GIT/turtlebot3_simulations/blob/45633014a14e8f438495b532a723e4ad45cbbd31/turtlebot3_gazebo/models/turtlebot3_burger/model.sdf). **This is an inspected upstream candidate, not proof of the model version installed by the course or user.** The launcher resolves installed package assets without pinning their revision.
- GPUI source inspected: [`zed-industries/zed@3e145061d861ed32bb6a08dad7b03f2b5e455ad8`](https://github.com/zed-industries/zed/tree/3e145061d861ed32bb6a08dad7b03f2b5e455ad8/crates/gpui).
- Gazebo rendering source inspected: [`gz-rendering8@075186adce4a6a8b17258ee73dbecb08d787fada`](https://github.com/gazebosim/gz-rendering/tree/075186adce4a6a8b17258ee73dbecb08d787fada). Homebrew formula snapshot: [`osrf/homebrew-simulation@b4ddc90d05250658c1bd53f3b8a83c43de5952d6`](https://github.com/osrf/homebrew-simulation/tree/b4ddc90d05250658c1bd53f3b8a83c43de5952d6/Formula).

Context7 was consulted using `library` then `docs` for GPUI (`/websites/rs_gpui`) and Gazebo (`/gazebosim/docs`), two commands per question. It established useful entry points, but indexed GPUI examples use older surface/platform APIs than current upstream. Accordingly, API-specific conclusions below cite pinned primary source. Live Harmonic documentation is cited separately from source snapshots; neither is runtime verification on the local M4 Max/macOS 27.0.1.

## What the first lab actually asks of a simulator

**Facts from the course:** the Python node consumes `/scan`, publishes `/cmd_vel`, uses a 0.1-second timer and the node clock, and deliberately leaves exercise TODOs. Its comments expect 360 scan samples, forward rays wrapping around index zero, and infinity for no return. Platform acceptance must not mistake the incomplete student scaffold for a working reference controller. [Python exercise](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/fsm_demo/fsm_demo_node.py)

The launcher resolves `fsm_demo`, `ros_gz_sim`, `turtlebot3_gazebo`, and `turtlebot3_description` through the ament package index. It includes `gz_sim.launch.py`, spawns the Burger SDF after a three-second delay, starts `robot_state_publisher` with a separately loaded URDF, and runs `ros_gz_bridge`. It overwrites `GZ_SIM_RESOURCE_PATH` with the installed TB3 models path. Preserving student Python source alone therefore does not preserve this launcher. [Course launcher](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/launch/sim.launch.py)

| Interface | Course direction and type | Required meaning to preserve or explicitly qualify |
|---|---|---|
| `/cmd_vel` | ROS → simulator, `geometry_msgs/msg/Twist` | Forward/backward `linear.x`; counterclockwise positive `angular.z`; command hold, stop, and acceleration semantics must be specified. |
| `/scan` | Simulator → ROS, `sensor_msgs/msg/LaserScan` | Correct orientation, count, angle metadata, valid ranges, no-return values, frame, timestamps, update cadence, and chosen sensor QoS. |
| `/clock` | Simulator → ROS, `rosgraph_msgs/msg/Clock` | Simulated time drives ROS timers and durations when `use_sim_time` is enabled; pause/reset behavior must be defined. |
| `/odom` | Simulator → ROS, `nav_msgs/msg/Odometry` | Debugging output in the supplied launch, including frame and timestamp consistency. |
| `/tf` | Simulator → ROS, `tf2_msgs/msg/TFMessage` | Debugging transforms; the launch also starts a URDF-based state publisher. |

Topic/type/direction facts come from the [bridge arguments](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/launch/sim.launch.py). The last column is an inferred acceptance checklist, not an already agreed contract. The launch calls `/odom` and `/tf` useful debugging extras. It does **not** bridge `/joint_states`, despite the inspected Burger model publishing Gazebo joint states; complete animated URDF joint visualization needs investigation. The launch comment mentioning `map→odom` must not be treated as proof that a localization node publishes that transform.

### The three worlds are small and planar

All three SDF 1.9 worlds contain a 100 × 100 metre ground plane and explicitly load Physics, UserCommands, SceneBroadcaster, and Sensors systems. Sensors explicitly selects `ogre2`. Collision and visual geometry for the course obstacles are matching boxes. They do not require arbitrary terrain, articulated obstacles, cameras, or imported world meshes. [Empty world](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/worlds/empty.sdf), [obstacles world](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/worlds/obstacles.sdf), [corridor world](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/worlds/corridor.sdf)

| World | Actual geometry relevant to a top view |
|---|---|
| Empty | Ground only. |
| Obstacles | Five 0.5-metre cubes, centered in XY at `(1.5, 0)`, `(-1.5, 1.2)`, `(1, 2)`, `(2.5, -1.5)`, `(0.5, -2)`. |
| Corridor | Four walls, 0.5 metres high; interior approximately `x ∈ [-1, 5]`, `y ∈ [-1.5, 1.5]`. Spawn is at `(0, 0)`, not the arena center. |

The source links above own these numerical facts. **Inference:** a planar rigid footprint, planar differential-drive motion, static rectangle collisions, and a ray-cast lidar are enough to represent the visible task structure. That does not prove equivalent trajectories, contacts, or scans.

### Burger details that a simplified engine would otherwise hide

The inspected upstream SDF configures wheel separation `0.160 m`, radius `0.033 m`, maximum linear acceleration `1.0`, odometry publication at `30 Hz`, and the `DiffDrive` and `JointStatePublisher` systems. Its lidar is `gpu_lidar`, publishes `scan` at `5 Hz`, names `base_scan`, uses 360 samples over `0..6.28` radians, ranges `0.12..3.5 m`, range resolution `0.015`, and Gaussian noise with standard deviation `0.01`. It also contains an IMU, wheel joints, contact/friction/inertia properties, and STL visual assets with `0.001` scale. [Pinned Burger SDF](https://github.com/ROBOTIS-GIT/turtlebot3_simulations/blob/45633014a14e8f438495b532a723e4ad45cbbd31/turtlebot3_gazebo/models/turtlebot3_burger/model.sdf)

**Consequences inferred from those facts:** do not silently use exact one-degree rays, zero noise, instantaneous velocity changes, or a sensor at the footprint origin while claiming asset fidelity. Resolve sensor/link/joint transforms correctly. A 10 Hz controller consumes a 5 Hz sensor, so repeated samples are expected. GUI frame rate must not become the simulation clock or sensor rate. The IMU and joint state channels are not consumed by this FSM, so reproducing them is a separate scope decision. A planar surrogate must state whether contacts, noise, wheel slip, acceleration, and sensor transforms are approximated, disabled, or reproduced.

## Native Gazebo: supported direction, unverified combination

Gazebo Harmonic has a documented Homebrew macOS installation and server path; calling all Gazebo use on macOS impossible would be incorrect. Its support page calls macOS and ARM best-effort. The macOS getting-started instructions require separate server and GUI processes and warn that some GUI interactions/plugins are unstable. The installation page names older macOS releases, not this host. [macOS installation](https://gazebosim.org/docs/harmonic/install_osx/), [support policy](https://gazebosim.org/docs/harmonic/install/), [macOS process/GUI instructions](https://gazebosim.org/docs/harmonic/getstarted/#macos)

The course launcher passes `-r <world>` rather than the documented macOS split-process invocation. A GPUI-controlled server would likely need launcher adaptation. Also, server-only is **not** rendering-free for this lab: the world explicitly requests Ogre2 Sensors and the robot requests GPU lidar. Replacing the visible GUI does not eliminate the sensor renderer. [Course launcher](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/launch/sim.launch.py), [world sensor configuration](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/worlds/empty.sdf), [Burger lidar](https://github.com/ROBOTIS-GIT/turtlebot3_simulations/blob/45633014a14e8f438495b532a723e4ad45cbbd31/turtlebot3_gazebo/models/turtlebot3_burger/model.sdf)

The inspected `gz-rendering8` source contains Metal renderer selection and Metal resources. This rules out concluding that Harmonic is necessarily blocked by macOS OpenGL alone. It does **not** establish that the exact Homebrew binaries, Ogre build, Sensors system, and Burger GPU lidar work together. [Ogre2 render engine implementation](https://github.com/gazebosim/gz-rendering/blob/075186adce4a6a8b17258ee73dbecb08d787fada/ogre2/src/Ogre2RenderEngine.cc)

The inspected Homebrew formulas use `gz-sim8`, `gz-rendering8`, Ogre, Qt, Python, Ruby, and other native packages. They also contain a scheduled `2027-01-10` deprecation related to FreeImage. This is a reproducibility/maintenance risk to investigate, not a prediction that Gazebo itself reaches end of life then. Formula tests demonstrate their intended linkage/basic-server checks, not successful execution of this course on this Mac. [Harmonic formula](https://github.com/osrf/homebrew-simulation/blob/b4ddc90d05250658c1bd53f3b8a83c43de5952d6/Formula/gz-harmonic.rb), [simulation formula](https://github.com/osrf/homebrew-simulation/blob/b4ddc90d05250658c1bd53f3b8a83c43de5952d6/Formula/gz-sim8.rb), [rendering formula](https://github.com/osrf/homebrew-simulation/blob/b4ddc90d05250658c1bd53f3b8a83c43de5952d6/Formula/gz-rendering8.rb)

## What GPUI can and cannot establish here

The current README describes a pre-1.0 framework with breaking changes, Metal rendering on macOS, Xcode requirements, and a separate platform initialization path. The current macOS platform configuration needs font rasterization support. Freeze a known working revision before a feasibility prototype; do not mix current source with older indexed snippets. [Pinned GPUI README](https://github.com/zed-industries/zed/blob/3e145061d861ed32bb6a08dad7b03f2b5e455ad8/crates/gpui/README.md)

| Need | Verified API/source | Consequence, still requiring an experiment |
|---|---|---|
| Interactive top view | `canvas` gives prepaint/paint callbacks into the window's low-level drawing API. | A world outline, robot footprint, rays, and trajectory can be rendered directly without a separate 3D engine. Pan/zoom, picking, scale, and controls remain application work. |
| Keep UI responsive | Foreground tasks run on the main thread; background executor accepts `Send` futures. | Simulation and process/ROS work should not block UI callbacks. An executor is not a deterministic physics scheduler. |
| Display external imagery | `surface` accepts a retained CoreVideo pixel buffer on Apple platforms. | No evidence found of a turnkey Gazebo Qt widget embedding adapter or arbitrary external Metal texture API. |
| Pixel format | Current Metal `draw_surfaces` asserts `kCVPixelFormatType_420YpCbCr8BiPlanarFullRange`, then makes per-plane Metal textures. | Do not hand it arbitrary BGRA renderer output. Format conversion, buffer ownership, synchronization, resize, color accuracy, and transfer cost need validation. |

Sources: [canvas](https://github.com/zed-industries/zed/blob/3e145061d861ed32bb6a08dad7b03f2b5e455ad8/crates/gpui/src/elements/canvas.rs), [executors](https://github.com/zed-industries/zed/blob/3e145061d861ed32bb6a08dad7b03f2b5e455ad8/crates/gpui/src/executor.rs), [surface element](https://github.com/zed-industries/zed/blob/3e145061d861ed32bb6a08dad7b03f2b5e455ad8/crates/gpui/src/elements/surface.rs), [Metal implementation](https://github.com/zed-industries/zed/blob/3e145061d861ed32bb6a08dad7b03f2b5e455ad8/crates/gpui_apple/src/metal_renderer.rs).

**Inference:** showing simulator state in a GPUI canvas and displaying the original Gazebo 3D rendering are separate products. A top view can accompany native Gazebo without embedding its renderer. A full 3D viewport additionally needs scene/mesh loading, camera and picking semantics, rendering, and an image/compositing bridge. GPUI alone supplies neither physics nor sensor generation. No separate Rust physics, 3D renderer, or SDF parser has been selected or validated in this report.

## Alternatives and the fidelity each gives up

| Option | Retains | Gives up or adds | Evidence gate |
|---|---|---|---|
| Native Gazebo backend; GPUI front end | Best opportunity to retain course SDF, Burger model, native plugins, physics/sensor behavior, and ROS bridge. | Existing C++/native stack remains. Launcher likely changes. GPUI top view is extra implementation; original 3D embedding is another integration project. | Exact native server + GPU lidar + bridge must work on the target Mac before architecture commitment. |
| Bounded Rust planar simulator; GPUI canvas | Exercise geometry, differential motion, range sensing, ROS message contract if implemented correctly. | No general SDF/plugin compatibility; reduced physical realism; new sensor/noise/contact/time semantics and validation burden. Cannot run the original Gazebo launch unchanged. | Agree tolerances and permitted adaptations; compare observable traces against a pinned reference. |
| Replaceable backend boundary | A common UI/control vocabulary while preserving choice of engine. | Adds adapter/testing work; does not make engines equivalent or make Python compatible. A second backend can remain deferred. | Agree capability reporting and state/time/error contracts, then demonstrate one actual backend. |

The table is architectural inference, not a selection. Candidate boundary responsibilities are world/robot identity, start/stop/pause/reset, simulation-time state, robot pose/scan snapshots, diagnostics, and capability reporting. Keep ROS message/executor semantics separate from UI repainting and simulator management. Expose unsupported capabilities explicitly instead of silently approximating arbitrary plugins. Exact wire schema, process isolation, language bindings, and engine choice remain decisions for the architecture ticket.

## Distribution and licenses

GPUI's manifest identifies Apache-2.0. Zed's overall application has other licenses; selecting GPUI does not authorize treating every Zed editor component as Apache-licensed. The course package and inspected TurtleBot3 simulation repository contain Apache-2.0 licenses; inspected Gazebo formulas identify the same license for their own packages. Preserve applicable license/notice information and audit the actual copied asset files and resolved dependencies before redistribution. Repository-level licensing is not a completed transitive asset/license audit. [GPUI manifest](https://github.com/zed-industries/zed/blob/3e145061d861ed32bb6a08dad7b03f2b5e455ad8/crates/gpui/Cargo.toml), [Zed license overview](https://zed.dev/software-overview), [course license](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/LICENSE), [TurtleBot3 simulations license](https://github.com/ROBOTIS-GIT/turtlebot3_simulations/blob/45633014a14e8f438495b532a723e4ad45cbbd31/LICENSE)

**Delivery implication:** a GPUI executable is not a demonstrated self-contained classroom installer. A native Gazebo route needs a decision between externally provisioned dependencies and bundling their binaries, plugins, resources, and licenses; the Python/ROS runtime is another packaging concern. For normal Developer-ID distribution, Apple documents signing, hardened runtime, and notarization requirements. Test the resulting bundle on a clean Mac with no developer environment. This report neither signs nor chooses a distribution channel. [Apple notarization requirements](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), [Apple packaging/testing guidance](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution)

## Small feasibility experiments to specify next

These are proposed follow-up investigations, not authorized implementation in this research ticket. Numeric performance targets remain to be agreed with the user.

1. **Native lidar proof:** on the target Mac, pin Gazebo, Ogre/rendering, Burger model, and bridge versions; load the course empty and obstacles worlds server-only, spawn Burger, observe scans and a commanded motion. Pass only if actual nonempty scans have consistent timestamps/ranges and movement updates them; inspect renderer/plugin failures. A running server without lidar fails this gate. Record every launcher/configuration change.
2. **Original launch audit:** in a known working Jazzy/Harmonic reference environment, record the exact installed assets, topic types/QoS, sensor cadence, frame tree, time behavior, and process lifecycle for all three worlds. Distinguish scaffold execution from an approved completed reference controller. This creates the oracle for the macOS port.
3. **GPUI state viewport:** with fixed recorded robot/scan snapshots, draw a top view, pan/zoom and resize while background data arrives. Check resource cleanup and responsiveness separately from simulator performance. This tests the minimum useful UI without conflating it with 3D integration.
4. **External image viewport, only if needed:** show a small external-renderer frame through a supported GPUI image/surface path. Verify format, color, resize, ownership, synchronization and copies before attempting Gazebo integration. Reject any assumed zero-copy or drop-in texture claim until measured.
5. **Planar fidelity comparison, only if this path remains viable:** run identical commands through the reference and bounded engine, compare scan-sector distances, pose, contact behavior, controller state timing, pause/resume, and reset. Agree tolerances and noise policy first; exact noisy trajectory equality is not a useful default.
6. **Distribution smoke test:** after choosing the runtime/backend, start from an unrelated directory and a clean Mac account/environment, load assets, run the lab, stop and restart, and inspect missing library/resource dependencies. Installation size and cold-start time become measured data here.

## Precise decisions exposed by this investigation

- Is milestone one allowed to preserve completed student Python while adapting the course launcher and simulator configuration, or must the original `ros2 launch` workflow also work?
- Does Rust describe the application/core we write, while retaining native ROS/Gazebo dependencies is acceptable, or must simulator/runtime dependencies themselves be replaced?
- Is an interactive top view sufficient for the first lab, or is the original 3D robot/world presentation required immediately?
- Is the first simulator contract limited to these three worlds and Burger, and which of noise, acceleration, collisions, sensor transforms, and debugging topics must match the reference?
- If native GPU lidar cannot run within an agreed investigation budget, is a bounded planar engine an acceptable milestone fallback, or does that fail the compatibility goal?
- Should the first delivery be a developer setup or a classroom app bundle, and which macOS versions/architectures must the feasibility gate cover?

These choices remain open. This research supports answering them; it does not assume the user's answers or promise improved speed.
