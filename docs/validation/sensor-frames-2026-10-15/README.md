# Corrected sensor-frame profile: measured verification

Evidence for [Verify the corrected sensor-frame reference profile](https://github.com/yoelfme/rosm-2/issues/16), following the user's acceptance of all three [validation recommendations](https://github.com/yoelfme/rosm-2/issues/8#issuecomment-6185996276).

**Result:** `burger-measurement-frames-v1` passed three Linux reference motion trials and a separate worker-stop/reset/resume check. Real Jazzy TF consumers resolve both actual sensor message frames at their measured physical locations relative to `base_link`. The simulator's original assets are unchanged. This is reference-profile evidence, not a native runtime, performance or statistical-equivalence result.

## Reproduction and provenance

- [Experiment and commands](../../../experiments/sensor-frame-reference/README.md), [profile generator](../../../experiments/sensor-frame-reference/profile.py), [motion verification](../../../experiments/sensor-frame-reference/verify.py), [reset verification](../../../experiments/sensor-frame-reference/reset.py).
- [Environment and script hashes](environment.json), [profile manifest](motion/provenance/profile.json), [corrected description](motion/provenance/burger.urdf), [original expanded description](motion/provenance/vendor-burger.urdf), [original asset manifest](motion/provenance/vendor-assets.json).
- [Motion verification results](motion/verification.json), [raw trials](motion/trials), [reset results](reset/result.json), [reset raw trace](reset/trace.jsonl.gz), [checksums](SHA256SUMS).
- The [original reference](../reference-2026-10-15/README.md) retains the package locks, source archive pins, full runtime provenance and [upstream licences](../reference-2026-10-15/licenses/README.md). Its dated evidence and scripts were not edited.

Both new containers used exact image `sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3`, the previously pinned Ubuntu 24.04 / Jazzy / Harmonic ARM64 image. Its Linux software Ogre2/EGL renderer is a correctness reference, not the proposed native rendering path. The new scripts were mounted read-only and their hashes are recorded. Motion capture occurred before the reset script was added; the two scripts used for those trials remained unchanged.

All 99 original asset-manifest entries were hash-verified. A structural XML comparison confirmed that reversing the two origin edits and removing the identity alias makes the corrected description semantically identical to the original. Corrected description SHA-256: `601700e821a0af8bc158fb9cf3e081af01a6c7307d81d6cd7c311e94e6464b5f`.

## Verified frame contract

| Actual sensor message | TF path from `base_link` | Translation (m) | Orientation |
| --- | --- | --- | --- |
| `/imu`, frame `turtlebot3_burger/imu_link/tb3_imu` | `base_link → imu_link → turtlebot3_burger/imu_link/tb3_imu` | `(0, 0, 0)` | Identity |
| `/scan`, frame `base_scan` | `base_link → base_scan` | `(-0.032, 0, 0.171)` | Identity |

The runtime sensor/link poses, received transforms and actual `tf2_ros` lookups agree. Each sensor frame connects to `odom`; every observed child has a single parent. Exactly one publisher supplies `/tf_static`, with five retained fixed edges. Dynamic wheel and odometry transforms remain present. A genuinely later subscriber receives the corrected description and static transforms while paused.

This uses the existing [Jazzy robot-state publisher](https://github.com/ros/robot_state_publisher/blob/jazzy/README.md) behavior for fixed URDF joints and retained static transforms. The IMU frame alias is metadata, not a new simulated sensor or a rewritten reading.

## Motion and reset observations

One seed-101 motion trial ran in each of the three course worlds. Each exercised forward, reverse, turn, stop, a held command and pause/resume. Across these trials, 183 lidar messages and 7,293 IMU messages were captured. Turn motion is visible in the IMU stream. Observed distinct-stamp rates remain lidar 5 Hz, IMU approximately 200.01646 Hz, odometry 50 Hz, and wheel joints/clock 1,000 Hz. The slight IMU aggregate offset includes its initial short interval, as in the original reference. Source noise, sensor-rate and physics declarations retain their original hashes; these short traces do not establish noise-distribution equivalence.

The separate obstacles-world reset observation records:

1. Simulation paused at 3.150 s, with the command worker still alive and no clock progress during the pause observation.
2. The command worker exited successfully before reset was requested.
3. Reset returned simulation time to zero and left the backend paused; physical sensor-local poses remained correct.
4. A fresh observer, with no pre-reset TF cache, received the corrected retained transforms and description while paused.
5. Explicit resume produced new IMU/scan timestamps around 1.145 s / 1.000 s and successful sensor TF lookups. No replacement command worker was started.
6. All four owned child processes exited with code zero; both task containers were removed after their runs.

The backend again omitted solver/collision-detector metadata after reset. It remains recorded as `null`, rather than carrying forward old observations. Before reset, live components identify DART, Dantzig and ODE collision detection as in the original reference.

## Limits and next evidence

The correction establishes **local measurement-frame consistency**. ROS wheel odometry is an estimate, not the actual model pose: SDF base frames coincide, while the URDF has a 10 mm base offset and the odometry convention is planar. These trials do not establish complete six-degree-of-freedom world/TF alignment. The native scene must keep actual world pose and estimated odometry distinct and validate how their frames are displayed together.

Seed 101 is profile verification, not held-out native acceptance. No student program was solved or run. Native execution, application run isolation, UI lifecycle, external peer interoperability, diagnostics and GPUI performance remain untested. Three short motion trials cannot determine numerical fidelity margins, confidence intervals, contact-force/penetration bounds or long-term stability.

Next, use this versioned profile for reference-only calibration: settled sensing, known-distance/edge/threshold cases, aligned motion and instrumented contact. Freeze metric definitions, margins, seed sets and analysis before native comparison, as the user accepted. Insufficient or inconclusive evidence blocks release.
