# Define correctness, fidelity, and performance release gates

ID: 07
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: grilling
Labels: wayfinder:grilling
Status: open
Assignee: none
Blocked by: 01, 04, 05

## Prerequisites

[Establish the Python tutorial and TurtleBot3 lab requirements](01-tutorial-and-course-requirements.md); [Define the Python compatibility and tutorial coverage contract](04-compatibility-contract.md); [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md).

## Question

How will we prove the first lab behaves correctly and whether the native approach improves the user's experience?

Define a pinned Jazzy reference environment, a completed node fixture, and observable comparisons for the three worlds: message types/fields, scan geometry and invalid readings, velocity signs/units, FSM transitions, simulated-time pause/reset, startup, and shutdown. Agree tolerances for physics and traces rather than assuming identical trajectories.

Define the broader tutorial conformance matrix and test layers so a passing lab cannot imply general ROS compatibility. Choose benchmark workloads and hardware, cold/warm setup/startup measures, simulation real-time factor, memory/CPU, UI responsiveness, and a reproducible baseline. Choose actual thresholds with the user; no invented speedup or universal FPS target.

Resolution specifies executable acceptance gates and their expected evidence for later implementation. It does not claim those gates have passed.

