# Prototype the first Python robotics learning workflow

ID: 08
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: prototype
Labels: wayfinder:prototype
Status: claimed
Assignee: yoel / coordinating agent
Blocked by: 04, 05, 13

## Prerequisites

[Define the first Python TurtleBot3 compatibility contract](04-compatibility-contract.md); [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md); [Define the native workspace and ROS-familiar experience](13-native-ros-workspace.md).

## Question

What should a learner see and do to open the course lab, edit/run Python, inspect the robot and lidar, diagnose an error, and pause/reset the simulation?

Use the accepted first-lab and native-product contracts to create the cheapest reviewable workflow artifact that answers these questions. Include our own native controls and navigation, the integrated 3D robot/world view, camera/selection interaction, simulator state, logs/errors, Python process lifecycle, world choice, and clear unsupported-feature behavior. Use familiar ROS terminology and progressively expose advanced details. A top-down view may be supplementary; it cannot replace the required 3D view. Determine whether the user's existing editor remains part of the workflow before designing an editor.

The experience can be explored with explicitly simulated state before the final backend architecture is chosen. Record assumptions and revisit them against proven runtime capabilities; do not block early UX discussion on implementation mechanisms. Retain the distinction between native application interaction and containing the existing Gazebo interface.

Keep the prototype disposable and label simulated data. Have the user react to it; record accepted behavior and unresolved questions. A visual prototype is not proof of native ROS or simulator feasibility.

## Comments

The [first-lab UX brief](../../../docs/product/first-lab-ux.md) proposes the primary learning loop, a candidate screen composition, ROS familiarity principles, and review scenarios. It is a discussion artifact, not an accepted design or working UI. The next artifact should make these interactions concrete for user review. This ticket stays claimed and unresolved until that live review establishes the workflow.

