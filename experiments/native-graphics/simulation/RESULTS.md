# Native physics and sensor probe

**Passed on 2026-10-16 UTC:** one physics-only startup and two repetitions each of the near-red and far-blue primitive scenes. All server and observer processes exited cleanly within their watchdogs. No simulator/dependency repair was needed. This is a bounded native feasibility result, not complete simulator fidelity, asset/plugin compatibility, ROS bridge compatibility or release performance acceptance.

The new Harmonic Pixi environment supplies Gazebo Sim 8.10.0, gz-rendering 8.2.2, gz-sensors 8.2.2, gz-physics 7.5.0 and Ogre Next 2.3.3. The existing Python/Jazzy environment was untouched. `file` identified the C++ observer, `libgz-sim8.dylib` and `RenderSystem_Metal.2.3.3.dylib` as native arm64. CMake used Command Line Tools AppleClang 21.0.0. It found the host Python 3.14 during dependency configuration, but the observer has no generated Python code; the run harness used the isolated Python 3.12 interpreter. Exact dependency pins remain in the parent Pixi lock.

## Observations

Expectations and fixtures were generated before execution. Every run records their SHA256 values in `run.json`. These simple deterministic/no-noise tolerances are feasibility observations, not release gates.

| Observation | Expected | Measured |
| --- | --- | --- |
| Gravity / floor contact | Cube starts at z=2 m, falls and rests at z=0.2 ±0.04 m; nonempty contacts | Drop about 1.802 m; median rest z=0.1990098 m; contacts begin at 0.607 s |
| Freefall curve | z=2−0.5×9.8×t² for 0.1–0.4 s, median absolute error ≤0.04 m | About 0.00123 m median absolute error |
| Jointed motion | Gravity-driven pendulum joint spans at least 0.2 rad | 1.192348 rad |
| IMU | Freefall acceleration norm ≤1 m/s²; settled z=9.8 ±0.5 m/s² | 0 in freefall; 9.8 settled; 801 messages/run |
| Near target | Target front at 2.75 m | GPU lidar 2.7501676 m; depth 2.7500002 m |
| Far target | Target front at 3.75 m | GPU lidar 3.7502291 m; depth 3.7500005 m |
| RGB | Red near target; blue far target | Center RGB(255,0,0) and(0,0,255) |
| Shapes / cadence | 65-ray GPU lidar; 96×64 RGB and float depth; 10 Hz simulation time | 81 messages per stream over 8 s; about 10.0025 Hz |
| IMU cadence | 100 Hz simulation time | About 100.0125 Hz |

These are Gazebo GPU lidar and rendering camera outputs from actual primitive geometry, not synthetic samples or CPU ray substitutions. Changing the target between declared configurations changed both measured distance and RGB output. The static sensor rig faces world +X at z=1; gravity is −Z. Captured message headers identify `rig::sensor_link::{lidar,rgb,depth}` and `falling::body::imu`; these are Gazebo frame names, not a verified ROS TF/optical-frame contract.

The [retained Ogre log](evidence/far-blue-01/ogre2.log) reports Metal selecting **Apple M4 Max**, and successful compilation of GPU-ray and depth-camera Metal shaders. Full Xcode and the external `metal` compiler were not installed or selected for this probe.

## Evidence

- [Physics-only analysis](evidence/physics-01/analysis.json), [run manifest](evidence/physics-01/run.json).
- [Near-red first analysis](evidence/near-red-01/analysis.json), [repeat](evidence/near-red-02/analysis.json).
- [Far-blue first analysis](evidence/far-blue-01/analysis.json), [repeat](evidence/far-blue-02/analysis.json).
- Every run directory retains `samples.csv`, process logs, command/fixture manifest and first message headers. RGB runs retain the first received image as `rgb-first.ppm`.
- Parent `evidence/simulation-{cmake,build,physics,near-red,far-blue}-*.log` and `commands.jsonl` record commands, duration and exit statuses.
- [Frozen numeric expectations](expectations.json), [fixture generator](generate_fixtures.py), [native observer](observer.cc), [bounded process harness](run_probe.py), [sample analysis](analyze.py).

The analysis was strengthened before the second repetitions to require finite IMU/central-range/depth payloads and exact RGB/depth byte sizes/formats. This did not relax the frozen numeric expectations; the stronger repeat checks all passed.

## Limitations and diagnostics

The Ogre binary initially attempts NUL-padded relocated plugin paths, emits errors, then successfully loads GL3Plus, ParticleFX and Metal from clean paths. It also logs resource-lookup messages for `metal_stdlib` before successfully compiling those shaders. The actual Metal engine and required sensors worked despite these diagnostics; packaging cleanup remains future work. The contact system publishes at the physics step (1000 Hz) despite the sensor's nominal 100 Hz declaration; actual observed cadence is recorded rather than silently treated as configured.

Logging exception: `gz-rendering8` uses the C++ `GZ_HOMEDIR` macro, which resolves to `HOME`, and writes `~/.gz/rendering/ogre2.log`. Setting an environment variable named `GZ_HOMEDIR` in the first harness runs did not redirect that log. The current harness preserves copies after rendering runs and does not change `HOME` or delete the user's file. Other outputs, fixtures, build products and dependency environment are under this experiment. Concurrent rendering processes can overwrite the upstream shared log; the retained first far-blue log was captured before the separate viewport probe.

The observed setup does not establish broad Gazebo parity, loaded-mesh behavior, noise models, multi-layer lidar, performance at production resolution/rates, long-duration stability, or a GPUI-owned viewport. A subsequent [separate native Python command/sensor integration probe](bridge/RESULTS.md) passed twice using a declared disposable process adapter; that does not establish upstream `ros_gz` compatibility.
