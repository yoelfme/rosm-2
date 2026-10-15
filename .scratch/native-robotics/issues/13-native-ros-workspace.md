# Define the native workspace and ROS-familiar experience

ID: 13
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: grilling
Labels: wayfinder:grilling
Status: resolved
Assignee: yoel / coordinating agent
Blocked by: 04, 05

## Prerequisites

[Define the first Python TurtleBot3 compatibility contract](04-compatibility-contract.md); [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md).

## Question

What must ROSM-2 own as a product experience, and how should people familiar with ROS adapt to it?

Set whether the required interactive 3D view belongs inside the GPUI application and whether ROSM-2 owns the learner-facing UI and interactions, or merely contains the existing simulator interface. Clarify whether recognizable ROS concepts and terminology are part of the UX requirement. Specific screen composition and implementation mechanisms remain separate decisions.

## Answer

The user required the 3D view inside GPUI and clarified: “our goal is not just simply create a app that will work as an iframe for what ROS is.” They then required “our own UI with a good UX, easy for the users to adapt specially if they come from Ros.”

The accepted product direction is an owned native robotics learning experience:

- The interactive 3D robot/world view is inside the GPUI application from the first milestone.
- ROSM-2 provides its own UI and meaningful learner interactions; containing the existing Gazebo UI or remote desktop does not meet the goal.
- The UX must be approachable for people familiar with ROS. Preserve recognizable domain concepts and terminology while improving the learning workflow.
- The prior allowance for native dependencies still applies. Reusing physics, sensor, or rendering internals is compatible with owning the product experience; the exact integration remains an architecture decision.

The feasibility proof must therefore exercise application-owned controls and scene interaction against actual simulation state, not only show an image in a window. Specific navigation, layout, editor integration, shortcuts, diagnostics, and interaction details remain subject to the workflow prototype and user review.

The [product context](../../../PRODUCT.md) summarizes these requirements. The [first-lab UX brief](../../../docs/product/first-lab-ux.md) is a proposed interaction direction, not an accepted layout. [Prototype the first Python robotics learning workflow](08-learning-workflow.md) can proceed from the agreed product contract using clearly labelled simulated data; final backend architecture is not a prerequisite for discussing that experience.
