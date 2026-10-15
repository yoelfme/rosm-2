# Investigate native Python ROS compatibility around a Rust core

ID: 02
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: research
Labels: wayfinder:research
Status: resolved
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

## Answer

Resolved 2026-10-14 as documentary research. Native upstream Python ROS reuse and a bounded Python compatibility layer over a Rust ROS client remain candidates; process isolation can accompany either. Upstream `rclpy` and `rclrs` retain native ROS dependencies. `ros2-client` has relevant ROS features and Jazzy interoperability evidence, but its distinct API does not establish Python tutorial or CLI/launch compatibility. Current official platform policy does not establish Jazzy Apple Silicon support.

The report separates source/API, message, execution/time, package/CLI, and wire contracts, and identifies native prerequisites, distribution constraints, and bounded feasibility experiments. No candidate was installed, built, or tested on this Mac. Architecture and dependency-reuse choices remain open.

Evidence: [Native Python compatibility around a Rust robotics core](../../../.worktrees/python-runtime/docs/research/python-runtime.md).

- Branch: `research/python-runtime`
- Commit: `1a4352fe10c864d58d86c4c425a44736afe151e8`
- Report: `docs/research/python-runtime.md`
- Publication: retained locally because no Git remote is configured; no PR or merge.

The follow-up questions live in [Define the Python compatibility and tutorial coverage contract](04-compatibility-contract.md), [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md), [Prove the first native Python, simulation, and GPUI path](11-native-feasibility-prototype.md), and [Choose the runtime, language, simulator, and UI boundaries](06-architecture.md).

