# ROSM-2 implementation specification

Status: **accepted on 2026-10-15 (workspace date)**. The user accepted the published specification and roadmap as the final implementation handoff. The underlying scope, architecture, release gates, UX and distribution decisions are accepted. This synthesis and the [phased roadmap](ROADMAP.md) are owned by [Agree the implementation specification and phased roadmap](https://github.com/yoelfme/rosm-2/issues/11); their final acceptance is recorded there. This document does not claim a working product or a passed release gate.

## Product and first release

**2026-10-18 development amendment:** the current engineering increment is built
from source and verified locally. Developer ID signing and hosted CI are deferred
and no longer block Phase 1 development acceptance. The
[local validation policy](docs/development/local-validation.md) defines this
stage; the future binary distribution and G1–G7 release requirements below remain
in force. Independent LAN and calibration claims still require their own evidence.

Build a general-purpose ROS-compatible robotics platform for macOS, with Rust application code and an application-owned GPUI interface. Users bring ordinary ROS workspaces, packages, launch files, interfaces and running systems. Make those projects easier to prepare, execute, inspect and troubleshoot while preserving familiar ROS concepts and behavior. Projects without a simulator are first-class workflows.

The first usable release is a native Apple Silicon environment for the declared Python 3.12/ROS 2 Jazzy workflows, with integrated interactive 3D and Gazebo Harmonic-equivalent physics/sensors within validated profiles. Reuse upstream native ROS and simulation dependencies in isolated processes. Rust owns application behavior, workspace management, supervision and presentation; the dependency tree is not required to be entirely Rust. Normal use requires no Linux VM or container. Independent Linux systems supply reference and interoperability evidence.

The product serves people developing, researching, operating and learning robotics. Tutorials and the TurtleBot3 FSM package are compatibility fixtures. They do not define the audience, navigation, architecture, required first demonstration or first release. Do not implement the student's FSM TODOs as platform work.

The first usable release requires **all G1–G7 gates together**. Earlier engineering increments may demonstrate a narrow supported path, but they must display unmet foundation gates and must not be relabeled as the agreed first usable release.

## Contract authority and traceability

GitHub decision comments hold acceptance and changes. This specification is the implementation entry point; the detailed contracts below supply exact requirements. The roadmap sequences those requirements and does not reduce them. A conflicting summary must be corrected against the accepted decision rather than treated as an implicit scope change.

| Contract | Governs | Owning decision |
| --- | --- | --- |
| [Product charter](PRODUCT.md) | Audience, purpose, native experience and general-purpose boundary | [Wayfinding map](https://github.com/yoelfme/rosm-2/issues/1) |
| [Compatibility coverage](docs/product/compatibility-coverage.md) and [first-release scope](docs/product/first-release-scope.md) | Capability breadth, fixture pins, subsequent coverage and tutorial accounting | [Define generic ROS compatibility coverage and milestone criteria](https://github.com/yoelfme/rosm-2/issues/13) |
| [Runtime architecture](docs/product/runtime-architecture.md) | Process, provider, protocol, ownership and state contracts | [Choose the runtime, language, simulator, and UI boundaries](https://github.com/yoelfme/rosm-2/issues/7) |
| [Release gates](docs/product/release-gates.md) | G1–G7, C01–C16, I01–I06, six simulation configurations, calibration and measurement procedures | [Define correctness, fidelity, and performance release gates](https://github.com/yoelfme/rosm-2/issues/8) |
| [Workspace UX](docs/product/workspace-ux.md) | Workbench layout, user journeys, controls, viewers and accessibility | [Prototype the general ROS workspace experience](https://github.com/yoelfme/rosm-2/issues/9) |
| [Distribution](docs/product/distribution.md) | Installation, platform policy, immutable payloads, dependencies, offline use, maintenance and recovery | [Choose reproducible installation and dependency maintenance](https://github.com/yoelfme/rosm-2/issues/10) |
| [Validation evidence index](docs/validation/README.md) | What has actually been measured and the limits of each result | [Prove native ROS execution and owned GPUI integration](https://github.com/yoelfme/rosm-2/issues/12) |

Use the [glossary](GLOSSARY.md) consistently. The consequential reuse and viewport decisions are recorded in [native dependency reuse](docs/adr/0001-native-ros-and-simulation-reuse.md) and [independent owned viewport](docs/adr/0002-independent-owned-viewport.md).

## Required workflows

| User outcome | Required behavior | Acceptance coverage |
| --- | --- | --- |
| Prepare an ordinary project | Open its directory in place; discover packages/resources; select an immutable runtime and ordered overlays; preview exact dependencies; build Python and custom-interface packages with the declared toolchain; open source in the user's editor. Opening a directory alone executes no project code. | G1; C01, C03, C09, C16 |
| Run without simulation | Launch existing programs with arguments, names/remapping and YAML; inspect original logs and observed process state; use nodes, topics, services, actions, parameters and TF through their existing ROS APIs. | C02–C11, C14–C16; G5 |
| Inspect connected systems | Discover the actual graph, type and QoS metadata; decode available custom types; distinguish missing type support, missing producer, incompatible QoS and disconnected observer. Work without an owned run. | C03–C08, C11, C14; I01–I06 |
| Use an owned 3D scene | Load declared descriptions/assets; orbit/pan/zoom/focus; pick an entity and inspect it; show independent sensor images/depth and TF/point clouds; control the selected simulation. Camera navigation must not move a sensor. | G4–G6; C10, C11, C14, C15 |
| Record and replay | Select topics and MCAP or SQLite3; retain format, type, timing and loss evidence; inspect bags and replay with the declared clock/rate/topic options. App replay defaults to an isolated domain; deliberate sharing is explicit. CLI playback uses its selected domain normally. | C13, C14, C16; G7 |
| Manage node lifecycle | Inspect states and available transitions; request configure/activate/deactivate/cleanup/shutdown; show rejected or failed transitions independently of process state. | C12, C14, C16 |
| Recover and investigate | Stop only owned execution; expose timeouts/crashes; preserve run identity, command, environment, logs and bags; distinguish historical data from live observations. | C15; G7 |
| Work with upstream Jazzy | Exchange standard and independently generated custom messages, services/actions, parameters and QoS cases with independent Mac nodes and the separately hosted Ubuntu 24.04/Jazzy/Fast DDS peer. | G3; I01–I06 |

The exact assessed API/CLI subset is in the release-gate contract, including `colcon`, `ros2 run/launch`, graph inspection, parameters, interfaces, lifecycle and bags. An unlisted API or option is unassessed until evidence is added. Source compatibility, package/build compatibility, command/launcher adaptation and wire interoperability are separate result dimensions.

## Implementation boundaries

Implement the following responsibilities behind explicit interfaces. Concrete crate/file names and internal Rust types can be chosen during implementation; they must preserve these boundaries.

| Component | Responsibility and boundary |
| --- | --- |
| Rust application core | Workspace, observation context, run and generation identities; desired versus observed state; capability records; configuration and history. Shared by GPUI and CLI. |
| Rust supervisor | Start owned processes with explicit argv/cwd/environment; retain their identities and logs; enforce health leases and staged shutdown; reap descendants. It has no authority to terminate externally discovered nodes. |
| Workspace/runtime provider | Resolve the locked environment, discover packages/entrypoints, plan dependencies, invoke builds, describe launches, coordinate owned execution and report capabilities. The initial internal provider is Jazzy/Python 3.12/Fast DDS. |
| Native ROS adapter | Use upstream `rclpy` and installed type support for introspection and supported operations; recording/replay adapters use the selected native runtime. User programs communicate directly through ordinary ROS, without the UI protocol. |
| Native simulation adapter | Run Harmonic physics, clock, sensors and validated world systems in its own native dependency closure. Publish authoritative resolved entities/assets and live state. |
| Paired bridge adapters | Convert declared commands/sensors across ROS and Gazebo closures using typed fields, explicit frames/units/stamps/QoS and per-mapping queue/drop accounting. Custom ROS types do not imply arbitrary simulator conversion support. |
| Native visualization adapter | Use the simulator's resolved scene and live transforms; own the user camera, picking and frame production. It does not compute physics or sensor truth. |
| GPUI workbench | Own navigation, input, panels, feedback, inspection and 3D presentation. Never block its event loop on ROS, builds or rendering, or load simulator plugins into the GUI process. |
| Evidence tooling | Freeze profiles, validate manifests/checksums, retain failures, run independent comparisons and aggregate gate results without modifying thresholds. |

The provider is an internal seam, not a first-release public plugin ABI. Later C++ and Rust clients retain their upstream language APIs and use the same workspace/run/graph models. Each language, simulator, message decoder or viewer extension has its own conformance boundary; there is no universal plugin interface that automatically confers support.

### Identity, transport and data ownership

An observation context is identified by the effective runtime lock, ordered overlay/type-support set and ROS domain/discovery configuration. Create separate workers for incompatible contexts, including competing versions of custom interface packages. Do not decode an unknown schema using whichever Python definition was imported first. External graph inspection remains available without a run.

The local control protocol is versioned JSON over a per-session Unix-domain socket or inherited pipe. Handshakes identify roles, versions, capabilities and dependency identities. Commands/events carry request correlation, context identity/generation and optional run identity/generation, monotonic observation time and relevant simulation stamps. Reject incompatible versions. Acknowledgment means receipt; successful completion requires the specified observed result. Old-generation responses cannot update current state.

Large images/clouds use bounded out-of-band buffers with shape, stride, encoding, length and leases. The production paired bridge has its own typed bulk path; it does not serialize images into JSON arrays or borrow the lossy viewport queue. Recording consumes ROS data and reports its own loss. Bounded preview dropping cannot masquerade as successful sensor delivery or recording. A full reliable queue drops its oldest message, like a ROS KEEP_LAST publisher of its depth, and the drop is counted and logged, never silent (#311).

The initial visualization transport is a shared-memory ring with at most three transport buffers. Copy the selected frame into an immutable owned image before releasing its lease; GPUI retains that image through presentation. Resize advances size generation and drains old leases. Hidden/zero-size views suspend rendering. The [runtime contract](docs/product/runtime-architecture.md#simulation-descriptions-and-rendering) defines descriptors and the IOSurface/Metal optimization fallback if measured copy cost misses the accepted target. The product does not poll image files on disk.

### State and failure behavior

Maintain independent state for process execution, simulation, managed lifecycle and replay. A running process does not imply an active lifecycle node; a stopped simulation clock does not by itself establish a successful pause.

| Operation/event | Required result |
| --- | --- |
| Pause/resume | Affect the selected owned world and confirm its clock behavior. Python remains alive; wall-time health checks and the inspection camera remain responsive. |
| Stop | Request launcher shutdown once, allow 5 seconds, escalate to termination and then kill after a further 2 seconds if needed. Verify owned descendants exit, report escalation or unresolved PIDs, preserve evidence, and leave external processes untouched. |
| Reset | Stop the selected run's owned programs and dependent recording; verify stop; advance run generation; reset world/time and clear live caches/commands. Confirm completion, leave the world paused and programs stopped, retain source/history/bags. A failed step produces failed/unknown state. |
| External traffic during reset | Keep external processes running. Show their possible influence and require explicit confirmation when they share the affected clock/command scope. Offer domain/namespace isolation; epoch filtering cannot prevent external packets from arriving. |
| GUI or supervisor dies | Independent leases/disconnect detection stop owned descendants within the shutdown deadlines and retain an interrupted-run record. Test forced death during startup, running and reset; normal destructor cleanup is insufficient. |
| Worker dies or response times out | Invalidate affected live data and stop dependent owned execution where required; preserve unrelated contexts/runs and diagnostics. Do not automatically repeat commands, restart user programs or show stale frames as live. |

The detailed ownership/failure table in [release gates](docs/product/release-gates.md#process-ownership-failure-and-reset) is authoritative. Historical run selection is visibly historical. Freshness policy distinguishes static retained information, periodic sensor data and event streams.

## Native UX contract

Implement workbench A with run history: workspace/package navigation, central Graph/optional Scene/Runs/Recordings/Capabilities views, contextual inspector and run output. Use actual ROS names, types and source identities. A no-simulation project opens into setup or graph work without an empty mandatory robot scene. Preserve normal project files and the external editor; the first release does not need an embedded code editor.

Support keyboard access, visible focus, native text-input behavior, actionable empty/error states, screen-reader semantics, resizing and retained panel state. Keep structured messages, type/QoS details, parameters, lifecycle, logs, images/depth and declared TF/cloud views responsive under their tested workloads. The accepted [UX contract](docs/product/workspace-ux.md) links the simulated comparison prototype; its HTML is not production UI code or performance evidence.

## Simulation fidelity and release acceptance

Support the three generic families, each in two materially changed configurations: wheeled robots W1/W2, jointed mechanisms J1/J2, and RGB/depth perception P1/P2. Import the declared URDF/Xacro/SDFormat subset and validated plugins. Simulator-resolved assets, hierarchy, runtime entities and transforms are authoritative for rendering and selection. Missing resources or unsupported features must produce diagnostics, not undisclosed substitute geometry or lowered sensor settings.

The [release gates](docs/product/release-gates.md#concrete-simulation-profiles) specify geometry, sensor resolution/rates, physics, asset complexity and the combined workload. Before candidate fidelity validation, construct and freeze assets/effective engine fields, register application-derived engineering limits, run the reference-only calibration, approve metric-specific margins/sample sizes and publish an immutable registration. The owner accepts engineering limits and another reviewer checks the analysis. Candidate results cannot choose their own thresholds. Inconclusive evidence blocks the claim.

These stages are mandatory implementation work, not remaining architecture decisions. The deferred historical 188-trial TurtleBot3 study is neither a universal calibration recipe nor a required first project.

| Release gate | Completion condition |
| --- | --- |
| G1 Installation/reproducibility | Signed native artifacts, clean-machine and custom-build workflows, supported OS matrix, offline use, update/repair/rollback and isolation satisfy the distribution contract. |
| G2 Python/packages/CLI | All C01–C16 cases and declared commands pass, with source/build/launcher adaptations reported separately. |
| G3 Interoperability | I01–I06 pass in all applicable directions and repetitions, including separately hosted upstream C++ peers and independent interface generation. Docker Desktop NAT is supplementary only. |
| G4 Simulation | All six configurations pass deterministic checks and approved frozen numerical fidelity comparisons. |
| G5 Native experience | Complete generic workflows with and without simulation, real graph/custom types, owned interactive 3D, inspection, accessibility and visible failure behavior. |
| G6 Performance/stability | Full prescribed trials and soak meet RTF, actual presentation, feedback, startup, memory, size and recovery limits at the declared quality settings. |
| G7 Recovery/evidence | Injected failures preserve ownership and state guarantees; complete manifests/raw artifacts and fail-closed evaluation support every claim. |

The accepted M4 Max/36 GiB qualification profile requires RTF 0.95–1.05, at least 30 newly presented frames per moving-camera second, p95 visible feedback ≤100 ms, app readiness ≤10 seconds cold/3 seconds warm, prebuilt-run readiness ≤15 seconds, aggregate owned-process RSS ≤8 GiB and installed app/runtime closures ≤15 GiB. Five 60-second repetitions per workload, the 30-minute combined soak, interaction sampling and resource accounting follow the detailed procedure. This summary does not replace its per-window/per-category rules or establish a minimum hardware specification. A Rust speedup claim needs a separate matched comparison.

Evidence records include exact candidate/reference revisions and hashes, registrations, host/peer settings, commands, effective sensor rates, process inventory, raw data, all failed/aborted attempts and analyzer identity. Schema validation rejects missing or changed artifacts. Any required `not_tested`, `partial`, `blocked`, `inconclusive` or `fail` blocks the applicable gate; averages cannot hide a failed configuration.

## Distribution and maintenance

Ship a directly downloaded, Developer ID signed/notarized Apple Silicon app and included `rosm` CLI, with separate immutable ROS and optional Harmonic payloads. Ordinary prebuilt execution needs no compiler, system Python changes, Homebrew or Conda installation. Custom interfaces/native builds require the declared CLT/SDK and supplied pinned tooling. Qualify the current and previous stable macOS majors at release freeze and publish exact tested versions; the observed development host alone does not establish this matrix.

Use locked source/artifact inputs and a signed manifest. Complete relocation/resource fixes before signing. Verify generated type support in the appropriately scoped native host. Additional project dependencies preserve every base-runtime artifact pin and native ABI; an incompatible addition creates an explicit unqualified candidate rather than mutating a supported runtime. GUI and CLI use the same environment, overlays and diagnostics.

Verify complete runtime/package/asset caches before offline use. Stage updates side by side, retain active and project-pinned versions, smoke-test before selection, preserve rollback and repair exact artifacts. Scoped removal preserves source, bags and unrelated tools. Complete SBOM/notices/asset rights, signing and qualification records before distribution. The [distribution contract](docs/product/distribution.md) defines maintenance cadence and migration policy. Account credentials, public-source licensing and publication itself are not created or authorized by this specification.

## Boundaries and later coverage

The [roadmap](ROADMAP.md) orders later qualification of local C++/mixed-language workspaces, upstream Rust clients, named ecosystem package cohorts and broader networks/hardware. No first-release promise includes arbitrary C++ stacks, Nav2/MoveIt/ros2_control in full, arbitrary simulator plugins, other ROS distributions, internal middleware switching, routed/VPN/security-enabled deployments, Intel, direct hardware drivers or unlisted physics/sensor models. Unsupported items remain visible and can acquire support through explicit fixtures and gates.

Track the pinned 113-exercise Jazzy catalog separately from capability/package results. A majority means at least 57 unchanged full-page passes under the accepted variant policy; it is a broader goal, not the first-release gate. The selected 24 Python pages are a review set with their own explicit denominator, not evidence that the entire catalog passes. Adapted and partial results never become unchanged passes through aggregation.

## Handoff and present evidence

Bounded native experiments demonstrated Python/Jazzy execution and generated interfaces, native physics/GPU sensors and an independently controlled GPUI viewport on one host. They did not qualify generic package/assets, separate-host LAN, production failure cleanup, signed distribution, the full performance suite or the tutorial catalog. Keep the [evidence index](docs/validation/README.md) and immutable experiment links with those limitations; do not merge throwaway prototypes as product implementation.

Implementation begins with [roadmap phase 1](ROADMAP.md#phase-1). Create implementation issues in GitHub with concrete outcomes, dependencies, gate IDs and evidence expectations. Record status there, not in a parallel local checklist. Engineering discoveries may require a new reviewed architecture/scope decision; they never silently relax an accepted gate. Numerical registrations, platform qualification, signing access and later cohort designs have explicit implementation stages and remain implementation work after the completed planning handoff.
