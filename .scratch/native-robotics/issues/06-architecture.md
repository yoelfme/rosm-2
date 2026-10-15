# Choose the runtime, language, simulator, and UI boundaries

ID: 06
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: grilling
Labels: wayfinder:grilling
Status: open
Assignee: none
Blocked by: 02, 03, 04, 05, 11

## Prerequisites

[Investigate native Python ROS compatibility around a Rust core](02-python-runtime-and-language-boundary.md); [Investigate native TurtleBot3 simulation and GPUI integration](03-native-simulation-and-gpui.md); [Define the Python compatibility and tutorial coverage contract](04-compatibility-contract.md); [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md).

[Prove the first native Python, simulation, and GPUI path](11-native-feasibility-prototype.md) supplies observed feasibility before this choice becomes final.

## Question

Given the accepted compatibility contract and research evidence, which architecture makes the first lab feasible while keeping future language clients and simulators replaceable?

Choose ownership of ROS behavior, Python execution and dependencies, generated interfaces, transport/discovery, simulation time, simulator state, rendering, and GPUI presentation. Compare native component reuse with a Rust runtime replacement using the evidence. Specify process boundaries, extension contracts, failure handling, and unsupported-feature behavior without committing to speculative universal abstractions.

Identify any feasibility question that requires a cheap prototype before the decision can close. Record consequential trade-offs with an ADR if warranted. Resolution is an agreed architecture and its remaining implementation risks, not an implementation.

