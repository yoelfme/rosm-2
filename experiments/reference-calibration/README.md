# Archived reference-calibration draft

Disposable evidence for [Measure reference variability for first-lab fidelity margins](https://github.com/yoelfme/rosm-2/issues/17). This is not the native application, a completed student FSM, an acceptance suite, or a performance benchmark.

**DRAFT / NOT FROZEN / NOT RUN:** the proposed 188-run batch was never started. After the product scope correction, this course-specific calibration is a superseded, deferred fixture proposal, not a prerequisite for the generic macOS Rust + GPUI robotics platform. Completed instrumentation and coverage pilots remain local evidence; they do not constitute completion of this batch or accepted release margins. Existing raw pilot outputs and their copied plans are preserved unchanged.

## Proposed fixture scope and inputs

`calibration-plan.json` preserves the unexecuted proposal: 18 conditions, ten independent seeds per condition (1001–1010), and eight additional launches of selected seeds. The proposed independent unit is the fresh seeded run within a condition. The eight repeats would not raise the independent count above ten. Seeds 2001–2100 were reserved in the draft and never sampled here; that proposal does not choose an eventual validation sample count.

The pinned ARM64 Ubuntu/Jazzy/Harmonic image, original course worlds, Burger assets, and `burger-measurement-frames-v1` description are unchanged. Only initial pose, observation instrumentation, and explicitly declared wall pacing vary. The physical timestep remains 1 ms; the lidar stays 360 rays at 5 Hz and the IMU stays 200 Hz, with original noise and contact settings.

| Condition family | Worlds / stimuli | Window after settling |
| --- | --- | --- |
| Stationary sensors | Empty, obstacles, corridor | 60 simulated seconds each |
| Obstacle threshold | Measured front distance around 0.48, 0.50, 0.52 m | 10 seconds each |
| Minimum range | Rear ray 180 around 0.10, 0.12, 0.14 m, facing away from the obstacle to keep body clearance | 10 seconds each |
| Maximum range | Corridor front around 3.49 and 3.51 m | 10 seconds each |
| Free motion | Forward, stop, reverse, turn, held command and final stop in all three worlds | 10 seconds each |
| Contact | Perpendicular and 20-degree oblique pushes in obstacles/corridor | 10 seconds each |

Spawn positions for geometric stimuli compensate the measured stationary sensor offset from the instrumentation pilot. Analysis always uses the actual stamped full sensor pose; a nominal label is not proof of the achieved distance. Adjacent silhouette rays and planar interiors remain separate. The independent probe never reads lidar to choose commands and does not implement the student's FSM.

Settling is verified from fresh physical velocity observations: linear and angular speed at most 0.001 m/s and 0.001 rad/s continuously for two simulated seconds, after the manifest's minimum warmup, with a 90-second upper bound. These thresholds qualify measurement windows; they are not accepted native fidelity margins. The instrumentation pilots showed genuine decaying rocking through 30 seconds and reached the criterion around 33–34 seconds. No friction/noise/damping was changed to make this happen.

The declared 5x wall-pacing target shortens collection only. Pinned Gazebo advances by the same 1 ms step even when wall scheduling falls behind. One-seed pilot comparisons at 1x/5x preserve the full accepted-window physical state and applied commands exactly; sensor counts and exact-stamp joins also pass. Noise realizations can differ with asynchronous scheduling. These pilots support this collection method, not a universal equivalence claim or native speedup. Actual wall durations and collection RTF are recorded.

## Instrumentation and analysis

Read [instrumentation-notes.md](instrumentation-notes.md), [sensor-contract.md](sensor-contract.md), and [analysis-notes.md](analysis-notes.md). Link-component caching and contact-depth caching require explicit observation handling. Reporting entities add no physical links, masses, collisions or forces. Original sensor entities supply their own measurement-frame truth.

Warmup truth is retained every 5 ms. After the declared full-rate boundary, stationary/geometry truth stays at 5 ms and motion/contact truth is retained at every 1 ms step. Contact serialization before that boundary is explicitly unavailable. Every accepted window begins after the boundary. Actual physics/sensor rates never change. ROS sensor and odometry messages are recorded in full; the unchanged clock/joint producers are counted, while the truth stream retains actual wheel positions/velocities/commands. All streams are compressed without numerical rounding.

The analyzer distinguishes successful collection from complete evidence. It verifies expected sensor counts, exact timestamp joins, complete truth grids, actual gravity, frame names, held-command publication count, and fresh contact reporting. Failed or incomplete runs remain visible and are excluded explicitly. Repeated seeds quantify repeatability without increasing sample count. Descriptive 95% bootstrap intervals are engineering observations, not accepted release confidence or equivalence intervals.

Signed robot contact wrench, contact torque, solver impulse, and actual motor effort are unavailable in these observations. Raw contact force magnitudes, penetration and tangential slip remain measurable. Do not manufacture missing quantities or substitute wheel odometry for physical motion.

## Historical reproduction procedure

The commands below document the prototype's interface. This batch is deferred and is not scheduled to run. Any future fixture-calibration effort needs its own scoped plan and review; this draft must not be treated as a frozen or approved collection manifest.

Build `libcalibration-observer.so` in the pinned reference image using [CMakeLists.txt](CMakeLists.txt), as described in the instrumentation notes, into `.reference/calibration-build/`. Then:

```sh
experiments/reference-calibration/launch.sh calibration-plan.json calibration-v1
python3 experiments/reference-calibration/analyze.py \
  .reference/calibration-runs/calibration-v1 \
  .reference/calibration-runs/calibration-v1/summary.json \
  --cache .reference/calibration-analysis-cache
```

The launcher creates only its labelled container and removes it on exit. Each run starts fresh Gazebo, bridge and robot-state-publisher processes. Runs are sequential. The runner preserves failed directories, stops on a collection or cleanup failure, and skips a prior successful run only when its plan, collector/profile provenance, and recorded evidence hashes match. It refuses to start a new run below the declared free-space reserve. Do not restart a failed run into the same evidence directory or silently substitute new seeds.

`pilot-plan.json`, `accelerated-pilot-plan.json`, and `coverage-pilot-plan.json` describe the separate instrumentation/coverage experiments. Actual used plans are copied into each evidence root, preserving earlier versions. Completed pilot outputs remain in ignored local evidence directories. This repository retains the prototype source and draft plans; there is no frozen 188-run manifest, completed batch, or final batch evidence archive.

This experiment does not choose meaningful margins, confidence/power, accepted sample counts, or candidate-variance assumptions. [Define correctness, fidelity, and performance release gates](https://github.com/yoelfme/rosm-2/issues/8) must address the platform's scope without treating this course fixture as its organizing principle. This prototype also does not exercise native GPUI, application diagnostics, lifecycle stress, or the user's completed FSM.
