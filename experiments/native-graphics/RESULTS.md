# Native graphics and simulation feasibility

This disposable continuation demonstrates a native Rust/GPUI window with an application-owned interactive 3D camera, real Harmonic physics/GPU sensors, and an ordinary Python ROS command/sensor path on this Apple Silicon Mac. It supports further investigation of native dependency reuse. It does **not** adopt a production architecture or establish general ROS/Gazebo compatibility, release performance, or a finished application.

Owning decision: [Prove native ROS execution and owned GPUI integration](https://github.com/yoelfme/rosm-2/issues/12). The [plan](PLAN.md) set a two-hour maximum and observable checks before dependency execution. The experiment and initial final audit took about 27 minutes 45 seconds within that cap; evidence review and publication followed. The prior [native Python/Jazzy runtime result](../native-feasibility/RESULTS.md) remains separate and unchanged.

## What passed

| Lane | Actual observation | Evidence |
| --- | --- | --- |
| GPUI toolchain | Published GPUI 0.2.2 built as arm64 with Rust 1.93.0 and `runtime_shaders`; native Metal window rendered correct colors, handled a click and resize, then exited 0 | [Prerequisite result](evidence/gpui-prerequisite.json) |
| Native physics | Falling box followed gravity, contacted the floor and settled at z≈0.19901 m; hinged body moved through ≈1.19235 rad; IMU changed from zero specific acceleration in freefall to 9.8 m/s² at rest | [Physics/sensor results](simulation/RESULTS.md) |
| Real GPU sensors | Near/far target configurations, each twice: GPU lidar ≈2.75017/3.75023 m; depth ≈2.75000/3.75000 m; RGB centers red/blue; 65 rays and 96×64 images at approximately 10 Hz simulation time | [Frozen expectations](simulation/expectations.json), [results](simulation/RESULTS.md) |
| Owned visualization | Separate Ogre2/Metal inspection camera displayed inside GPUI; GPU picking identified red/blue objects; orbit, pan, zoom, reset and native window resize worked; live simulator poses drove the declared bodies | [Final UI repeat](evidence/owned-ui-03/analysis.json), [screenshots](evidence/owned-ui-03/), [camera protocol](viewport/README.md) |
| Simulation controls | GPUI Pause/Resume called real Gazebo world control. Simulation time froze during pause and advanced after resume while the independent camera remained interactive | [UI repeat 2](evidence/owned-ui-02/analysis.json), [repeat 3](evidence/owned-ui-03/analysis.json) |
| Python ROS ↔ simulation | Independent ordinary `rclpy` program commanded a native joint at +0.75, −0.5 and 0 rad/s; received actual `LaserScan`, `JointState`, `/clock`; `use_sim_time` and its timer operated. Both final repeats passed | [Bridge observations](simulation/bridge/evidence/run-02/analysis.json), [repeat](simulation/bridge/evidence/run-03/analysis.json) |

The [combined run](simulation/bridge/evidence/combined-02/analysis.json) also passed: the ordinary Python exercise, both adapters, Gazebo and the owned GPUI camera shared one native world. GPUI paused at simulation time 0.601 s while the Python simulated-time timer was active, held that time during entity inspection, then resumed. The Python command sequence completed with 75 real GPU scans, 376 joint samples and 373 clock samples; final Python simulated time was 7.500 s. All five launched processes and the owned camera helper exited 0. This does not claim a pause during a nonzero command phase. [Combined screenshot](simulation/bridge/evidence/combined-02/ui-completed.jpg).

The renderer reports Metal on Apple M4 Max. RGB/depth and GPU lidar are actual Gazebo rendering sensors, not substituted CPU rays or fabricated samples. Physics and sensors were exercised together in four eight-second simulation runs, following one physics-only startup. Geometry changes were predeclared; tolerances are feasibility observations, not calibrated release margins.

The native visualization is an explicit primitive fixture with live Gazebo body transforms and two viewport-only red/blue test markers. It has its own camera, input handling, selection feedback and simulation controls. It does not display a captured simulator desktop, fixed robot camera, or browser iframe. It also does not import arbitrary SDF/URDF/assets yet. The physical target and the viewport-only color markers are deliberately distinct test geometry.

## Corrected toolchain conclusion

The earlier assumption that full Xcode was required for this probe was too broad. The active developer directory is still `/Library/Developer/CommandLineTools`; `xcodebuild -version` and `xcrun --find metal` still fail. GPUI's supported `runtime_shaders` feature stitches shader source at build time and uses the OS Metal compiler at runtime. The prebuilt Ogre Metal renderer also compiles shader strings through Metal. Both paths actually ran on this host.

This proves this selected runtime-shader candidate with CLT, not every GPUI build path or newer GPUI revision. We used the published **0.2.2** package, checksum `979b45cfa6ec723b6f42330915a1b3769b930d02b2d505f9697f8ca602bee707`, rather than the newer Zed snapshot requesting Rust 1.98.1. The published package's VCS metadata has `dirty:true`; the registry checksum and Cargo lock, not an asserted byte-identical Git checkout, pin this artifact.

## Native dependencies and process boundaries

Host: macOS 27.0.1 (26A434), Apple M4 Max, arm64, 36 GiB RAM. Native builds used installed Rust/Cargo 1.93.0 and CLT AppleClang 21.0.0. [Readiness evidence](evidence/readiness.json), [dependency research](evidence/simulator-readiness.md).

The new [Pixi lock](pixi.lock) contains 267 osx-arm64/noarch packages. Principal versions: Gazebo Sim 8.10.0, gz-rendering 8.2.2, gz-sensors 8.2.2, gz-physics 7.5.0, Ogre Next 2.3.3, gz-transport 13.5.0, gz-msgs 10.3.2. [Cargo lock](gpui-probe/Cargo.lock) pins the Rust dependency closure. Both environments and all build/cache directories stay local to this experiment; no Homebrew install, global compiler change, Xcode install, shell-profile change, security change or Docker service change was made.

The application/UI is Rust/GPUI. Physics/rendering reuse native Gazebo libraries through small disposable C++ helpers. This is not a Rust rewrite of those engines. The Python adapter runs in the previously validated Jazzy environment, while the Gazebo adapter runs in the separate Harmonic environment. JSON pipes cross that process boundary; native libraries/Python modules are not mixed. This custom adapter proves a narrow actual communication path, not compatibility with `ros_gz_bridge` or a final extension protocol.

The ROS fixture uses standard `std_msgs/Float64`, `sensor_msgs/LaserScan`, `sensor_msgs/JointState` and `rosgraph_msgs/Clock`. Frame naming and scan-time mapping are explicitly fixture-specific. No TF, QoS, reset, or message-mapping generality beyond the recorded checks is implied.

## Repairs and preserved failures

1. The unbundled GPUI executable opened, but native UI tooling could not address it by app identity. Its owned process was terminated with SIGTERM; a local unsigned `.app` wrapper enabled visual inspection without changing its source. [First log](evidence/gpui-window-01.log), [verified launch](evidence/gpui-window-02.log).
2. The first standalone camera test rendered and picked correctly, then crashed during teardown because the helper unloaded the renderer before its remaining camera/controller/visual owners were destroyed. One lifetime-order repair fixed it; two standalone and two server-linked repeats passed. [Original source and failure](viewport/evidence/smoke-01/), [camera evidence](viewport/README.md).
3. The first integrated UI run exposed stretching after native window zoom: render width/height caps were applied independently. One repair scales both dimensions by the same factor. Final UI runs 2/3 preserve the aspect ratio (888×526 → 1024×503), pick correctly after resizing, and exit cleanly. [Failure/repair hashes](evidence/owned-ui-01/aspect-repair.json), [failed screenshot](evidence/owned-ui-01/resize-aspect-failure.jpg), [repaired screenshot](evidence/owned-ui-02/resized-pick.jpg).
4. The Python adapter initially imported a nonexistent `rclpy.qos.qos_profile_clock`. The narrow adapter repair uses an explicit best-effort depth-one QoS profile matching the installed clock subscription and excludes Pixi terminal cursor decoration from JSON. Both final bridge repeats passed with unchanged physical/timing expectations. [Original failure](simulation/bridge/evidence/run-01/), [final repeats](simulation/bridge/evidence/).

5. The first combined Python/GPUI harness resolved the app executable symlink outside its `.app` bundle. Rendering worked, but native UI automation could not address that process. It remained paused until its 180-second watchdog, and is recorded as failed. The harness repair preserves the bundle executable path rather than resolving its symlink. [Failed combined run](simulation/bridge/evidence/combined-01/run.json).

No upstream ROS, Gazebo, Ogre or GPUI source patch was needed. Original failures remain in the evidence; they are not counted as passes.

## Transfer, ownership and measured costs

The helper captures RGB, converts to tightly packed BGRA8, writes a temporary file, then atomically renames it over one latest-frame file. A fixed 32-byte header records magic, sequence, dimensions and monotonic capture-publication timestamp. GPUI validates length/dimensions, holds one current image and explicitly drops the preceding image from its sprite atlas. This is a copied path with disk-backed IPC, not zero-copy. The renderer deliberately targets about 15 frames/s; this is a probe setting, not a product performance ceiling or achieved release target.

Final UI runs 2/3, over 941 and 1,010 renderer frames:

| CPU-side measurement | Run 2 | Run 3 |
| --- | ---: | ---: |
| Median native capture | 3.51 ms | 3.29 ms |
| Median BGRA conversion + file publication | 1.15 ms | 1.09 ms |
| Mean UI file read + image preparation | 0.51 ms | 0.71 ms |
| Largest observed capture, including outliers | 124.89 ms | 81.16 ms |
| GPUI process peak sampled RSS | 124.3 MiB | 122.8 MiB |
| Rendering helper peak sampled RSS | 104.9 MiB | 105.0 MiB |
| Simulator process peak sampled RSS | 155.9 MiB | 155.7 MiB |

[Raw frame timings, process samples and summaries](evidence/owned-ui-summary.json). These are short, concurrent-work observations from debug probes and simple geometry. They exclude GPU upload/presentation latency, comprehensive GPU memory accounting, energy, mesh-scale scenes and long-duration stability. `live_images=1` describes the code's current-image slot, not independently measured GPU residency. No VM comparison or Rust speedup claim is established.

Harmonic's resolved archive total was **562.95 MiB**; installation took 22.9 s. The Cargo archive estimate was **95.45 MiB for the all-platform lock**, an upper bound rather than measured native traffic. First GPUI compilation took 38.9 s. Environment/build/cache directory accounting is about 6.2 GiB; the [final audit](evidence/final-audit.json) recorded about 11.13 GiB free. Caches and hard links affect directory accounting.

## Limits and remaining questions

- Normal window close and normal server shutdown were verified repeatedly, including explicit helper exit 0 and absent recorded PIDs. The final process sweep found one additional prerequisite-window process; it was explicitly terminated and the sweep then found none. Its extra-instance origin was not established. [Cleanup discovery](evidence/cleanup-discovery.json). **Exceptional UI termination is not validated**: the current runner signals its UI PID, and a helper may survive until its 300-second watchdog if Rust destructors do not run. Failure supervision and stale-state UX remain follow-up work; do not ship this harness.
- Ogre emits malformed NUL-padded relocated plugin-path attempts before successfully loading clean paths and Metal. Its shared `~/.gz/rendering/ogre2.log` is an upstream logging exception to task-local output: the proposed `GZ_HOMEDIR` environment variable does not redirect the compile-time macro. The run copied evidence but did not change `HOME` or delete the user's log. Concurrent renderers can overwrite that shared log.
- The scene adapter is fixture-specific. Generic asset import, nested transforms, materials, runtime entity lifecycle and plugins require their own contract and tests. The small physics/sensor checks do not establish Gazebo-equivalent fidelity across declared product workloads.
- The independent Ubuntu/Jazzy LAN peer still needs an identified reference host. Local/native process communication is not that topology.
- Distribution, supported macOS versions, dependency bundling/signing/licensing, crash recovery, broad package/tooling compatibility and other language clients remain unresolved. The new Harmonic and proven ROS environments have different dependency closures; this experiment does not solve a single distributable environment.
- No tutorial pass count or product acceptance gate changed. No production implementation, PR, or merge into main is proposed by this experiment.

## Reproduction

Use the recorded [commands and exit statuses](evidence/commands.jsonl), locks and source. The recorder enforces the original two-hour execution budget, per-command watchdogs and a 4 GiB free-space reserve. Do not silently reset its historical budget file to extend this run; a new bounded experiment needs a new evidence directory/budget.

From this directory, the existing local Pixi executable is `../native-feasibility/.local/tools/pixi`. `scripts/record.py` sets task-local Cargo/Pixi caches; put `--timeout` **before** the command label. `scripts/bundle.py prerequisite|viewport` creates local app wrappers. `viewport/README.md` gives the C++ camera build/protocol; `simulation/RESULTS.md` and the bridge files describe their fixtures. The integrated UI harness is `scripts/run_viewport.py`; its screenshots were captured through native UI automation, with actual interactions and process-level exit verification. `scripts/analyze_ui.py` audits the saved final UI evidence and retains run 1 as the known failed aspect case.
