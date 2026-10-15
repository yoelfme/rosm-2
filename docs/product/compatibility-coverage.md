# Generic ROS compatibility coverage proposal

Status: **proposal for discussion, not an accepted milestone contract or evidence of support**. Prepared 2026-10-15 for [Define generic ROS compatibility coverage and milestone criteria](https://github.com/yoelfme/rosm-2/issues/13). GitHub holds the questions, answers, and decision status; this document makes the proposed scope reviewable.

## Starting point

The accepted [product direction](../../PRODUCT.md) is a general-purpose ROS-compatible platform for macOS: Rust application code, an owned GPUI interface, native Apple Silicon execution, Python compatibility first, and a path for other language clients. Normal supported use must not require a Linux VM or container. Native dependencies may be reused. Integrated interactive 3D and Gazebo-equivalent physics and sensors remain requirements, with equivalence demonstrated for declared workloads.

Ordinary ROS projects are the unit of use. A project may contain several packages, custom interfaces, launch configuration, external nodes, and no simulator at all. Tutorials, the TurtleBot3 FSM package, and other real projects supply compatibility evidence; none defines the platform or its first milestone.

No native ROSM-2 capability in this proposal has passed validation. Existing Linux reference measurements establish reference behavior only. This proposal does not select a runtime, middleware, simulator, package manager, or UI layout.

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

For each assessed aspect, keep **adaptation** (`unchanged`, `adapted`, or `not yet assessed`) separate from **result** (`not tested`, `pass`, `partial`, `fail`, or `blocked`). Keep the declared support boundary separate again: targeted, deferred, unsupported for a named environment, or outside a named subset. An untested capability is not proven unsupported; an excluded or blocked case is not a pass. Record the exact change and its reason whenever a workflow is adapted.

## Proposed milestone shape

These stages describe capability outcomes, not dates, implementation tasks, or accepted release gates.

1. **Bounded native feasibility.** Establish evidence that the candidate approach can execute a representative Python ROS project natively, use generated types, communicate with an independent Jazzy peer, and integrate a live interactive 3D scene into owned GPUI controls. Include a project without simulation. This is the existing [native feasibility decision](https://github.com/yoelfme/rosm-2/issues/12), not a product release or proof of general fidelity. Its specific experiments follow the compatibility decision.
2. **First usable general ROS environment.** Support the foundation contracts below across representative projects, including projects without simulation and projects using the integrated simulator. Preserve application source for claimed unchanged support; validate the full declared dependency set. Include usable diagnostics, an installation path, and reproducible evidence. Neither a single tutorial nor a single robot can satisfy this milestone.
3. **Broader ecosystem coverage.** Expand tested package sets, APIs, tools, plugins, robot and sensor configurations, and language clients. Retain the broader Jazzy tutorial ambition with explicit coverage reporting. Specialized stacks such as navigation, manipulation, hardware integration, and additional simulators need package-specific evidence; their order is still a product decision.

Recommendation: do not make a majority of the tutorial catalog a prerequisite for the first usable release. Establish a useful general foundation, then expand coverage without changing the product's general-purpose goal. This sequencing remains subject to the user's answer.

## Proposed foundation capability matrix

Each row proposes a first-usable-milestone requirement at the stated scope. The capability breadth is the subject of question 1; the additional command-interface contract in the familiar-command-workflows row is decided separately in question 2. The examples identify observable contracts; they are not exhaustive API lists or claims that every feature of the named ROS facility will work. Exact package revisions, variants, and acceptance cases must be specified before implementation or a release claim.

| Capability | Proposed first usable contract | Representative evidence and boundary |
|---|---|---|
| Workspaces and packages | Open existing workspace directories; resolve the declared package set; build/install supported Python packages and interface packages; discover entry points, package share files, and overlays. | A multi-package workspace, a custom interface package, and installed resource lookup. Record each native dependency and unsupported platform dependency. Do not infer that every package in a mixed-language workspace is supported. |
| Python execution | Preserve existing imports and the agreed node, publisher/subscription, timer, executor, callback, logging, and shutdown behavior. | Independent processes, callbacks under load, startup failures, exceptions, and cleanup. Enumerate the tested API surface; a minimal node is not an all-`rclpy` claim. |
| Standard and custom interfaces | Use declared standard messages and generate and use custom message, service, and action types with their complete declared fields and serialization. | Separate producer/consumer packages; nested fields and arrays; interoperability with upstream generated types. Never substitute a fixture's accessed fields for a complete message definition. |
| Graph, names, and discovery | Discover actual nodes and endpoints; respect namespaces, remapping, and domain boundaries; show types and connection problems. | Namespaced multi-node projects, external peers, dynamic graph changes, and unavailable type information. No fixed topic or message whitelist. |
| Topics and QoS | Publish and subscribe across processes with the selected reliability, durability, history, and depth contracts; expose incompatible endpoints. | Matching and mismatching QoS, late joiners, bounded queues, and sensor-data traffic. Declare the tested middleware and network settings. |
| Services and actions | Support requests/responses and action goals, feedback, results, and cancellation, with visible failures. | A non-simulation Python service/action project, client/server separation, unavailable servers, and cancellation. Identify further lifecycle and concurrency cases explicitly. |
| Parameters and configuration | Declare, read, set, and validate supported parameters; load configuration; expose parameter changes and errors. | YAML configuration, launch overrides, parameter events, rejected values, and namespaced nodes. |
| Launch and process lifecycle | Start ordinary multi-node projects with arguments, substitutions, remapping, parameters, and declared event/shutdown behavior; distinguish processes owned by a run from external nodes. | Existing launch files plus missing-package, failed-process, and shutdown cases. A simulator-specific launch adapter is recorded independently from application compatibility. |
| Time and transforms | Use wall and ROS simulation time coherently; support the agreed TF2 publication and lookup behavior, including unavailable and stale transforms. | Static/dynamic frame trees, clock startup, pause, time jumps, and reset. Specify effects on the owned run without assuming authority over external nodes. |
| Familiar command workflows (question 2) | Provide the agreed `colcon build` and `ros2` command workflows alongside GPUI, with accessible diagnostics and consistent state. | Proposed initial commands: `run`, `launch`, package/node discovery, topic inspection, service calls, action goals, parameter operations, and interface inspection. Exact subcommands/options are an explicit support list; other CLI tools are not implicitly covered. |
| External Jazzy interoperability | Exchange supported types and interactions with independent ROS 2 Jazzy systems, including a peer implemented in another language. | Both directions for topics, services, and actions, with QoS and namespace checks. A C++ peer running elsewhere does not establish local C++ package build support. |
| Integrated 3D and simulation | Own live 3D interaction and simulator controls inside GPUI; load declared robot/world configurations; preserve required physics, sensor, clock, and frame behavior. | More than one independently configured fixture, with explicit Gazebo reference profiles and fidelity checks. Robot, asset format, joint, sensor, and plugin coverage still needs selection; no sensor family is silently included or excluded by this row. |
| Inspection and diagnosis | Inspect live graph activity, supported message contents, logs, parameters, process state, and relevant 3D observations through the native UI. | A custom message, a project without simulation, a simulated project, and actionable failure states. General discovery and supported-type inspection must not depend on a named tutorial. |

Python-first does not mean a Python-only dependency tree. Upstream `rclpy` sits on native ROS layers, and the documented custom-interface workflow generates types in an `ament_cmake` package for use by Python or C++. A dependency must therefore be assessed as part of its package's actual build and runtime closure. The architecture decision will determine how this is delivered. [Python runtime investigation](https://github.com/yoelfme/rosm-2/blob/1a4352fe10c864d58d86c4c425a44736afe151e8/docs/research/python-runtime.md), [Jazzy client-library concepts](https://github.com/ros2/ros2_documentation/blob/94ba6a7de7b4cfefbd247cd9847b6aa18876071a/source/Concepts/Basic/About-Client-Libraries.rst), [Jazzy custom interfaces](https://github.com/ros2/ros2_documentation/blob/94ba6a7de7b4cfefbd247cd9847b6aa18876071a/source/Tutorials/Beginner-Client-Libraries/Custom-ROS2-Interfaces.rst).

QoS evidence must include offered/requested policies: sharing a topic name and message type does not alone establish communication compatibility. [Jazzy QoS concepts](https://github.com/ros2/ros2_documentation/blob/94ba6a7de7b4cfefbd247cd9847b6aa18876071a/source/Concepts/Intermediate/About-Quality-of-Service-Settings.rst).

Capabilities requiring a further placement decision include managed-node lifecycle, recording/replay and bag formats, advanced launch features, security, middleware alternatives, tracing and profiling, navigation and manipulation stacks, hardware drivers, additional native extensions/plugins beyond those required by the declared foundation package set, and broader language support. This is a visible boundary to settle, not a decision to reject those capabilities. Camera, depth, IMU, lidar, contact, and other sensor coverage also needs an explicit first-release selection within the accepted fidelity requirement.

## Evidence families

Use several kinds of evidence together:

- **Non-simulation project:** separately packaged Python nodes using custom interfaces, services/actions, parameters, launch configuration, namespaces, and installed resources. It must be useful without loading a world or selecting a robot.
- **Independent Jazzy peer:** separately built upstream nodes test communication and type compatibility across the declared host/network configuration. They may be C++ even while local application execution is Python-first.
- **Time and frame project:** exercise clocks and transform chains, including missing data, pause, and backward time changes. Expected behavior comes from an independently declared reference.
- **Simulation projects:** different robot/world configurations test reusable loading, physics, sensors, frames, and owned 3D interaction. TurtleBot3 is eligible as one fixture; it has no special product authority.
- **Existing packages and tutorials:** pin upstream revisions and run the original documented workflow where claimed. Add failure cases and capability tests for semantics that the tutorials do not exercise.

Each evidence record identifies the capability and package, source revision, language/OS variant, dependency versions, host and environment, commands/configuration, adaptations, expected behavior, observed result, and artifact links. A simulated case also identifies the reference profile and comparison criteria. Technical probes alone cannot establish that an existing package's normal workflow works.

Performance and fidelity thresholds belong to [Define correctness, fidelity, and performance release gates](https://github.com/yoelfme/rosm-2/issues/8). Those gates must preserve the accepted interactive 3D and responsiveness direction in `PRODUCT.md`. This document does not replace them with passing tutorial counts or claim a speed improvement from the implementation language.

## Proposed tutorial accounting

Use the [pinned tutorial inventory](https://github.com/yoelfme/rosm-2/blob/76964133d525c239c9dd61312e2c92081d11e41d/docs/research/tutorial-requirements.md#complete-leaf-inventory) as one regression corpus, alongside the capability and package evidence above. Its earlier course-first recommendation is superseded by the current product direction; the inventory remains documentary evidence, not native test results.

The inventory records official Jazzy documentation at [`0ea463a2b27865c93acc928eccd2276e47c9f71c`](https://github.com/ros2/ros2_documentation/tree/0ea463a2b27865c93acc928eccd2276e47c9f71c). It contains 114 leaf pages reached through the tutorial table of contents: one orientation page and 113 proposed exercise pages. The present review rechecked the report's 114 unique entries and category counts; it did not repeat the upstream traversal. Retain all entries, disclose the orientation exclusion, and version any future baseline changes.

| Family | Inventory pages | Proposed exercise denominator |
|---|---:|---:|
| First steps orientation | 1 | 0 |
| Beginner CLI | 10 | 10 |
| Beginner client libraries | 13 | 13 |
| Intermediate | 46 | 46 |
| Advanced | 30 | 30 |
| Demos | 10 | 10 |
| Miscellaneous | 4 | 4 |
| Total | 114 | 113 |

Recommended counting rules:

1. Keep capability/package coverage and tutorial coverage as separate scorecards. A numerical majority of the proposed exercise catalog requires **57 full-page passes out of 113**, which does not mean most ROS functionality works.
2. Before executing a page, enumerate its tasks and language/OS variants. For the full-catalog score on macOS, count a page only when all required exercises and language variants pass unchanged under the declared macOS platform policy. Where OS tabs provide alternative instructions for the same task, use the macOS instructions; this does not require running the Windows/Linux alternatives. A genuinely platform-specific exercise without a supported macOS path remains visible and unpassed. A result for only the Python variant of a mixed-language page belongs in a separately named subset. A coverage claim must state the platform and variant policy, for example: "57 of 113 pinned tutorial pages passed unchanged on macOS under the declared variant policy."
3. Report unchanged full passes, adapted completions, partial results, failures, blocked cases, and untested cases separately. Replacing an existing visualization application with a ROSM-2 workflow is an adaptation. Do not combine adapted and unchanged results into an unqualified compatibility percentage.
4. Retain OS-specific, mixed-language, and unsupported pages in the full ledger. Exclusions from a filtered subset must be listed with reasons and must not reduce the full-catalog denominator silently.
5. Enumerate the Python-priority subset by reviewed tasks and dependencies. The report's 19 `PY`-tagged pages are a planning aid, not a settled Python denominator or evidence of a Python-only dependency set.
6. Keep external course packages, inline links, API reference, How-To Guides, and external simulator manuals outside this pinned tutorial count. They may supply additional evidence and should be reported in their own named sets.

Every inventory entry currently remains unreviewed at the acceptance-case level and untested against a native ROSM-2 candidate. There are **no verified native passes**, rather than 113 observed failures.

## Questions for this decision round

These recommendations require the user's answers; they do not record agreement.

1. **Milestone breadth:** Adopt the foundation capability breadth for the first usable general ROS environment, covering ordinary Python projects, core ROS interactions, external interoperability, and owned 3D simulation, then expand ecosystem and tutorial coverage? Recommendation: yes. A majority of the tutorial catalog remains a broader coverage goal rather than the first release gate. This selects capabilities; question 2 independently selects the command-interface contract.
2. **Workflow compatibility:** Require familiar `colcon build` and the declared `ros2` command workflows alongside GPUI, preserving existing application source and explicitly recording package/launch/platform adaptations? Recommendation: yes. GUI usability and command workflows should be parts of the same product contract; an adapted launch cannot be reported as unchanged.
3. **Coverage claims:** Adopt the two-scorecard approach and proposed 113-page exercise baseline, with unchanged, adapted, partial, and variant-qualified results reported separately under the rules above? Recommendation: yes. Keep the broader catalog visible while making Python-first progress measurable.

After these answers, select the concrete first-release package examples, simulation/sensor scope, interoperability configurations, and placement of capabilities listed for further decision. Those choices depend on the agreed milestone breadth and must not be assumed from one course fixture. Runtime boundaries, numerical release gates, UX, installation, and the final phased roadmap remain with their existing GitHub decisions.
