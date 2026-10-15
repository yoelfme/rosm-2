# Product

<!-- impeccable:product-schema 1 -->

## Platform

macOS — native desktop, initially Apple Silicon.

## Stack

Rust application code and GPUI interface. Existing native dependencies may be reused. Python ROS 2 Jazzy examples are the first compatibility target; the architecture must accommodate later language clients.

## Users

Robotics and automation learners, initially the user's postgraduate coursework. The interface must also be approachable for people coming from ROS, using recognizable concepts and terminology.

## Product Purpose

A native robotics learning environment with its own UI and an integrated, interactive 3D scene. Make it easier to run a Python robotics lesson, observe robot behavior, and understand the ROS activity behind it on a Mac.

## Operating Context

The first course scenario is the TurtleBot3 Burger FSM lab: student Python, lidar input, motion commands, simulation time, and three provided worlds. The supplied Python source is an exercise with intentional TODOs.

Normal lesson execution is native on the Mac. A Linux Jazzy environment may be a testing reference. Intel Mac support and physical TurtleBot3 control are deferred beyond the first milestone.

## Capabilities and Constraints

- [First-lab compatibility contract](https://github.com/yoelfme/rosm-2/issues/5): preserve completed Python imports/API calls, permit a macOS-specific launcher, require real Jazzy interoperability, 3D from the beginning, and Gazebo-equivalent physics and sensors.
- [Native execution boundary](https://github.com/yoelfme/rosm-2/issues/6): native dependencies are permitted; normal use does not require a Linux VM/container.
- [Native product experience](https://github.com/yoelfme/rosm-2/issues/14): ROSM-2 owns the UI and learner interactions; the 3D view is inside GPUI. The product is not a container for the existing Gazebo interface.
- The exact simulator/runtime integration, supported macOS versions, installation model, editor integration, and screen layout remain undecided.
- The [first-lab validation direction](docs/product/first-lab-validation.md) specifies the accepted M4 Max benchmark target, approximately real-time simulation, 30 FPS minimum with a 60 FPS target, UI feedback within 100 ms for at least 95% of interactions, pause/reset policy, and [twelve-topic observability scope](docs/product/first-lab-channels.md). Detailed measurement rules remain pending and runtime performance is unverified.

## Evidence on Hand

The [wayfinding map](https://github.com/yoelfme/rosm-2/issues/1) links pinned course and upstream documentation research. No native runtime, 3D integration, performance improvement, or tutorial pass has been demonstrated yet.

## Product Principles

- Preserve ROS meaning: recognizable names and concepts, with explanations where helpful.
- Make the learning task coherent across Python execution, the 3D scene, and observed ROS data.
- Preserve simulation fidelity and make supported behavior explicit.
- Own the native experience while reusing suitable underlying libraries.

## Open UX Decisions

The [first-lab UX brief](docs/product/first-lab-ux.md) proposes a workflow for review. Its layout, editor choice, shortcuts, and detailed interactions are not yet accepted design decisions. No visual style or design system has been selected.
