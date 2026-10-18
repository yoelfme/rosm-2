# Product

<!-- impeccable:product-schema 1 -->

## Platform

macOS — native desktop, initially Apple Silicon.

## Stack

Rust application code and an application-owned GPUI interface. Existing native dependencies may be reused. Python ROS 2 Jazzy compatibility is the initial language priority; the architecture must accommodate other language clients.

## Users

People developing, researching, operating, or learning robotics with ROS. Personal, academic, and professional projects are all part of the product's intended audience.

## Product Purpose

A general-purpose ROS-compatible robotics platform for macOS, written in Rust with a native GPUI interface. Make existing ROS projects easier to set up, run, inspect, and develop while preserving familiar ROS concepts and behavior.

The ambition is a better native ROS experience across ordinary robotics projects. Compatibility with existing ROS programs and packages is a product goal; its supported extent must be demonstrated rather than assumed.

## Operating Context

Users bring ROS packages, workspace directories, launch configurations, custom interfaces, and their own robotics programs. The application must be useful for ROS activity with or without a simulated robot. Integrated, interactive 3D is a required capability, not a prerequisite for every project or run.

Normal supported execution is native on the Mac, without a Linux VM or container as a runtime prerequisite. Linux Jazzy may be used as an independent testing reference. Apple Silicon is the initial platform boundary; broader platform and hardware support belongs in the general compatibility roadmap.

The user's coursework, the TurtleBot3 Burger FSM package, and the Jazzy tutorials are representative compatibility tests. They do not define the product's audience, navigation, architecture, or first milestone. Passing one exercise does not establish general ROS compatibility, and completing that exercise is not a prerequisite for defining the platform.

## Capabilities and Constraints

- Preserve ROS concepts and semantics across supported packages: nodes, topics, services, actions, parameters, names/namespaces, interfaces, launch configuration, time, frames, and communication policies. The [accepted coverage direction](docs/product/compatibility-coverage.md) places these capability families in the first usable general Python ROS environment, followed by broader ecosystem coverage. The [release-gate contract](docs/product/release-gates.md) specifies assessed APIs, command variants and workloads; implementation evidence is still required.
- Python compatibility comes first. Preserve existing imports and ROS API behavior where support is claimed; state any required source, build, command, or launcher adaptations explicitly. Additional language clients must have a viable architectural path.
- Support familiar `colcon build` and declared `ros2` command workflows alongside GPUI. List supported subcommands/options explicitly and report adapted workflows separately from unchanged support.
- Include basic topic recording/replay in MCAP and SQLite3 and managed-node lifecycle in the first usable release, with declared CLI/Python workflows and native inspection. The [accepted first-release scope](docs/product/first-release-scope.md) identifies representative package evidence and subsequent-coverage boundaries.
- Exchange messages with ordinary ROS 2 Jazzy systems. Source/API compatibility, package/tooling compatibility, and interoperability are distinct claims and need distinct evidence.
- Own the native controls, navigation, inspection, diagnostics, and interactive 3D experience inside GPUI. Reusing backend libraries is permitted; embedding the existing simulator desktop does not fulfill this requirement.
- Preserve physics and sensor fidelity when simulation is involved. Gazebo-equivalent behavior needs declared reference profiles and workload-specific validation; a single robot's configuration is not the platform's universal model.
- Cover configurable wheeled robots, jointed mechanisms, and RGB/depth scenes initially, including declared lidar, IMU, contact, camera, and point-cloud behavior. Support URDF/Xacro and declared SDFormat features, with plugin claims limited to validated systems.
- Require independent native Mac processes and separate-host LAN interoperability with Ubuntu 24.04/Jazzy, initially using Fast DDS as the reference peer. The accepted architecture also uses native Fast DDS initially; Linux is a test peer, not required for ordinary use.
- Discover and inspect the actual ROS graph and supported custom message types. Fixture topic lists are test coverage, not a product whitelist. Missing type support or unsupported behavior must be visible.
- Report capability/package coverage separately from tutorial coverage. Use the accepted pinned 113-exercise Jazzy baseline, explicit platform/language variants, and distinct unchanged, adapted, and partial results. A majority of the catalog is a broader goal rather than the first-release gate.
- Keep the accepted experience direction: approximately real-time simulation at requested 1x, a 30 FPS floor with a 60 FPS target during the defined 3D workload, and visible UI feedback within 100 ms for at least 95% of interactions. The accepted [release gates](docs/product/release-gates.md) define workloads and detailed budgets on the M4 Max/36 GiB reference machine; measurements and broader hardware qualification remain required.

## Current development delivery

The 2026-10-18 owner decision uses source builds and local checks for the current
engineering stage. Developer ID signing and hosted CI are deferred; users with
repository access can clone and build the implemented foundation. The
[local validation policy](docs/development/local-validation.md) records the scope.
The full GPUI product and future signed binary release still require their own
implementation and qualification.

## Evidence on Hand

The [implementation specification](SPEC.md) and [phased roadmap](ROADMAP.md) are the accepted implementation handoff. The [wayfinding map](https://github.com/yoelfme/rosm-2/issues/1) records their decision history. The [validation evidence index](docs/validation/README.md) distinguishes measured Linux fixture behavior and bounded native experiments from product requirements. Native Python/Jazzy programs and generated interfaces, native physics and GPU sensors, and a live application-owned GPUI viewport have been demonstrated in isolated experiments. Generic asset/package coverage, separate-host Jazzy interoperability, production installation, release performance and any performance improvement remain unverified.

The 2026-10-15 scope correction supersedes earlier language describing ROSM-2 as a learning environment or making the TurtleBot3 lesson the first product milestone. Existing research and fixture observations remain useful within their stated scope.

## Product Principles

- Organize the experience around ROS projects and workflows, using recognizable names and concepts.
- Support different robots, packages, interfaces, and workloads through general capabilities rather than course-specific behavior.
- Make ordinary workflows approachable while preserving access to technical detail.
- Preserve user code, project structure, diagnostic context, and clearly identified run history.
- Treat tutorials and real projects as evidence of compatibility, not as the product's feature boundaries.
- Own the native experience while reusing suitable underlying libraries.

## Planning completion

The first-release breadth, [runtime architecture](docs/product/runtime-architecture.md), [release gates](docs/product/release-gates.md), [workspace UX](docs/product/workspace-ux.md), [installation and maintenance](docs/product/distribution.md), and bounded feasibility staging are accepted. Separate-host LAN validation, numerical fidelity calibration, production crash recovery and performance remain mandatory implementation gates. The user accepted the [final specification](SPEC.md) and [phased roadmap](ROADMAP.md) on 2026-10-15 (workspace date), completing Wayfinder. No planning decision remains open; implementation follows the accepted roadmap. Accepted requirements are not product support claims.
