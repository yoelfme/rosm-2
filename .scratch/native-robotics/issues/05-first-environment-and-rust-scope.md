# Bound the first native environment and Rust rewrite scope

ID: 05
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: grilling
Labels: wayfinder:grilling
Status: resolved
Assignee: yoel / coordinating agent
Blocked by: none

## Question

What must run natively in the first usable release, on which Macs, and which dependencies may be reused?

Agree the runtime boundary for Python execution, ROS communication, physics/sensors, rendering, and UI; whether a Linux environment is allowed only as a conformance reference or also during normal use; whether existing non-Rust native dependencies are acceptable; and whether the first target is Apple Silicon simulation alone.

Detailed macOS version support and offline/install expectations belong to [Choose reproducible installation and dependency maintenance](09-distribution-and-maintenance.md). The current simulation setup and performance baseline belong to [Define correctness, fidelity, and performance release gates](07-validation-and-performance.md). Development capacity and the course deadline belong to [Agree the implementation specification and phased roadmap](10-specification-and-roadmap.md). These details remain unconfirmed and are not prerequisites for choosing the initial native execution boundary.

The charting conversation asks about dependency reuse and an Apple Silicon simulation-first scope. Capture the user's actual answers, leaving unanswered requirements explicit. Resolve through live discussion.

## Comments

2026-10-14 charting prompts: may the Rust application reuse native libraries for ROS, physics, and asset loading; and is the first supported environment Apple Silicon simulation with no Linux VM/container during normal use (Linux allowed as a reference)? These were initially unanswered; the user subsequently accepted both as part of “yes to all three.”

## Answer

The user explicitly accepted the three summarized scope recommendations with “yes to all three.” This ticket resolves the environment and dependency boundaries:

- The first supported environment is simulation on Apple Silicon Macs.
- Normal lesson execution runs locally and natively, including Python execution, robot communication, simulation, and the GPUI interface; a Linux VM/container is not a runtime prerequisite.
- A Linux Jazzy environment is permitted as a testing reference.
- Our application code is written in Rust with GPUI. Existing native libraries for ROS, physics, and asset loading may be reused, including C/C++ dependencies. Specific libraries remain to be selected after feasibility testing.
- Intel Mac support and controlling a physical TurtleBot3 are deferred beyond the first milestone.

This is a scope decision, not proof that a particular native stack works. The precise supported macOS versions, installation model, reference setup, performance thresholds, schedule, and capacity remain with the linked downstream tickets. The separate accepted launcher decision is recorded in [Define the Python compatibility and tutorial coverage contract](04-compatibility-contract.md).

