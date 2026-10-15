# Native feasibility: first pass

Status: **the user approved the two-hour runtime pass and it completed on 2026-10-15; all five bounded runtime stages passed after one test-harness cleanup repair.** See [results and retained evidence](RESULTS.md). The simulator, GPUI, and independent LAN-peer lanes have not run. Owner: [Prove native ROS execution and owned GPUI integration](https://github.com/yoelfme/rosm-2/issues/12), which remains open for the broader feasibility decision. This disposable experiment lives on `prototype/native-feasibility`; it is not production implementation and is not to be merged into `main`.

The [accepted first-release scope](../../docs/product/first-release-scope.md) is the requirement. The experiment asks whether a native dependency-reuse candidate can support that direction, starting with the smallest useful runtime proof. A partial probe does not satisfy the complete feasibility decision or any release gate.

## Pre-experiment readiness, 2026-10-15

These observations came from a read-only audit; no installation, build, node execution, or system change was performed.

| Item | Observed result |
|---|---|
| Host | Native arm64, macOS 27.0.1, build 26A434. |
| Developer tools | Active path `/Library/Developer/CommandLineTools`; Apple clang 21.0.0. |
| Rust | Homebrew Rust/Cargo 1.93.0. |
| Active Python and CMake | Pyenv Python 3.14.2 arm64; CMake 4.3.2. These are not a selected Jazzy toolchain. |
| Native ROS tools | `ros2`, `colcon`, Pixi, Conda/Mamba, and Ninja not found on PATH. No ROS environment located in the usual `/opt/ros`, `/usr/local/ros`, Conda/Pixi locations or repository environment. This was a bounded search. |
| Metal compiler | `xcrun --find metal` exited 72: utility unavailable. |
| Xcode | No Xcode app found immediately under `/Applications` or `~/Applications`; `/Library/Developer` contains CommandLineTools only. Another installation location has not been ruled out. |
| Independent LAN reference | No separate Linux Jazzy host has been identified for this experiment. Existing Docker reference evidence does not establish availability of that topology. |

The missing Metal compiler prevents starting a GPUI build path that compiles Metal shaders. A full Xcode/Metal toolchain, or an existing installation located by the user, must be made available and checked before the GPUI lane. The native Python runtime lane can be investigated independently with an isolated compatible toolchain.

## First runtime candidate and evidence

Test **RoboStack Jazzy in an isolated native Pixi environment** first. This is a dependency-reuse candidate, not an accepted runtime architecture or distribution model. Select Jazzy explicitly: the current RoboStack quick-start defaults to a newer distribution. RoboStack documents Apple Silicon and its Jazzy repository supplies an `osx-arm64` demo manifest. [Getting started](https://robostack.github.io/GettingStarted.html), [documentation snapshot](https://github.com/RoboStack/robostack.github.io/blob/3ed997b751a61b9adca6d641f93352f8dcb62ea8/src/content/docs/GettingStarted.mdx), [Jazzy demo manifest](https://github.com/RoboStack/ros-jazzy/blob/25750348bccde0defc2354837fb9dd522a2d84bb/demo/pixi.toml).

The inspected package listing includes an arm64 Python 3.12 `rclpy` build and ROSIDL generators. A newer `ros-jazzy-rclpy` entry is a small compatibility package, so the actual implementation and its distribution constraints must be followed through the resolved dependencies. Current RoboStack build configuration uses Python 3.12 and a CMake `<4.0` constraint; this supports trying isolated tooling rather than assuming the host Python/CMake combination works. These observations do not establish a mutually compatible environment. [rclpy packages](https://prefix.dev/channels/robostack-jazzy/packages/ros-jazzy-rclpy), [generators](https://prefix.dev/channels/robostack-jazzy/packages/ros-jazzy-rosidl-default-generators), [build workspace](https://github.com/RoboStack/ros-jazzy/blob/25750348bccde0defc2354837fb9dd522a2d84bb/pixi.toml), [pinning](https://github.com/RoboStack/ros-jazzy/blob/25750348bccde0defc2354837fb9dd522a2d84bb/vinca_pinning.yaml).

A direct channel metadata request returned HTTP 403 during documentary inspection. A real solver result is still required. Fast DDS availability, full dependency closure, download size, macOS 27 loading, and custom-interface builds remain unknown; package listings are not a successful installation result.

## Approved first-pass bound

Begin with **up to two hours elapsed for one runtime dependency candidate and its native package/interface smoke tests**, starting at the first dependency-resolution/install command. Record actual elapsed time and stop earlier at a reproducible blocker. Allow at most one narrow, recorded compatibility repair per failing stage; do not grow the experiment into a desktop source build, distribution migration, broad upstream port, or replacement Python API implementation.

Keep environment files, caches, fixtures, logs, and any prototype source within the isolated worktree or an explicitly recorded task-local directory. Pin the Pixi tool version and resulting package URLs/hashes. Do not change the user's default Python, CMake, shell startup, global ROS environment, developer-directory selection, or security settings. If the candidate requires such a change, record the dependency and review it separately. Inspect estimated download/install size before installation and report unexpectedly large requirements rather than silently expanding the dependency set.

The time bound is a proposed experiment choice, not a claim that all stages below can be completed within two hours. At expiry, preserve the first failure or last verified stage and report incomplete stages accurately. A later retry or alternative candidate needs an explicit next decision. No automatic continuation into the simulator or GPUI build lane is included in this first pass.

## Runtime observations and stop criteria

| Stage | Required observations for this stage to pass | Stop or limit |
|---|---|---|
| Resolve the environment | One `osx-arm64` Jazzy environment with isolated Python/tooling, non-GUI ROS core, selected CLI/demo packages, ROSIDL generation, and a recorded selected/resolved RMW package. Try explicit Fast DDS first to match the nominated reference profile. Capture package versions, hashes, architecture, and estimated size. | Unsatisfied dependencies, inaccessible channels, or a resolution that changes distribution/architecture is a blocker. Do not silently switch middleware or ROS release. |
| Load native components | Record interpreter, extension, and dynamic-library architectures and paths, and the actual loaded RMW identifier. Load `rclpy`, declared standard message types, and interface support through the candidate environment. | A Python import or a Rosetta process is not evidence of native arm64 ROS execution. Record missing symbols/libraries and the exact command. |
| Run ordinary packages | Start independent upstream Python publisher/subscriber and service processes through `ros2 run`; inspect their names/types and exchange identifiable data under a declared domain/namespace. Include one process launched independently of the experiment harness. | Direct script execution alone does not satisfy the CLI/package observation. Preserve original application source and report command/environment adaptations. App-owned/external-process integration belongs to the later app lane. |
| Generate and use interfaces | Build a small interface package and separate Python consumers with `colcon`. Include a nested message with arrays plus a service and action. Check interface discovery, data fields, a request/response, action feedback/result, and one ordinary launch file. | Handwritten stand-in message classes or preinstalled types cannot establish custom generation. A new test package is a capability probe, not a full upstream tutorial pass. |
| Repeat outside the build shell | Repeat the selected CLI/import workflow from another working directory using only the declared environment/overlay setup. Shut down owned processes and preserve exit status/logs. | Do not call this a distributable app or a clean-machine installation test. If behavior relies on undeclared paths, record it. |

For the ordinary package observation, require at least five identifiable publisher messages received after endpoint matching and one service response with the expected value. For the new custom-interface probe, send 20 numbered messages after discovery and compare all declared fields, perform five correlated service requests, and complete one action with feedback and its expected result. Repeat the package/interface checks twice. Use explicit per-operation watchdogs and a 30-second observation window per short run; record a timeout as a failed or blocked observation, never success. These are feasibility fixtures and watchdogs, not final throughput/latency requirements. Freeze schemas, payloads, expected results, and exact commands in the experiment files before each candidate run.

Record success separately for every stage; a failed later stage does not erase earlier observations. Neither success nor failure selects the permanent ROSM-2 runtime. The [runtime architecture decision](https://github.com/yoelfme/rosm-2/issues/7) owns that choice.

## Independent peer lane

After the native runtime starts and an identified reference host is reachable, propose a separate **30-minute initial exchange probe** against the accepted Ubuntu 24.04/Jazzy/Fast DDS LAN peer. Pin its packages, actual middleware, host architecture, interfaces, domain, discovery settings, and application/type sources. Reverse publisher/subscriber and client/server roles using standard and independently generated custom types; include one expected QoS mismatch and namespace/domain isolation control.

The user must identify an available peer or a later provisioning task must establish one. Do not discover or operate arbitrary LAN hosts. A controlled Docker reference can supply supplementary upstream-process evidence if networking is explicitly configured, but cannot replace or pass the accepted separate-host LAN topology. Missing peer access leaves this lane pending and does not prevent reporting local runtime findings.

## Prepared simulator and GPUI lanes

These are the next candidate experiments, **not included in the first runtime pass**. Choose their concrete build/run bound after dependency and toolchain readiness are known. Preserve the accepted three simulation profile families; small probes expose risks without claiming complete coverage.

Candidate: native Gazebo Harmonic physics/sensors and `gz-rendering`, with an application-owned Rust/GPUI frontend. Use one pinned dependency set and two small scene/configuration variants. A native server startup is insufficient; physics, sensors, a genuinely controlled 3D viewport, and the ROS command/data path need separate observations.

| Lane | Small decisive artifact | Required evidence before calling the lane successful |
|---|---|---|
| Native physics and sensors | An SDF scene with gravity/contact, an articulated mechanism, and known targets; exercise GPU lidar, RGB/depth, and IMU. | Joint/body motion responds to configured dynamics; GPU lidar responds to geometry, RGB to occlusion, depth to known distances, and IMU to motion. Record actual sensor cadence, frame conventions, renderer, and physics configuration. |
| Owned GPUI viewport | An application-controlled `gz-rendering` camera and picking path, initially passing copied image frames to GPUI. | Correct colors/aspect, resize, orbit/pan/zoom, known entity selection, and bounded image lifetime. Input controls a real scene camera; a static image, robot-camera feed alone, or captured simulator desktop is insufficient. |
| Live integration | Scene/entity updates from native simulation, GPUI-owned pause/resume and inspection, and one real Python command/sensor path through the validated runtime/bridge. | The same entity moves in physics, sensor observations, and the owned scene; camera navigation remains independent of robot motion. Record restart/cleanup and two short repeated runs. |

Current source supports a concrete experiment path, without proving local execution:

- `gz-sim8` defaults to Metal on Apple when no rendering API backend is explicitly configured; native sensor rendering still needs testing. Do not copy the documented Linux EGL `--headless-rendering` invocation blindly onto macOS. [Sensors source](https://github.com/gazebosim/gz-sim/blob/3984434a2e9de3e7e771dfa59616b802d017e404/src/systems/sensors/Sensors.cc#L803), [macOS installation](https://gazebosim.org/docs/harmonic/install_osx/), [headless-rendering documentation](https://gazebosim.org/api/sim/8/headless_rendering.html).
- `gz-rendering::Camera` supplies image capture; `RayQuery` supplies camera-based picking. SceneBroadcaster is a candidate source for scene identities and poses. An adapter's threading, ownership, synchronization, and scene reconstruction remain experimental. [Camera](https://github.com/gazebosim/gz-rendering/blob/075186adce4a6a8b17258ee73dbecb08d787fada/include/gz/rendering/Camera.hh), [RayQuery](https://github.com/gazebosim/gz-rendering/blob/075186adce4a6a8b17258ee73dbecb08d787fada/include/gz/rendering/RayQuery.hh), [scene updates](https://github.com/gazebosim/gz-sim/blob/3984434a2e9de3e7e771dfa59616b802d017e404/src/systems/scene_broadcaster/SceneBroadcaster.cc).
- GPUI revision `28d0a3547f16b9609b301b48ab363bfca649c864` accepts rendered images whose data is BGRA. Include a known red/blue color check and measure frame copy/cache cost. Its CoreVideo surface path uses full-range bi-planar YCbCr, so an arbitrary Gazebo Metal texture is not a proven drop-in surface. [Image element](https://github.com/zed-industries/zed/blob/28d0a3547f16b9609b301b48ab363bfca649c864/crates/gpui/src/elements/img.rs), [rendered images](https://github.com/zed-industries/zed/blob/28d0a3547f16b9609b301b48ab363bfca649c864/crates/gpui/src/assets.rs), [surface rendering](https://github.com/zed-industries/zed/blob/28d0a3547f16b9609b301b48ab363bfca649c864/crates/gpui_apple/src/metal_renderer.rs#L1219).

Keep native dependency environments explicit. The inspected Homebrew simulation formula and RoboStack candidate use different Python versions; do not combine their Python modules by modifying search paths. Pin and validate any bridge boundary separately. [Harmonic simulation formula](https://github.com/osrf/homebrew-simulation/blob/b4ddc90d05250658c1bd53f3b8a83c43de5952d6/Formula/gz-sim8.rb).

## Evidence and handoff

For each attempted stage retain source/lock revisions, host/toolchain, exact commands, dependency provenance, configurations, logs, exit codes, durations, and observable results. Mark every stage passed, failed, or not attempted; state adaptations and remaining unknowns. Record physics/sensor cadence, viewport frame times, copy cost, UI response, and memory trend when those lanes run, without claiming the final performance or fidelity gates have passed.

Stop only owned processes and leave unrelated Docker services and existing reference evidence intact. Do not restart the deferred 188-run calibration. Publish any eventual prototype code and evidence on this branch with a GitHub issue pointer. User review of real results is required before the feasibility decision resolves; no product implementation or architecture is accepted merely by approving an experiment.
