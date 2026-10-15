# Investigate native Python ROS compatibility around a Rust core

ID: 02
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: research
Labels: wayfinder:research
Status: claimed
Assignee: yoel / python-runtime research agent
Blocked by: none

## Research context

Branch: `research/python-runtime`
Planned report: `docs/research/python-runtime.md`
Working checkout: `.worktrees/python-runtime/`
Publication: local only; no Git remote configured.

## Question

Which architecture candidates can preserve the first lab's Python ROS API behavior on Apple Silicon while allowing additional language clients later?

Compare reuse of native ROS rcl/rmw/rclpy components, a Rust implementation behind a documented Python compatibility layer, and a process/protocol adapter. Trace the distinction between Python import/API compatibility, generated message types and serialization, graph/discovery and QoS, timers/executors and simulated time, CLI/package compatibility, and wire interoperability.

Check current primary-source support for Jazzy, Apple Silicon, relevant Rust ROS/DDS projects, and Python extension/process integration. Identify exact native prerequisites, licenses, distribution implications, missing APIs, and limitations of purported pure-Rust replacements. Evaluate the second-language extension seam without implementing another client language. Treat reuse and full-Rust options as alternatives until the user sets the boundary.

Deliver one cited report with a candidate comparison, disqualifying constraints, recommended narrow feasibility experiments, and clearly separated verified facts, inference, and untested claims. Do not select the architecture for the user or implement it.

