# TurtleBot3 fixture validation study

Status: a validation study for the TurtleBot3 fixture within the [general-purpose native ROS product](../../PRODUCT.md). Benchmark hardware, test-program strategy, reference family, performance experience targets and trial durations, pause/reset behavior, the twelve-topic inventory, the calibration/inconclusive-result policy, and preservation of physical sensor locations while correcting published transforms were accepted for this study. The [pinned Linux reference](../validation/reference-2026-10-15/README.md) and [corrected sensor-frame profile](../validation/sensor-frames-2026-10-15/README.md) have been exercised. No native runtime tests or performance benchmarks have passed. Numerical fixture fidelity margins and remaining measurement definitions are pending.

This fixture does not define the first product milestone or general ROS compatibility. Ordinary packages and workflows need their own cases in [the compatibility coverage decision](https://github.com/yoelfme/rosm-2/issues/13). The [current validation index](../validation/README.md) distinguishes preserved evidence from current priorities; further fixture calibration is not a prerequisite for establishing the general native workspace.

Decision owner: [Define correctness, fidelity, and performance release gates](https://github.com/yoelfme/rosm-2/issues/8).

## What this fixture checks

The TurtleBot3 fixture checks preservation of its Python node's imports and ROS API calls, an adapted macOS launcher where needed, native Apple Silicon execution, message exchange with ordinary Jazzy nodes, and interactive 3D inside an application-owned GPUI interface. Physics and sensors must be Gazebo-equivalent when claiming compatibility for this scenario. These checks exercise part of the product contract; they do not establish broad package or workflow compatibility.

Passing an infrastructure probe does not count as passing the completed FSM fixture. A completed student FSM is not a prerequisite for general product development or release; it is an additional scenario when supplied. A visual mockup does not pass native integration. A successful build does not pass fidelity or performance.

## Accepted fixture validation foundation

The user accepted all three recommendations in the validation discussion:

- **Benchmark machine for this study:** the available Apple M4 Max with 36 GB RAM. Measurements on this machine do not establish performance across all Apple Silicon Macs. Wider hardware coverage and its priority belong to the general compatibility decision.
- **Test-program strategy:** an independent Python infrastructure probe checks the exercised platform behavior. The user's completed FSM, when supplied, adds end-to-end coverage for this course fixture. The probe does not implement the student's exercise, and passing it does not replace running that program when claiming the completed scenario passed.
- **Reference family:** a project-owned, reproducible Ubuntu 24.04 + ROS 2 Jazzy + Gazebo Harmonic environment. Exact packages, robot/world assets and effective settings must be pinned and verified before fidelity comparisons. Matching the instructor's unspecified installation is not a prerequisite.

These foundation choices originally selected only the reference family. The later [reference acquisition](../validation/reference-2026-10-15/README.md) records the concrete package and asset pins and measured behavior. The performance and lifecycle decisions are recorded below.

## Accepted fixture performance and lifecycle

In the next review round, the user answered yes to performance and reset, and requested additional channels:

- **Performance on the selected Mac:** approximately real-time simulation, 30 FPS minimum during the specified 3D interaction workload with a 60 FPS target, and visible UI feedback within 100 ms for at least 95% of interactions. These are requirements, not demonstrated capabilities. Detailed workload/aggregation rules and startup/resource budgets remain to be finalized.
- **Pause/reset:** Pause keeps the fixture's owned Python process alive. Reset stops that process, restores its world state and simulation clock, clears stale live data for the run, and leaves the simulation paused until explicitly started. Preserve source code and previous run logs. This policy does not stop unrelated nodes or externally owned processes.
- **ROS observability:** the user subsequently accepted the [fixture's twelve-topic inventory](first-lab-channels.md): `/scan`, `/cmd_vel`, `/clock`, `/odom`, `/tf`, `/tf_static`, `/joint_states`, `/imu`, `/robot_description`, `/rosout`, `/parameter_events`, and `/diagnostics`. Discover additional topics and inspect messages when definitions/type support are available. Camera/depth, mapping/navigation and other ROS capabilities require additional cases; this fixture does not determine their product priority.

## Reference selection

The course is pinned at `Invimann/robotica-PIA@2f01664321ba9a90516ee93c12f6a9afd1acead8`. Its three worlds and exercise can be reproduced from source, but the referenced root environment files are absent. The launcher resolves installed TurtleBot3 packages without pinning the robot assets. It does not specify the loaded physics engine, integration settings, or endpoint QoS. See the [course requirements evidence](https://github.com/yoelfme/rosm-2/blob/76964133d525c239c9dd61312e2c92081d11e41d/docs/research/tutorial-requirements.md) and [simulation evidence](https://github.com/yoelfme/rosm-2/blob/00581535821a3fa61aa5b7bbc64357a7f9c80790/docs/research/simulation-gpui.md).

Accepted reference family: a documented Ubuntu 24.04, ROS 2 Jazzy, Gazebo Harmonic environment. The [measured reference report](../validation/reference-2026-10-15/README.md) now supplies exact package versions, asset hashes, effective settings and successful reference runs. This is a project-owned comparison reference, not a reconstruction of the instructor's installation.

Keep two comparisons separate:

- **Correctness reference:** establishes expected message, time, physics, and sensor behavior. It can run on Linux, as already permitted.
- **User-experience baseline:** measures the user's current way of running the lab. Record whether it uses a VM, container, remote computer, or another setup. Hardware and rendering differences must accompany any speed comparison. A reference running on different hardware cannot by itself establish a native-Mac speedup.

### Reference manifest required before comparison

| Area | Record |
| --- | --- |
| Runtime | OS/image digest, architecture, Python version, ROS packages, RMW implementation/version, bridge and Gazebo library versions, build flags where relevant. |
| Assets | Course commit; all three world hashes; resolved Burger SDF, description URDF, meshes and included-resource hashes; resource paths and launch adaptations. |
| Physics | Actual loaded engine and plugins, engine versions, timestep, solver/integration settings, gravity, mass/inertia, wheel geometry, contact/friction and acceleration settings. Record effective defaults as well as explicit XML. |
| Sensors | Actual active sensors and plugins, renderer/backend/build, rates, poses, clipping/range parameters, noise configuration and seed policy. A sensor declaration alone is not proof it produces output. |
| ROS | Topic names and full message types, endpoint QoS, namespaces, discovery configuration, clock source, frame tree, launch parameters, and initial pose. |
| Workload | World, scripted inputs and their simulation timestamps, robot count, test duration, camera path, physical viewport pixel size, display scale, render settings, diagnostics enabled, warm/cold classification. |

The pinned upstream Burger asset is now selected for this reference. Its 5 Hz, 360-sample GPU lidar is active, with source Gaussian noise and acceleration/contact properties retained. Comparisons against this fixture must preserve those reference values; other robot models may define different workloads. In particular, an `<ode>` contact element does not prove which physics engine is loaded; live state now identifies DART with the Dantzig solver and ODE collision detector. Gazebo equivalence describes simulation behavior, not physical-robot calibration.

## Proposed fixture acceptance checks

Each result must carry the reference and candidate manifests, fixture revision, raw observations, comparison method, and a pass/fail explanation. Missing observations are **not tested**, never passes. A fixture claim can pass only when its required cases pass; performance cannot compensate for failed fidelity. The product compatibility decision determines which capabilities and cases gate a release; this table does not make the whole course fixture a universal prerequisite.

| Fixture check | Procedure | Required evidence and proposed pass condition |
| --- | --- | --- |
| Native execution | Launch the environment and completed/probe Python node on the declared Mac. Inventory the running processes and loaded runtime. | Python, ROS communication, physics, sensor rendering, and GPUI execute locally and natively. No Linux runtime is required for this fixture. Keep external reference/interop peers identifiable. |
| Python source compatibility | Run the same independent probe on reference and candidate; when supplied, also run the same completed FSM on both. Exercise imports, typed messages, node lifecycle, publisher/subscriber callbacks, logging, timers, node-clock arithmetic, and cleanup. | Source hashes match across runs. Record launcher adaptations separately. The unfinished scaffold reports its actual error/state without being silently solved or counted as a successful completed-program case. |
| Real Jazzy interoperability | Use independently running ordinary Jazzy processes to publish and subscribe across the application boundary. Exercise all twelve accepted topics in their appropriate directions, endpoint discovery, and compatible/incompatible QoS cases. Include late-joining snapshot readers, actual log/parameter events, and observed diagnostic health changes. | Standard messages arrive with correct fields, names and timing. Record peers, middleware, network setup, QoS, and discovery times. Incompatible QoS is diagnosed; an internal loopback alone cannot pass. Application health output must describe real observed state and is checked separately from Gazebo physics/sensor equivalence. |
| Lidar geometry and noise | Use fixed poses in all three worlds and a moving trajectory. Compare full metadata, ray orientation, sensor transform, occlusion, valid ranges, no-return/invalid values, timestamps and cadence. Repeat noise-enabled trials. | Discrete contract fields agree; continuous error and noise statistics satisfy the agreed metric-specific margins. Preserve edge-ray and invalid-reading cases instead of dropping them from the comparison. Noise-disabled diagnostics are labelled and cannot replace acceptance runs. |
| Motion and contacts | Apply scripted forward, reverse, turn, stop and held-command inputs at fixed simulation times. Include obstacle/wall contact and a probe of slip under contact. Compare actual world pose as well as odometry. | Signs and units agree. Acceleration, braking, velocity retention, wheel motion, contact penetration and slip satisfy agreed margins. Collisions and inertia must affect behavior; visual overlap tests alone do not establish contact fidelity. |
| Simulation time | Run the same timed probe at normal speed and while execution is deliberately slowed. Pause/resume and check clock, sensors, commands and callbacks. Exercise reset with the declared lifecycle policy for the run's owned Python process. | Simulation-time durations do not depend on UI frame rate or wall-clock speed. No simulated progress occurs during pause. Reset creates an identifiable new run; stale samples/commands cannot be mistaken for the new run. Detailed callback/reset expectations are compared with the reference and reviewed before freezing this fixture check. |
| Native 3D interaction | Run real physics and sensors while orbiting/panning/zooming the camera, selecting the robot/sensor, resizing the window, inspecting ROS data, and controlling the simulation and Python process. | App-owned controls and meaningful scene interactions operate on live state inside GPUI. Existing simulator UI embedding, an inert image, or a disconnected mock scene cannot pass. Verify that displayed state/timestamps correspond to the active run. |
| Faults and lifecycle | Exercise missing scan, incompatible QoS, Python exception, unfinished TODOs, simulator/renderer startup failure, stop, restart and app exit. | Attribute failures to their source; preserve original diagnostic text; distinguish stopped Python from paused simulation. App-owned child processes are cleaned up. Last-velocity/stop behavior is recorded explicitly rather than assuming a final zero command was delivered. |
| Completed course scenario, when supplied | Run the same completed FSM and constants in all three worlds; capture received scans, commands, state-transition logs, simulated timestamps and robot motion. | The completed program behaves consistently with the reference within the accepted fidelity margins. Use the program's actual turn duration/speed; do not infer 90-degree turns from prose. Infrastructure-only success does not establish that this scenario passed, and this scenario does not define general product readiness. |

The user accepted the [expanded fixture topic inventory](first-lab-channels.md), including seven additions, their producer capabilities for this scenario, and extensible inspection. Preserve sensor fidelity in the chosen reference. Verify active sensor outputs and frame publishers when establishing the concrete reference profile; do not infer them, a localization transform, or a complete animated joint tree from asset declarations and launch comments.

### Sensor-frame audit and accepted correction policy

The saved runtime state, received static transforms and expanded description establish two local geometry discrepancies:

| Measurement frame | Physical sensor origin relative to simulator `base_link` (m) | Published URDF origin relative to `base_link` (m) |
| --- | --- | --- |
| IMU | `(0, 0, 0)` | `(-0.032, 0, 0.068)` |
| Lidar | `(-0.032, 0, 0.171)` | `(-0.032, 0, 0.172)` |

Both local orientations are identity. The IMU header is `turtlebot3_burger/imu_link/tb3_imu`, which is absent from the URDF tree. The lidar header already says `base_scan`, but that name alone does not establish correct geometry. Evidence: [expanded URDF](../validation/reference-2026-10-15/provenance/burger.urdf), [received transforms](../validation/reference-2026-10-15/trials/empty-motion-42a/result.json), and [serialized runtime state](../validation/reference-2026-10-15/trials/empty-motion-42a/runtime-state.pbtxt.gz).

The SDF fixed-joint pose does not relocate the child link to the URDF mounting position. It describes the joint frame relative to its child; link and sensor poses have their own frame semantics. The runtime observations agree with the [SDFormat 1.8 joint definition](https://raw.githubusercontent.com/gazebosim/sdformat/sdf14/sdf/1.8/joint.sdf) and [official pose/frame semantics](https://sdformat.org/tutorials/specification/pose_frame_semantics/1.7/).

**Accepted:** preserve the measured physical sensor locations and correct the description, message-frame mapping and transforms in a new, versioned reference profile. Apply the same contract to Linux and the native candidate. Do not merely rename the IMU header while leaving its transform at a different measurement location. Do not overwrite the dated reference evidence.

The user selected this policy instead of moving simulated sensors to the vendor description's mounting locations. The correction preserves the student's Python imports and API calls. The verification profile corrects the two URDF origins and adds a fixed identity alias from `imu_link` to the existing scoped IMU message frame. This connects the actual header to its measurement location without rewriting sensor messages or changing simulator SDF assets.

Before treating either profile as verified, compare sensor-to-physical-base poses, message headers and TF numerically; check unique transform authority, late joining, motion, turns and reset. Preserve the measured publication rates and noise. Reconcile the physical base and ROS odometry conventions explicitly: the SDF base frames coincide, while the description includes a 10 mm base offset and wheel odometry is planar. The confirmed local lidar discrepancy is 1 mm; adding these different conventions does not establish an 11 mm world-space error. Full scene/TF alignment remains a verification requirement.

The [measured corrected profile](../validation/sensor-frames-2026-10-15/README.md) now passes local sensor-pose checks, real Jazzy TF lookups, retained-reader checks and motion in all three worlds, plus a separate worker-stop/reset/resume observation. Original simulator assets and noise declarations remain unchanged. This verifies local frame consistency in Linux; native scene/world alignment and statistical fidelity still require their own evidence.

### Accepted fixture pause and reset behavior

The user accepted this observable policy for the fixture's owned simulation run and Python process. It does not authorize stopping unrelated or externally owned ROS processes:

- Pause freezes simulation progress while keeping the run's owned Python process alive. Report simulation and Python status separately; do not claim that every Python callback or wall-time activity stops during pause.
- Reset stops that Python process before resetting its world state and simulation time, and starts a new identifiable run. The world returns to its initial pose/state, incoming data from the previous run is rejected, and that run's live inspectors are cleared.
- Reset finishes with this simulation paused and its Python process stopped. The user explicitly starts the next run. Preserve source files and prior run logs, with logs labelled by run so they cannot be mistaken for current data.
- Do not show reset as complete if stopping Python or resetting the backend failed. Keep the original diagnostic available and avoid starting a replacement run over a partially reset session.

The implementation mechanism, button layout and lifecycle of broader multi-node workspaces belong to the architecture and workspace-workflow decisions. This policy specifies the observable outcome needed for fixture acceptance.

## Choosing fixture fidelity margins

Proposed method:

1. Measure repeatability of the selected reference first, with its original noise/contact settings and a recorded set of seeds and initial conditions.
2. Separate exact contracts (types, units, names, ray count, frames and time domain) from continuous quantities (range error, pose, acceleration, contact response, timing jitter and noise statistics).
3. Define a margin for each continuous metric in physical units and justify it against both reference variability and the learning task. No single percentage applies to all metrics. Near the FSM's obstacle threshold, compare stimulus-response cases as well as aggregate range error.
4. Freeze the metric table, sample counts, seed sets, aggregation and failure policy before examining candidate results. Use separate calibration and validation trials. Increasing a margin after a failure is a reviewed contract change.
5. For noisy quantities, require confidence intervals for candidate-reference differences to lie inside the chosen equivalence margins. Failure to detect a statistical difference is not proof of equivalence. Include contact/edge cases separately so average results cannot conceal them.

The initial robot/runtime reference is now pinned and measured. The sensor-correction and inconclusive-result policies are accepted; per-metric margins and statistical trial counts remain to be decided. The short calibration set does not establish confidence bounds or sufficient coverage for every fidelity gate. Bit-for-bit stochastic trajectories are not proposed as a universal requirement. Reduced noise, altered friction, simplified contacts, fewer rays or lowered sensor rates cannot be used to make performance pass.

### Calibration coverage needed before freezing margins

The existing 18 trials are useful pilots, not 18 independent repeats of each condition. Each world has only three unique motion seeds, plus a repeated seed 42; each obstructed world has three contact seeds. In particular, the two obstacle seed-42 motion trials have identical seven-sample stationary ray-0 sequences. A repeated seed tests reproducibility; it cannot be counted as an independent noise realization.

| Comparison | Evidence already available | Additional calibration needed |
| --- | --- | --- |
| Lidar geometry and invalid returns | Full 360-ray messages, geometry metadata, finite values and both positive and negative infinity. Across the final traces there are 146,832 finite, 197,550 positive-infinity and 18,498 negative-infinity readings; no NaNs were observed. | Known-pose targets, ray-edge/occlusion cases, minimum/maximum range cases, and separate checks for every invalid/no-return class. Establish the meaning of negative-infinity returns against the pinned sensor implementation; do not merge them into a generic no-return count. |
| Lidar noise and obstacle threshold | Seven stationary front-ray samples per obstacle motion trial; preserved configured noise. | Longer fixed-pose trials with independent seeds, means and spread in metres, temporal dependence, and stimulus cases around the course's default 0.50 m threshold. Keep the infrastructure stimulus independent of the student's unfinished FSM. |
| IMU geometry, bias and noise | Raw angular velocity, acceleration, orientation, covariance and stamps. | Correct frame contract; verified stationary and controlled-turn cases; physical motion/acceleration ground truth in the measurement frame. Early settling samples contain actual rocking and cannot isolate sensor noise. |
| Free motion and command response | Forward, reverse, turn, stop and held-command traces; wheel odometry and world poses. | Aligned, sufficiently frequent world pose/velocity measurements and repeatable command timing. Compare translation (m), rotation (rad), speed (m/s), angular speed (rad/s), and response time (simulation s) separately. |
| Contact and slip | World displacement differs from wheel odometry in six contact trials; actual collision response is visible. | Time-resolved contact/geometry measurements for penetration, contact onset/release and slip. Existing snapshots and wheel motion alone cannot supply a contact-force or maximum-penetration margin. |
| Time and lifecycle | Distinct-stamp rates, a short pause interval and a separate stop/reset observation. | Slowdown, timestamp regressions, stale data/commands across runs, repeated lifecycle cycles and fault recovery. Repeated arrivals with frozen stamps must not count as simulated progress. |

Proposed statistical unit: an independent trial within a declared world, initial pose and stimulus condition. Thousands of rays or 200 Hz IMU samples from one run do not create thousands of independent trials. Retain within-run timing/dependence, report conditions separately, and use repeated seeds only for repeatability checks.

**Accepted evidence policy:** separate calibration and validation; freeze metric-specific tolerances before evaluating the native candidate. Insufficient evidence or an inconclusive equivalence comparison cannot pass the claimed capability. If a release claims that capability, its required evidence remains a blocker; this does not make every TurtleBot3 experiment a prerequisite for unrelated product work. No numerical margin or final sample count was accepted by that policy choice.

Recommended analysis procedure: justify margins from educational significance and reference variability; freeze sample counts, seed sets and analysis before evaluating the candidate. Choose sample counts from calibration variability, desired confidence and equivalence margins rather than declaring a universal number sufficient. A demonstrated violation fails. Additional sampling follows a predeclared rule; do not repeatedly retest until a favourable interval appears. A different reference profile requires its own manifest and calibration record.

## Fixture performance targets and proposed measurement protocol

Accepted benchmark hardware for this study: the available M4 Max / 36 GB Mac. Broader hardware and language priorities belong to [the compatibility coverage decision](https://github.com/yoelfme/rosm-2/issues/13); supported macOS versions remain a distribution decision. Record actual OS/build, power mode, display, temperature/thermal state and competing workloads on every run.

Proposed fixture workload: one Burger in each supplied world, full reference physics/sensors, the same Python probe, a live 3D viewport, active topic inspection and logs. Include every accepted fixture channel's producer and inspection cost; a reduced five-topic benchmark cannot establish performance for this workload. Fix physical viewport pixels and a scripted camera/input sequence. Include interactive camera movement while physics runs; test a paused scene separately so an idle UI's lack of redraws is not counted as poor frame rate. Other ROS projects require representative benchmarks of their own; this workload is not the product's default organization or universal readiness test.

Accepted durations for this fixture benchmark: five 60-second runs per world, plus a 30-minute resource/lifecycle run. Assess the 30 FPS minimum throughout camera movement. The real-time/FPS/UI targets are accepted, but have not been measured. Report each run and the aggregate; keep cold setup, cold launch, and warm launch separate.

For a reproducible implementation of those accepted choices, the recommended detailed protocol is:

- Fix the viewport's physical pixel dimensions, display scale, render quality, camera/input trace and inspection layout before comparisons. Include the actual 5 Hz lidar, approximately 200 Hz IMU, 50 Hz odometry and 1,000 Hz joints/clock, plus the other accepted producers and real application diagnostics.
- Measure all fifteen active runs separately. Use a declared warm-up and record every exclusion. Exclude only scripted pauses/startup from active simulation progress; unexplained stalls remain in the measurements.
- Evaluate presented frames in rolling one-second windows during continuous camera movement, including intervals crossing window boundaries. An idle paused view is a separate case. Record presentation timing, p95 intervals and the longest stall; render-loop iterations are not presented frames.
- For UI feedback, retain input and visible-feedback timestamps per interaction class (camera, selection, inspection and simulation-run controls). Report both acknowledgement and operation completion; a pending indicator does not prove a completed pause/reset. Freeze interaction counts before benchmarking and assess each class rather than allowing frequent camera events to hide slow controls.
- Use the 30-minute fixture run to exercise each world, pause/resume, its owned Python process restart, simulation-run reset and world replacement. Capture the whole owned process tree, failures and resource growth. Freeze the sequence before running it; success does not establish a numerical memory-leak bound without an agreed budget.

These details are proposals for the test contract. No native benchmark was run to produce them.

| Measure | Accepted target or pending budget | Measurement definition |
| --- | --- | --- |
| Simulation progress | Accepted: sustain approximately real time at a requested 1x speed. | Proposed numerical definition: mean real-time factor 0.98–1.02, with each rolling 10-second window 0.95–1.05. The upper bound also checks that requested 1x execution does not run materially too fast. Real-time factor is elapsed simulation time divided by monotonic wall time, excluding deliberate pause and startup. Measure sensor cadence in simulation time as well. These numerical bounds remain pending. |
| Interactive 3D | Accepted: 60 FPS target; 30 FPS minimum throughout the specified camera-motion workload. | Accepted floor: at least 30 presented frames in every moving-camera second. Evaluate rolling one-second windows and also report p95 presented-frame intervals and the longest stall. This replaces the earlier p95-only proposal. |
| UI response | Accepted: visible feedback within 100 ms for at least 95% of interactions. | Measure selection, camera and control feedback. A pending indicator is distinct from a completed simulator operation; report both latencies. |
| Startup | Measure cold and warm fixture readiness before choosing a budget. | Start at app/fixture launch; end when its scene, clock and required sensors are ready. Do not stop the timer at a window appearing. Exclude downloads only for the explicitly warm measurement. A nonsimulation workspace has a different readiness condition. |
| Resources | Measure before selecting a RAM/CPU budget. | Peak and steady-state memory for the whole owned process tree, CPU/GPU load, swap, and growth across repeated runs. A small GPUI process does not establish a small total runtime. |

Any speedup claim must compare matching assets, physics/sensors, workload, render resolution and measurement definitions. Differences in the comparison environment must be disclosed. This benchmark can establish usable behavior for its declared workload even if the user's previous environment cannot be reproduced; a claim of being faster would remain unproven.

## Accepted fixture decisions retained

The fixture's performance experience targets, test durations/frame-rate floor, pause/reset behavior, expanded topic scope, calibration policy and sensor correction policy remain recorded. [Capture the pinned Jazzy and Harmonic reference behavior](https://github.com/yoelfme/rosm-2/issues/15) supplies the Linux pins and initial observations; [Verify the corrected sensor-frame reference profile](https://github.com/yoelfme/rosm-2/issues/16) supplies the corrected local transforms and verification evidence. Any later calibration must identify that profile and preserve its actual publication rates. Camera/depth, mapping/navigation, other languages and hardware workflows are governed by general compatibility coverage, not deferred by this fixture's limitations.

## Remaining fixture evidence and decisions

- Match the [verified local sensor-frame profile](../validation/sensor-frames-2026-10-15/README.md) in the native candidate and verify scene/world versus odometry presentation. Do not infer physical equivalence from matching topic names.
- Finalize measurement definitions for the accepted performance targets, the workload/protocol, and startup/resource budgets.
- [Reference-variability research](https://github.com/yoelfme/rosm-2/issues/17) can inform fixture-specific margins if that comparison is prioritized. The proposed 188-run batch was not started. Agree metric-specific margins and trial counts before evaluating a native candidate for the claimed fixture capability; inconclusive comparisons cannot pass it. Completing this calibration is not a prerequisite for general native workspace development.
- The user accepted all three recommendations in the latest round: performance durations and frame-rate floor, calibration/inconclusive-result policy, and sensor-frame correction policy. Exact numerical RTF bounds, interaction counts and startup/resource budgets were not part of those three choices and remain pending.
- Validate native topic producers and configuration against the measured reference; verify application-owned diagnostics separately. Topic scope and pause/reset behavior are already accepted. The Linux backend reset observation does not prove native run isolation or stale-buffer rejection.

This document is a fixture study linked from the validation issue. The disposable reference harness acquires evidence; it is not the native implementation or complete product acceptance suite. This document does not resolve general release criteria, select the architecture or first milestone, or claim that the application meets the product contract.
