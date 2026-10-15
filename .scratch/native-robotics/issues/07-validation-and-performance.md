# Define correctness, fidelity, and performance release gates

ID: 07
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: grilling
Labels: wayfinder:grilling
Status: claimed
Assignee: yoel / coordinating agent
Blocked by: 01, 04, 05

## Prerequisites

[Establish the Python tutorial and TurtleBot3 lab requirements](01-tutorial-and-course-requirements.md); [Define the first Python TurtleBot3 compatibility contract](04-compatibility-contract.md); [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md).

## Question

How will we prove the first lab behaves correctly and whether the native approach improves the user's experience?

Define a pinned Jazzy/Gazebo reference environment, a completed node fixture or independent infrastructure probe, and observable comparisons for the three worlds: message types/fields, scan geometry and invalid readings, velocity signs/units, FSM transitions, simulated-time pause/reset, startup, and shutdown. Establish the exact robot/world assets, physics engine, plugins, integration settings, sensor rates/noise, transforms, and command/acceleration behavior. The user requires Gazebo-equivalent physics and sensors: define numerical/statistical tolerances and repeatability without treating deliberate fidelity reductions as acceptable or assuming identical stochastic trajectories.

Require actual interoperability with ordinary Jazzy nodes for the relevant standard message types, naming/discovery and QoS; a Rust-to-Rust or application-internal test alone is insufficient. Include a real 3D presentation gate and its interaction with sensor rendering, responsive controls, and pause/reset. Resolve whether the viewport must be embedded in GPUI or may use a separate native window before finalizing that gate.

Choose benchmark workloads and hardware, cold/warm setup/startup measures, simulation real-time factor, memory/CPU, UI responsiveness, and a reproducible baseline. Compare equivalent physics, sensors, and rendering workloads; choose actual thresholds with the user, without invented speedup or universal FPS targets. The broader per-tutorial coverage matrix and counting policy belong to [Define Jazzy tutorial coverage and expansion criteria](12-tutorial-coverage-and-expansion.md), and do not block defining this first-lab gate.

Resolution specifies executable acceptance gates and their expected evidence for later implementation. It does not claim those gates have passed.

## Comments

Pending user clarification for the presentation gate: must the interactive 3D robot/world view be inside the GPUI window, or may the first milestone use a separate native Gazebo window? Recommendation offered: embed it in GPUI to match the unified-interface goal, and make viewport integration a required feasibility test. No answer is recorded yet. The 3D requirement itself is already accepted and must not be re-opened as a 2D-first option.

