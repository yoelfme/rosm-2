# Choose the runtime, language, simulator, and UI boundaries

ID: 06
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: grilling
Labels: wayfinder:grilling
Status: open
Assignee: none
Blocked by: 02, 03, 04, 05, 11, 13

## Prerequisites

[Investigate native Python ROS compatibility around a Rust core](02-python-runtime-and-language-boundary.md); [Investigate native TurtleBot3 simulation and GPUI integration](03-native-simulation-and-gpui.md); [Define the first Python TurtleBot3 compatibility contract](04-compatibility-contract.md); [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md).

[Prove the first native Python, simulation, and GPUI path](11-native-feasibility-prototype.md) supplies observed feasibility before this choice becomes final.

[Define the native workspace and ROS-familiar experience](13-native-ros-workspace.md) fixes product ownership and integrated 3D requirements.

## Question

Given the accepted compatibility contract and research evidence, which architecture makes the first lab feasible while keeping future language clients and simulators replaceable?

Choose ownership of ROS behavior, Python execution and dependencies, generated interfaces, transport/discovery, simulation time, simulator state, rendering, and GPUI presentation. Compare native component reuse with a Rust runtime replacement using the evidence. Specify process boundaries, extension contracts, failure handling, and unsupported-feature behavior without committing to speculative universal abstractions.

Honor the accepted first-milestone contract: 3D from the beginning, interoperability with ordinary Jazzy nodes, and Gazebo-equivalent physics and sensors. Native Gazebo is the initial feasibility candidate; a simplified planar replacement is not an approved fallback. Distinguish the renderer used by sensors from the user-facing 3D viewport, and establish ownership of camera input, scene updates, rendered frames, and UI interaction.

Identify any feasibility question that requires a cheap prototype before the decision can close. Record consequential trade-offs with an ADR if warranted. Resolution is an agreed architecture and its remaining implementation risks, not an implementation.

The required viewport placement and product ownership are settled in [Define the native workspace and ROS-familiar experience](13-native-ros-workspace.md). Rust/GPUI must own the application experience and meaningful scene interactions. Compare integration of simulator state/rendering APIs with an independently rendered scene; judge each against the same physics/sensor fidelity, visual consistency, interaction, and performance gates. Reusing renderer internals does not imply embedding its existing GUI. The backend-facing contract must expose the state and operations needed by the product instead of only supplying a captured desktop.

Use the accepted requirements, the workflow prototype's proposals, and native feasibility evidence when choosing the final integration. Exact editor behavior and screen layout remain UI decisions; keep them separate from simulation and ROS protocol semantics.

