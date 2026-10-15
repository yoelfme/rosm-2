# Measured Jazzy / Harmonic reference

Captured on 2026-10-15 UTC (2026-10-14 in Guatemala) for [Capture the pinned Jazzy and Harmonic reference behavior](https://github.com/yoelfme/rosm-2/issues/15).

**Result:** Docker Desktop now runs the Linux ARM64 reference successfully. A rebuild with networking disabled reproduced the exact installed package manifest. Eighteen final calibration trials across the three course worlds, plus a separate process/pause/reset observation, passed their infrastructure checks. The final trials contain 1,008 actual 360-ray lidar messages alongside IMU, joint, odometry, transform, clock, command, log and parameter-event data.

This supplies reference evidence for [Define correctness, fidelity, and performance release gates](https://github.com/yoelfme/rosm-2/issues/8). It does not pass native macOS, GPUI, external interoperability, completed-FSM, performance or statistical-equivalence gates. The student's exercise was neither edited nor solved.

## Reproduce and inspect

- [Setup and execution instructions](../../../experiments/jazzy-reference/README.md), [Dockerfile](../../../experiments/jazzy-reference/Dockerfile), [probe](../../../experiments/jazzy-reference/capture.py), [trial runner](../../../experiments/jazzy-reference/run_trials.py), [backend reset observation](../../../experiments/jazzy-reference/lifecycle.py).
- [Debian archive lock](../../../experiments/jazzy-reference/debs.lock.json): 777 exact URLs, versions, architectures and SHA-256 hashes; [complete installed package manifest](../../../experiments/jazzy-reference/packages.lock.tsv).
- [Environment and experiment hashes](provenance/environment.json), [runtime](provenance/runtime.json), [vendor library versions](provenance/vendor-versions.json), [loaded library hashes](provenance/loaded-libraries.json), [asset hashes](provenance/assets.json).
- [Offline package rebuild log](provenance/offline-build.log), [final image build log](provenance/final-image-build.log).
- [All trial summaries](summary.json), [raw trial folders](trials), [reset result](lifecycle/result.json), [packaged GPU-lidar smoke sample](smoke/sample.json).
- [Evidence checksums](SHA256SUMS), [upstream attribution](licenses/README.md).

Every trial retains its input world, bridge and state-publisher configuration, runtime-generated SDF, serialized simulator state, active physics settings, graph/QoS/snapshot observations, process/renderer logs, and compressed raw JSONL trace. Run `summarize.py` from the setup instructions to regenerate the summary from the traces. JSONL represents non-finite readings explicitly as `Infinity`, `-Infinity`, and `NaN` strings.

## Concrete reference profile

| Item | Observed or pinned value |
| --- | --- |
| Host | Apple M4 Max, 36 GiB, macOS 27.0.1; exact build in environment manifest |
| Linux runner | Docker Desktop engine 29.8.2; ARM64 Linux; 14 virtual CPUs; 8,318,976,000 bytes available to Docker's VM |
| OS / Python | Ubuntu 24.04 Noble; Python 3.12.3 |
| ROS middleware | Jazzy; `rclpy` 7.1.12; `rmw_fastrtps_cpp` 8.4.4; Fast DDS package 2.14.6 |
| Gazebo | Sim 8.15.0; physics 7.8.0; sensors 8.2.2; rendering 8.2.3; DART 6.13.2 |
| Bridge / state publisher | `ros_gz_bridge` 1.0.24; `robot_state_publisher` 3.3.4; exact Debian revisions in lock |
| Active physics | `gz-physics-dartsim-plugin`; `DantzigBoxedLcpSolver`; `ode` collision detector, read from live components |
| Integration | 0.001 s non-paused step observed in world statistics; generated profile requests 1× real-time / 1,000 updates per second |
| Renderer | Ogre2, EGL, OpenGL 4.5, Mesa 25.2.8, llvmpipe LLVM 20.1.2; software rendering |
| World systems | Physics, UserCommands, SceneBroadcaster, Sensors/Ogre2, added Imu |
| Robot systems | Upstream DiffDrive and JointStatePublisher |
| Model | `ROBOTIS-GIT/turtlebot3_simulations@45633014a14e8f438495b532a723e4ad45cbbd31`, Burger SDF and meshes |
| Description | `ros-jazzy-turtlebot3-description` 2.3.6, expanded with Xacro and an empty namespace |
| Course | `Invimann/robotica-PIA@2f01664321ba9a90516ee93c12f6a9afd1acead8`, unchanged empty/obstacles/corridor geometry |

Bootstrap ARM64 image:

```text
docker.io/library/ros@sha256:ec00a06df4f573a86e4336c4585940f7f614646ef22675ace1b3e14ee0a82cb3
```

Locally retained final reference image used for all final trials:

```text
rosm-2-reference:jazzy-harmonic-20261015
sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3
```

The reference image has not been uploaded to a registry. Reproduction uses the immutable base and hash-locked cached/downloadable archives; future upstream archive removal must fail explicitly. The local `.reference/build` cache retains approximately 496 MB of Debian archives plus source archives. Bit-identical rebuilt image digests are not required: the complete runtime package manifest and assets must match.

Physics settings beyond the exposed solver/detector/step and recorded model parameters inherit the pinned backend's defaults. No claim is made that every `<ode>` contact tag is honored identically by every physics engine. Loaded libraries, live state and actual contact observations are retained so XML alone cannot be mistaken for proof of behavior.

## Adaptations and observed pitfalls

1. **Headless reference launch:** include the Burger at `(0, 0, 0.01)` before starting simulation, replacing the course launcher's wall-time spawn delay. The renderer remains the real upstream GPU-lidar implementation, running through software EGL.
2. **Accepted additional producers:** add the Imu world system plus `/imu` and `/joint_states` bridges. Preserve source noise, sensor rates, collision shapes, wheel/contact parameters and inertia.
3. **Description expansion:** the pinned description is Xacro despite its `.urdf` extension. A literal read produces `${namespace}` frame/joint names and prevents wheel-joint updates from matching. The reference expands the description; [source](provenance/burger.source.urdf), [expanded output](provenance/burger.urdf), and hashes are retained. All final trials verify both dynamic wheel edges and `odom → base_footprint`.
4. **IMU frame remains unresolved for the future contract:** actual IMU messages report `turtlebot3_burger/imu_link/tb3_imu`, while the URDF publishes `imu_link`. The sensor's SDF/URDF placement also needs reconciliation. No frame was silently renamed, no transform was fabricated, and a complete sensor TF tree is not claimed. This is now a concrete validation-contract question, not an unknown publisher.
5. **Odometry is 50 Hz:** the asset spells its setting `odom_publisher_frequency`; the [Sim 8.15 DiffDrive implementation](https://github.com/gazebosim/gz-sim/blob/gz-sim8_8.15.0/src/systems/diff_drive/DiffDrive.cc) reads `odom_publish_frequency` and defaults to 50. Traces establish the actual output. Do not use the source's declared 30 Hz when sizing the candidate workload.

Initial instrumentation attempts are excluded from final calibration. A bridge YAML profile named `DEFAULT` was rejected; the final bridge uses the pinned default policy with explicit queue sizes. Synchronous transport requests from the active Python collector also timed out during pilots; the final collector uses separate CLI service clients. A reset initially exposed missing metadata as a collector error; the final observer preserves missing values. The first discovery batch used the unexpanded description and is retained only as [discovery summaries](provenance/discovery-summary.json) and a [representative graph/snapshot result](provenance/unexpanded-description-result.json). Its presence-of-messages check did not establish a valid wheel TF tree. All 18 final trials were rerun after the expansion and stronger transform checks.

## Observed ROS behavior

| Topic / capability | Final reference observation |
| --- | --- |
| `/scan` | 5 Hz by distinct stamps; 360 rays; frame `base_scan`; range approximately 0.12–3.5 m; angles 0–6.28 rad; `scan_time` and `time_increment` are zero in actual messages |
| `/imu` | Approximately 200 Hz; Gaussian source noise retained; actual frame noted above; angular/linear covariance values present |
| `/odom` | 50 Hz; `odom → base_footprint`; wheel-derived pose, separate from world pose |
| `/joint_states` | 1,000 distinct timestamps per simulation second; both wheel names; empty message frame ID |
| `/clock` | 1,000 distinct timestamps per simulation second during progress; repeated unchanged values can arrive while paused |
| `/tf` | Odometry plus animated wheel transforms; seven observed fixed/dynamic edges overall; no localization `map → odom` producer |
| `/tf_static`, `/robot_description` | Both obtained by later transient-local readers while the world was paused |
| `/cmd_vel` | Actual ROS commands bridged to the simulator; forward/reverse/turn/stop and held-command phases recorded |
| `/rosout`, `/parameter_events` | Exact probe log and actual `reference_trial` parameter change verified in every final trace |
| `/diagnostics` | Absent as expected from this reference; real ROSM-2 health reporting remains a required native-app capability |

All seven bridge outputs/inputs use the pinned reliable/volatile default with configured queues of ten. Snapshot publishers are reliable/transient-local; parameter events are volatile. Fast DDS endpoint discovery exposes some history/depth values as `UNKNOWN`/zero: these are preserved as reported and must not be interpreted as a configured zero-length queue. Types, publisher identities, lifespan/deadline fields and snapshot payloads are retained in each `result.json`.

Pause checks drain already queued messages before observing a 0.7-second wall-time interval. Simulation time and the 10 Hz simulation-clock Python timer remain unchanged, with Python alive. Clock/joint publishers can repeat the frozen timestamp; message arrival alone is insufficient evidence of simulation progress or fresh sensor state.

## Calibration and lifecycle evidence

The final set contains four motion trials per world (42, 42 repeated, 43, 44) and three contact trials per obstructed world (42–44). Fresh processes and Gazebo partitions are used between trials; ROS domain 73 is isolated in the task container. Motion trials run for approximately 12 simulated seconds and contact trials for nine. Service transit means pause/completion takes effect after the requested observation point; exact stamps and sent commands are retained. These are initial calibration trials, not held-out acceptance trials.

Representative observations from [the complete summary](summary.json):

- The empty world's first seed-42 motion trace has 21,960 positive-infinity scan values and no finite returns, as expected for this horizontal scan in open space. Obstacle/corridor traces contain both finite returns and no-return values; nothing was filtered out of the raw trace.
- Stationary obstacle-front ray samples have per-run sample standard deviations of approximately 0.00875–0.01229 m across four trials, with only seven stationary samples per run. This is descriptive evidence of the preserved noise workload, not a confidence interval or an agreed tolerance.
- At 6.9 simulated seconds in every contact trial, wheel odometry reaches approximately 0.723 m while actual world displacement from the settled start is approximately 0.213 m. The robot is constrained by the obstacle/wall while wheels continue turning. A candidate checked solely against odometry could conceal an incorrect collision response.
- Repeating seed 42 does not promise identical asynchronous traces. The summary retains every trial and its actual sample times; the final motion poses vary. No reference variability has been converted into a release margin.

The [separate lifecycle result](lifecycle/result.json) records pause at 5.159 s with the command process alive; the process then exits with code zero **before** reset. Reset returns simulation time/iterations to zero, initial pose `(0, 0, 0.01, 0, 0, 0)`, and paused state. A subsequent explicit resume without a replacement publisher shows about 0.75 mm of backward settling rather than continued forward driving. This observation does not establish a universal reset drift bound.

After reset, the serialized solver and collision-detector components are absent, including after the subsequent short resume. The observer records `null` instead of substituting pre-reset values. The future app must distinguish unavailable current metadata from historical observations. This backend test does not prove native UI reset ordering, run-ID handling, stale message rejection or log-history behavior.

## Limits and next decision

The short traces establish a working, reproducible reference and expose concrete behavior. They do not establish equivalence margins, adequate statistical power, a full pose/edge-ray/obstacle-threshold grid, contact force/penetration bounds, every failure mode, long-run stability or native performance. Linux software-rendering speed and the 8 GB VM allocation are not comparable to a native GPUI/Metal benchmark on the 36 GiB Mac. No speedup or FPS claim follows from these runs.

The validation discussion can now resolve the IMU frame/placement contract, calibration coverage and sample counts, metric-specific fidelity margins, inconclusive-result policy, and remaining performance measurement details. Native architecture/integration proof, real external interoperability, application diagnostics, and the completed student FSM remain separate work.

All three task-owned reference containers were stopped after evidence capture. The final container had no surviving simulator, bridge or probe processes before stopping. Cached packages, images and raw evidence are retained; unrelated Docker containers were not modified.
