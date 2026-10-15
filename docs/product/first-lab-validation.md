# First-lab validation proposal

Status: benchmark hardware, test-program strategy, and reference family accepted; detailed gates remain proposed. No runtime tests or benchmarks have been run. Exact dependency/asset pins and numerical budgets are still pending.

Decision owner: [Define correctness, fidelity, and performance release gates](https://github.com/yoelfme/rosm-2/issues/8).

## What is already required

The agreed first milestone preserves the completed Python node's imports and ROS API calls, permits an adapted macOS launcher, runs natively on Apple Silicon, exchanges messages with ordinary Jazzy nodes, and provides interactive 3D inside an application-owned GPUI interface. Physics and sensors must be Gazebo-equivalent for the course scenario. These gates operationalize those requirements; they do not reopen them.

Passing an infrastructure probe does not count as passing the completed FSM lab. A visual mockup does not pass native integration. A successful build does not pass fidelity or performance.

## Accepted validation foundation

The user accepted all three recommendations in the validation discussion:

- **First benchmark machine:** the available Apple M4 Max with 36 GB RAM. Lower-end Apple Silicon validation is a later target; measurements on this machine do not establish performance across all Apple Silicon Macs.
- **Test-program strategy:** an independent Python infrastructure probe checks the platform, followed by the user's completed FSM for end-to-end course acceptance. The probe does not implement the student's exercise, and passing it does not replace running the completed FSM.
- **Reference family:** a project-owned, reproducible Ubuntu 24.04 + ROS 2 Jazzy + Gazebo Harmonic environment. Exact packages, robot/world assets and effective settings must be pinned and verified before fidelity comparisons. Matching the instructor's unspecified installation is not a prerequisite.

These choices do not accept the proposed FPS/latency budgets, select a final robot/runtime revision, or establish that a reference environment has already been built.

## Reference selection

The course is pinned at `Invimann/robotica-PIA@2f01664321ba9a90516ee93c12f6a9afd1acead8`. Its three worlds and exercise can be reproduced from source, but the referenced root environment files are absent. The launcher resolves installed TurtleBot3 packages without pinning the robot assets. It does not specify the loaded physics engine, integration settings, or endpoint QoS. See the [course requirements evidence](https://github.com/yoelfme/rosm-2/blob/76964133d525c239c9dd61312e2c92081d11e41d/docs/research/tutorial-requirements.md) and [simulation evidence](https://github.com/yoelfme/rosm-2/blob/00581535821a3fa61aa5b7bbc64357a7f9c80790/docs/research/simulation-gpui.md).

Accepted reference family: a documented Ubuntu 24.04, ROS 2 Jazzy, Gazebo Harmonic environment. Its exact package versions, asset hashes and effective settings remain to be pinned. It becomes the verified comparison reference after successful reference runs; it must not be described as a reconstruction of the instructor's installation.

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

The inspected upstream Burger asset is a candidate, not a selected reference. Its source declares a 5 Hz, 360-sample GPU lidar with Gaussian noise, and acceleration/contact properties. Acceptance must preserve the selected reference's values. In particular, an `<ode>` contact element does not prove which physics engine is loaded. Gazebo equivalence describes simulation behavior, not physical-robot calibration.

## Proposed acceptance gates

Each result must carry the reference and candidate manifests, fixture revision, raw observations, comparison method, and a pass/fail explanation. Missing observations are **not tested**, never passes. A release gate can pass only when all of its required cases pass; performance cannot compensate for a failed fidelity gate.

| Gate | Procedure | Required evidence and proposed pass condition |
| --- | --- | --- |
| Native execution | Launch the environment and completed/probe Python node on the declared Mac. Inventory the running processes and loaded runtime. | Python, ROS communication, physics, sensor rendering, and GPUI execute locally and natively. No Linux runtime is required for the lesson. Keep external reference/interop peers identifiable. |
| Python source compatibility | Run the same independent probe on reference and candidate; later run the same user-supplied completed FSM on both. Exercise imports, typed messages, node lifecycle, publisher/subscriber callbacks, logging, timers, node-clock arithmetic, and cleanup. | Source hashes match across runs. Record launcher adaptations separately. The unfinished scaffold reports its actual error/state without being silently solved or counted as a successful lesson. |
| Real Jazzy interoperability | Use an independently running ordinary Jazzy process to publish and subscribe across the application boundary. Exercise `/cmd_vel`, `/scan`, and `/clock`, endpoint discovery, and compatible/incompatible QoS cases. | Standard messages arrive in the intended direction with correct fields, names and timing. Record peers, middleware, network setup, QoS, and discovery times. Incompatible QoS is diagnosed; an internal loopback alone cannot pass. |
| Lidar geometry and noise | Use fixed poses in all three worlds and a moving trajectory. Compare full metadata, ray orientation, sensor transform, occlusion, valid ranges, no-return/invalid values, timestamps and cadence. Repeat noise-enabled trials. | Discrete contract fields agree; continuous error and noise statistics satisfy the agreed metric-specific margins. Preserve edge-ray and invalid-reading cases instead of dropping them from the comparison. Noise-disabled diagnostics are labelled and cannot replace acceptance runs. |
| Motion and contacts | Apply scripted forward, reverse, turn, stop and held-command inputs at fixed simulation times. Include obstacle/wall contact and a probe of slip under contact. Compare actual world pose as well as odometry. | Signs and units agree. Acceleration, braking, velocity retention, wheel motion, contact penetration and slip satisfy agreed margins. Collisions and inertia must affect behavior; visual overlap tests alone do not establish contact fidelity. |
| Simulation time | Run the same timed probe at normal speed and while execution is deliberately slowed. Pause/resume and check clock, sensors, commands and callbacks. Exercise reset with a declared Python lifecycle policy. | Simulation-time durations do not depend on UI frame rate or wall-clock speed. No simulated progress occurs during pause. Reset creates an identifiable new run; stale samples/commands cannot be mistaken for the new run. Detailed callback/reset expectations are compared with the reference and reviewed before freezing this gate. |
| Native 3D interaction | Run real physics and sensors while orbiting/panning/zooming the camera, selecting the robot/sensor, resizing the window, inspecting ROS data, and controlling the simulation and Python process. | App-owned controls and meaningful scene interactions operate on live state inside GPUI. Existing simulator UI embedding, an inert image, or a disconnected mock scene cannot pass. Verify that displayed state/timestamps correspond to the active run. |
| Faults and lifecycle | Exercise missing scan, incompatible QoS, Python exception, unfinished TODOs, simulator/renderer startup failure, stop, restart and app exit. | Attribute failures to their source; preserve original diagnostic text; distinguish stopped Python from paused simulation. App-owned child processes are cleaned up. Last-velocity/stop behavior is recorded explicitly rather than assuming a final zero command was delivered. |
| Completed course scenario | Run the same completed FSM and constants in all three worlds; capture received scans, commands, state-transition logs, simulated timestamps and robot motion. | The completed program behaves consistently with the reference within the accepted fidelity margins. Use the program's actual turn duration/speed; do not infer 90-degree turns from prose. Infrastructure-only success does not close this gate. |

The course launch additionally exposes `/odom` and `/tf` for debugging. The current recommendation is to include both alongside `/scan`, `/cmd_vel`, and `/clock`, and preserve every sensor actually active in the pinned reference. This recommendation is awaiting the user's answer. Verify active sensor outputs and frame publishers in the reference before freezing the inventory; do not infer them, a localization transform, or a complete animated joint tree from asset declarations and launch comments.

### Proposed pause and reset behavior

This policy is awaiting the user's answer:

- Pause freezes simulation progress while keeping the Python process alive. Report simulation and Python status separately; do not claim that every Python callback or wall-time activity stops during pause.
- Reset stops the Python process before resetting world state and simulation time, and starts a new identifiable run. The world returns to its initial pose/state, incoming data from the previous run is rejected, and live inspectors are cleared.
- Reset finishes with the simulation paused and Python stopped. The learner explicitly starts the next run. Preserve source files and prior run logs, with logs labelled by run so they cannot be mistaken for current data.
- Do not show reset as complete if stopping Python or resetting the backend failed. Keep the original diagnostic available and avoid starting a replacement run over a partially reset session.

The implementation mechanism and button layout belong to the architecture and learning-workflow decisions. This proposal specifies the observable outcome needed for acceptance.

## Choosing fidelity margins

Proposed method:

1. Measure repeatability of the selected reference first, with its original noise/contact settings and a recorded set of seeds and initial conditions.
2. Separate exact contracts (types, units, names, ray count, frames and time domain) from continuous quantities (range error, pose, acceleration, contact response, timing jitter and noise statistics).
3. Define a margin for each continuous metric in physical units and justify it against both reference variability and the learning task. No single percentage applies to all metrics. Near the FSM's obstacle threshold, compare stimulus-response cases as well as aggregate range error.
4. Freeze the metric table, sample counts, seed sets, aggregation and failure policy before examining candidate results. Use separate calibration and validation trials. Increasing a margin after a failure is a reviewed contract change.
5. For noisy quantities, require confidence intervals for candidate-reference differences to lie inside the chosen equivalence margins. Failure to detect a statistical difference is not proof of equivalence. Include contact/edge cases separately so average results cannot conceal them.

Still to decide: the exact robot/runtime reference, per-metric margins, statistical trial counts, and policy for inconclusive results. Bit-for-bit stochastic trajectories are not proposed as a universal requirement. Reduced noise, altered friction, simplified contacts, fewer rays or lowered sensor rates cannot be used to make performance pass.

## Performance protocol and proposed budgets

Accepted first benchmark hardware: the available M4 Max / 36 GB Mac. Validate lower-end Apple Silicon separately at a later stage. Supported macOS versions remain a distribution decision. Record actual OS/build, power mode, display, temperature/thermal state and competing workloads on every run.

Proposed workload: one Burger in each supplied world, full reference physics/sensors, the same Python probe, a live 3D viewport, active topic inspection and logs. Fix physical viewport pixels and a scripted camera/input sequence. Include interactive camera movement while physics runs; test a paused scene separately so an idle UI's lack of redraws is not counted as poor frame rate.

Proposed measurement procedure: after a declared warm-up, capture five 60-second runs per world, plus a 30-minute resource/lifecycle run. Report each run and the aggregate; keep cold setup, cold launch, and warm launch separate. These durations and budgets are proposals awaiting discussion, not measured capabilities.

| Measure | Proposal for discussion | Definition |
| --- | --- | --- |
| Simulation progress | Sustain approximately real time at a requested 1x speed; candidate threshold mean real-time factor at least 0.98, with each 10-second window at least 0.95. | Elapsed simulation time divided by monotonic wall time, excluding deliberate pause and startup. Measure sensor cadence in simulation time as well. |
| Interactive 3D | 60 FPS target; 30 FPS minimum during the specified camera-motion workload. | Candidate gate: p95 presented-frame interval at most 33.3 ms. Record long stalls separately; average FPS alone is insufficient. |
| UI response | p95 input-to-visible-feedback at most 100 ms. | Measure selection, camera and control feedback. A pending indicator is distinct from a completed simulator operation; report both latencies. |
| Startup | Measure cold and warm readiness before choosing a release budget. | Start at app/lesson launch; end when the scene, clock and required sensors are ready. Do not stop the timer at a window appearing. Exclude downloads only for the explicitly warm measurement. |
| Resources | Measure before selecting a RAM/CPU budget. | Peak and steady-state memory for the whole owned process tree, CPU/GPU load, swap, and growth across repeated runs. A small GPUI process does not establish a small total runtime. |

Any speedup claim must compare matching assets, physics/sensors, workload, render resolution and measurement definitions. Differences in the comparison environment must be disclosed. The first gate should establish usable behavior even if the user's previous environment cannot be reproduced; a claim of being faster would remain unproven.

## Current review round

1. Accept approximately real-time simulation, a 30 FPS minimum during the stated 3D interaction workload (60 FPS target), and UI feedback within 100 ms for at least 95% of interactions on the selected Mac? Recommendation: yes. The table above proposes the precise measurement definitions; startup/resource budgets and the measurement protocol still require agreement.
2. Accept the pause/reset policy above: keep Python alive during pause; stop Python and reset world/time on Reset; preserve code/history and leave the lesson paused until explicitly started? Recommendation: yes.
3. Expose `/scan`, `/cmd_vel`, `/clock`, `/odom`, and `/tf`, while preserving every sensor actually active in the pinned reference? Recommendation: yes. The reference audit establishes the concrete active-sensor inventory.

## Remaining evidence and decisions

- Pin the concrete reference packages, robot assets and effective settings; verify reference behavior and active sensors. Selecting the reference family does not supply these facts.
- Agree numerical performance budgets and the measurement protocol, including startup and resources.
- Calibrate reference variability, then agree metric-specific fidelity margins, trial counts and treatment of inconclusive comparisons before evaluating the candidate.
- Confirm reset/Python lifecycle and first-lab ROS observability through the current review round.

This document is a review artifact linked from the validation issue. It does not resolve that issue, select the architecture, implement a test harness, or claim the application meets these requirements.
