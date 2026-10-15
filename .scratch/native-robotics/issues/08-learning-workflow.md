# Prototype the first Python robotics learning workflow

ID: 08
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: prototype
Labels: wayfinder:prototype
Status: open
Assignee: none
Blocked by: 04, 05, 06

## Prerequisites

[Define the first Python TurtleBot3 compatibility contract](04-compatibility-contract.md); [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md); [Choose the runtime, language, simulator, and UI boundaries](06-architecture.md).

## Question

What should a learner see and do to open the course lab, edit/run Python, inspect the robot and lidar, diagnose an error, and pause/reset the simulation?

After the runtime boundaries and initial supported environment are agreed, create the cheapest reviewable workflow artifact that answers these questions. Include the required 3D robot/world view, camera interaction, simulator state, logs/errors, Python process lifecycle, world choice, and clear unsupported-feature behavior. A top-down view may be supplementary; it cannot replace the required 3D view. Determine whether the user's existing editor remains part of the workflow before designing an editor.

Keep the prototype disposable and label simulated data. Have the user react to it; record accepted behavior and unresolved questions. A visual prototype is not proof of native ROS or simulator feasibility.

