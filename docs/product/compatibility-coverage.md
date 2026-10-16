# Generic ROS compatibility coverage

Status: **compatibility breadth, milestone direction, and coverage accounting accepted on 2026-10-15**. The [foundation acceptance](https://github.com/yoelfme/rosm-2/issues/13#issuecomment-6198598501) and [concrete scope acceptance](https://github.com/yoelfme/rosm-2/issues/13#issuecomment-6203882838) record the user's answers under [Define generic ROS compatibility coverage and milestone criteria](https://github.com/yoelfme/rosm-2/issues/13). GitHub holds the questions, answers, and decision status. This document and the [first-release scope](first-release-scope.md) establish requirements, not implemented support or a complete release-gate specification.

## Starting point

The accepted [product direction](../../PRODUCT.md) is a general-purpose ROS-compatible platform for macOS: Rust application code, an owned GPUI interface, native Apple Silicon execution, Python compatibility first, and a path for other language clients. Normal supported use must not require a Linux VM or container. Native dependencies may be reused. Integrated interactive 3D and Gazebo-equivalent physics and sensors remain requirements, with equivalence demonstrated for declared workloads.

Ordinary ROS projects are the unit of use. A project may contain several packages, custom interfaces, launch configuration, external nodes, and no simulator at all. Tutorials, the TurtleBot3 FSM package, and other real projects supply compatibility evidence; none defines the platform or its first milestone.

No complete release capability in this document has passed its product validation gates. The [evidence index](../validation/README.md) now includes bounded native Python/Jazzy, physics/sensor and GPUI feasibility observations alongside the Linux reference measurements. Those experiments establish only their declared observations. Implementation choices are now recorded in the accepted [runtime](runtime-architecture.md), [workspace UX](workspace-ux.md) and [release-gate](release-gates.md) contracts; the coverage scope remains distinct from evidence of support.

## What a compatibility claim means

Report the following aspects separately. A successful result in one does not establish the others.

| Aspect | Question the evidence must answer |
|---|---|
| Python source and API | Does the original application import, execute, and observe the promised ROS behavior without changes to its source? |
| Package, build, and resources | Can its declared dependency set be installed or built, discovered, and used, including generated interfaces and installed resources? |
| Launch and commands | Do the specified launch files and command workflows work, with any adaptations disclosed? |
| Runtime semantics | Do callbacks, communication, configuration, clocks, transforms, and lifecycle behavior satisfy the declared contracts? |
| External interoperability | Does the candidate exchange the required messages, service calls, and action interactions with independent Jazzy processes under the tested network and QoS settings? |
| Simulation | Do the declared robot, world, physics, and sensor configurations meet the agreed reference comparisons? |
| Native experience | Can users perform the supported workflow through ROSM-2's own GPUI controls, inspection tools, diagnostics, and interactive 3D? |

For example, a Python node could run unchanged while its simulator launch file needs an adapter. That is unchanged Python source with an adapted launch workflow, not an unchanged package workflow. A GPUI replacement for an RViz display can satisfy an interaction requirement without demonstrating RViz plugin compatibility.

For each assessed aspect, keep **adaptation** (`unchanged`, `adapted`, or `not yet assessed`) separate from **result** (`not tested`, `pass`, `partial`, `fail`, `blocked`, or `inconclusive`, as formalized in the release-gate schema). Keep the declared support boundary separate again: targeted, deferred, unsupported for a named environment, or outside a named subset. An untested capability is not proven unsupported; an excluded or blocked case is not a pass. Record the exact change and its reason whenever a workflow is adapted.

## Accepted milestone direction

These stages describe accepted capability outcomes. The [release-gate contract](release-gates.md) now defines exact workloads, performance budgets and the numerical calibration procedure. The [implementation roadmap](../../ROADMAP.md) sequences their delivery for final handoff review. No calendar or staffing commitment is assumed.

1. **Bounded native feasibility.** Establish evidence that the candidate approach can execute a representative Python ROS project natively, use generated types, communicate with an independent Jazzy peer, and integrate a live interactive 3D scene into owned GPUI controls. Include a project without simulation. This is the existing [native feasibility decision](https://github.com/yoelfme/rosm-2/issues/12), not a product release or proof of general fidelity. The bounded local experiments are accepted as sufficient architecture feasibility. Separate-host upstream LAN interoperability remains unverified and is an early mandatory implementation gate; its acceptance requirement is not waived.
2. **First usable general ROS environment.** Support the foundation contracts below across representative projects, including projects without simulation and projects using the integrated simulator. Preserve application source for claimed unchanged support; validate the full declared dependency set. Include usable diagnostics, an installation path, and reproducible evidence. Neither a single tutorial nor a single robot can satisfy this milestone.
3. **Broader ecosystem coverage.** Expand tested package sets, APIs, tools, plugins, robot and sensor configurations, and language clients. Retain the broader Jazzy tutorial ambition with explicit coverage reporting. Specialized stacks such as navigation, manipulation, hardware integration, and additional simulators need package-specific evidence; their proposed sequence is in the [final handoff roadmap](../../ROADMAP.md).

The user accepted a useful general foundation followed by broader coverage. A majority of the tutorial catalog is a broader goal, not a prerequisite for the first usable release. This sequencing preserves the product's general-purpose ambition.

## Foundation capability matrix

The user accepted these capability families for the first usable milestone, including familiar command workflows alongside GPUI. The examples guide acceptance-case definition; they are not exhaustive API lists or claims that every feature of the named ROS facility will work. The first-release scope selects evidence fixtures, simulation profiles, and the initial interoperability guarantee. The [release-gate contract](release-gates.md) now specifies API/command variants, workload configurations and acceptance procedures. Exact release locks and fixture serialization are frozen during implementation before calibration/validation or a release claim.

| Capability | First usable direction | Representative evidence and boundary |
|---|---|---|
| Workspaces and packages | Open existing workspace directories; resolve the declared package set; build/install supported Python packages and interface packages; discover entry points, package share files, and overlays. | A multi-package workspace, a custom interface package, and installed resource lookup. Record each native dependency and unsupported platform dependency. Do not infer that every package in a mixed-language workspace is supported. |
| Python execution | Preserve existing imports and the agreed node, publisher/subscription, timer, executor, callback, logging, and shutdown behavior. | Independent processes, callbacks under load, startup failures, exceptions, and cleanup. Enumerate the tested API surface; a minimal node is not an all-`rclpy` claim. |
| Standard and custom interfaces | Use declared standard messages and generate and use custom message, service, and action types with their complete declared fields and serialization. | Separate producer/consumer packages; nested fields and arrays; interoperability with upstream generated types. Never substitute a fixture's accessed fields for a complete message definition. |
| Graph, names, and discovery | Discover actual nodes and endpoints; respect namespaces, remapping, and domain boundaries; show types and connection problems. | Namespaced multi-node projects, external peers, dynamic graph changes, and unavailable type information. No fixed topic or message whitelist. |
| Topics and QoS | Publish and subscribe across processes with the selected reliability, durability, history, and depth contracts; expose incompatible endpoints. | Matching and mismatching QoS, late joiners, bounded queues, and sensor-data traffic. Declare the tested middleware and network settings. |
| Services and actions | Support requests/responses and action goals, feedback, results, and cancellation, with visible failures. | A non-simulation Python service/action project, client/server separation, unavailable servers, and cancellation. Identify further lifecycle and concurrency cases explicitly. |
| Parameters and configuration | Declare, read, set, and validate supported parameters; load configuration; expose parameter changes and errors. | YAML configuration, launch overrides, parameter events, rejected values, and namespaced nodes. |
| Launch and process lifecycle | Start ordinary multi-node projects with arguments, substitutions, remapping, parameters, and declared event/shutdown behavior; distinguish processes owned by a run from external nodes. | Existing launch files plus missing-package, failed-process, and shutdown cases. A simulator-specific launch adapter is recorded independently from application compatibility. |
| Managed-node lifecycle | Discover and control configure/activate/deactivate/cleanup/shutdown transitions, including rejection and error behavior, through supported ROS interfaces and native inspection. | A Python managed node and declared helpers; test managed state separately from starting or terminating a process. |
| Recording and replay | Record, inspect, and replay standard/custom topic data, with MCAP and SQLite3 tested separately and declared Python/CLI workflows. | Existing recording examples, independent storage-format results, message schemas/timestamps, and playback clock behavior; other bag features need separate coverage. |
| Time and transforms | Use wall and ROS simulation time coherently; support the agreed TF2 publication and lookup behavior, including unavailable and stale transforms. | Static/dynamic frame trees, clock startup, pause, time jumps, and reset. Specify effects on the owned run without assuming authority over external nodes. |
| Familiar command workflows | Provide the agreed `colcon build` and `ros2` command workflows alongside GPUI, with accessible diagnostics and consistent state. | Initial command families: `run`, `launch`, package/node discovery, topic inspection, service calls, action goals, parameter operations, interface inspection, `bag` recording/replay, and managed-node `lifecycle`. The release-gate contract enumerates exact subcommands/options; other CLI tools are not implicitly covered. |
| External Jazzy interoperability | Exchange supported types and interactions with independent ROS 2 Jazzy systems, including a peer implemented in another language. | Both directions for topics, services, and actions, with QoS and namespace checks. The initial separate-host reference is Ubuntu 24.04/Jazzy with Fast DDS on one LAN; a C++ peer there does not establish local C++ package build support. |
| Integrated 3D and simulation | Own live 3D interaction and simulator controls inside GPUI; load declared robot/world configurations; preserve required physics, sensor, clock, and frame behavior. | Wheeled robot, jointed mechanism, and RGB/depth scene profiles; planar/multi-layer lidar, IMU, contact, cameras, and point clouds under declared URDF/Xacro/SDFormat features. Release gates define the exact workload dimensions/rates and calibration process; artifact locks, serialized assets and approved numerical registrations are implementation outputs. |
| Inspection and diagnosis | Inspect live graph activity, supported message contents, logs, parameters, process state, and relevant 3D observations through the native UI. | A custom message, a project without simulation, a simulated project, and actionable failure states. General discovery and supported-type inspection must not depend on a named tutorial. |

Python-first does not mean a Python-only dependency tree. Upstream `rclpy` sits on native ROS layers, and the documented custom-interface workflow generates types in an `ament_cmake` package for use by Python or C++. A dependency must therefore be assessed as part of its package's actual build and runtime closure. The accepted [architecture](runtime-architecture.md) reuses native dependencies in isolated workers; the [distribution contract](distribution.md) governs their delivery. [Python runtime investigation](https://github.com/yoelfme/rosm-2/blob/1a4352fe10c864d58d86c4c425a44736afe151e8/docs/research/python-runtime.md), [Jazzy client-library concepts](https://github.com/ros2/ros2_documentation/blob/94ba6a7de7b4cfefbd247cd9847b6aa18876071a/source/Concepts/Basic/About-Client-Libraries.rst), [Jazzy custom interfaces](https://github.com/ros2/ros2_documentation/blob/94ba6a7de7b4cfefbd247cd9847b6aa18876071a/source/Tutorials/Beginner-Client-Libraries/Custom-ROS2-Interfaces.rst).

QoS evidence must include offered/requested policies: sharing a topic name and message type does not alone establish communication compatibility. [Jazzy QoS concepts](https://github.com/ros2/ros2_documentation/blob/94ba6a7de7b4cfefbd247cd9847b6aa18876071a/source/Concepts/Intermediate/About-Quality-of-Service-Settings.rst).

The [first-release scope](first-release-scope.md) places basic managed lifecycle and MCAP/SQLite3 recording/replay in the foundation. Full navigation/manipulation/control stacks, arbitrary local C++ application builds, direct driver installation, additional plugins, advanced tooling, broader language support, and expanded peer/network/security configurations belong to subsequent measured coverage. Required native dependencies of selected foundation packages remain included. These are milestone boundaries, not restrictions on the product's general-purpose ambition.

## Evidence families

Use several kinds of evidence together:

- **Non-simulation project:** separately packaged Python nodes using custom interfaces, services/actions, parameters, launch configuration, namespaces, and installed resources. It must be useful without loading a world or selecting a robot.
- **Independent Jazzy peer:** separately built upstream nodes test communication and type compatibility across the declared host/network configuration. They may be C++ even while local application execution is Python-first.
- **Time and frame project:** exercise clocks and transform chains, including missing data, pause, and backward time changes. Expected behavior comes from an independently declared reference.
- **Simulation projects:** different robot/world configurations test reusable loading, physics, sensors, frames, and owned 3D interaction. TurtleBot3 is eligible as one fixture; it has no special product authority.
- **Existing packages and tutorials:** pin upstream revisions and run the original documented workflow where claimed. Add failure cases and capability tests for semantics that the tutorials do not exercise.

Each evidence record identifies the capability and package, source revision, language/OS variant, dependency versions, host and environment, commands/configuration, adaptations, expected behavior, observed result, and artifact links. A simulated case also identifies the reference profile and comparison criteria. Technical probes alone cannot establish that an existing package's normal workflow works.

Performance and fidelity thresholds belong to [Define correctness, fidelity, and performance release gates](https://github.com/yoelfme/rosm-2/issues/8). Those gates must preserve the accepted interactive 3D and responsiveness direction in `PRODUCT.md`. This document does not replace them with passing tutorial counts or claim a speed improvement from the implementation language.

## Accepted tutorial accounting

Use the [pinned tutorial inventory](https://github.com/yoelfme/rosm-2/blob/76964133d525c239c9dd61312e2c92081d11e41d/docs/research/tutorial-requirements.md#complete-leaf-inventory) as one regression corpus, alongside the capability and package evidence above. Its earlier course-first recommendation is superseded by the current product direction; the inventory remains documentary evidence, not native test results.

The inventory records official Jazzy documentation at [`0ea463a2b27865c93acc928eccd2276e47c9f71c`](https://github.com/ros2/ros2_documentation/tree/0ea463a2b27865c93acc928eccd2276e47c9f71c). It contains 114 leaf pages reached through the tutorial table of contents: one orientation page and the accepted 113-exercise baseline. The present review rechecked the report's 114 unique entries and category counts; it did not repeat the upstream traversal. Retain all entries, disclose the orientation exclusion, and version any future baseline changes.

| Family | Inventory pages | Accepted exercise denominator |
|---|---:|---:|
| First steps orientation | 1 | 0 |
| Beginner CLI | 10 | 10 |
| Beginner client libraries | 13 | 13 |
| Intermediate | 46 | 46 |
| Advanced | 30 | 30 |
| Demos | 10 | 10 |
| Miscellaneous | 4 | 4 |
| Total | 114 | 113 |

Accepted counting rules:

1. Keep capability/package coverage and tutorial coverage as separate scorecards. A numerical majority of the exercise catalog requires **57 full-page passes out of 113**, which does not mean most ROS functionality works.
2. Before executing a page, enumerate its tasks and language/OS variants. For the full-catalog score on macOS, count a page only when all required exercises and language variants pass unchanged under the declared macOS platform policy. Where OS tabs provide alternative instructions for the same task, use the macOS instructions; this does not require running the Windows/Linux alternatives. A genuinely platform-specific exercise without a supported macOS path remains visible and unpassed. A result for only the Python variant of a mixed-language page belongs in a separately named subset. A coverage claim must state the platform and variant policy, for example: "57 of 113 pinned tutorial pages passed unchanged on macOS under the declared variant policy."
3. Report unchanged full passes, adapted completions, partial results, failures, blocked cases, and untested cases separately. Replacing an existing visualization application with a ROSM-2 workflow is an adaptation. Do not combine adapted and unchanged results into an unqualified compatibility percentage.
4. Retain OS-specific, mixed-language, and unsupported pages in the full ledger. Exclusions from a filtered subset must be listed with reasons and must not reduce the full-catalog denominator silently.
5. Enumerate the Python-priority subset by reviewed tasks and dependencies. The report's 19 `PY`-tagged pages are a planning aid, not a settled Python denominator or evidence of a Python-only dependency set.
6. Keep external course packages, inline links, API reference, How-To Guides, and external simulator manuals outside this pinned tutorial count. They may supply additional evidence and should be reported in their own named sets.

Every inventory entry currently remains unreviewed at the acceptance-case level and untested against a native ROSM-2 candidate. There are **no verified native passes**, rather than 113 observed failures.

## Downstream decisions

Both scope rounds are accepted and do not need reconfirmation. The [first-release scope](first-release-scope.md) supplies selected package examples, the 24-page Python-priority tutorial review set, simulation/sensor profiles, interoperability configurations, and subsequent-coverage boundaries. The accepted [runtime](runtime-architecture.md), [release gates](release-gates.md) and [workspace UX](workspace-ux.md) make the implementation boundaries and assessed variants concrete. Bounded native feasibility is accepted; independent LAN, calibrated equivalence and full product results remain implementation gates. The [distribution contract](distribution.md) is accepted. The [specification](../../SPEC.md) and [roadmap](../../ROADMAP.md) synthesize these choices for final handoff review. Example packages are evidence fixtures, not a product whitelist.
