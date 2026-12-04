# ROSM-2 documentation

This index lists every guide in the repository, grouped by what you want to do. New to ROSM-2? Start with the [README](../README.md), then the [turtlesim example](../examples/turtlesim/README.md).

## Learn by doing: worked examples

Each example is a complete ROS workspace that you copy, open and run. The [examples index](../examples/README.md) explains their shape.

| Example | What you build |
| --- | --- |
| [turtlesim](../examples/turtlesim/README.md) | The ROS 2 Jazzy turtlesim tutorial, driven from a ROSM-2 owned run. |
| [fsm-demo](../examples/fsm-demo/README.md) | A TurtleBot3 obstacle-avoidance node on ROSM-2's own simulation, and the same lab as a launch run. |
| [e2e-pilot](../examples/e2e-pilot/README.md) | A camera-driven F1 car that laps four circuits with a learned model. |

## Use ROSM-2: guides

| Guide | Read it to |
| --- | --- |
| [Native development workbench](development/workbench.md) | Use the window: views, controls, keyboard shortcuts, runs, records and the command line. |
| [Workspaces](development/workspaces.md) | Learn how ROSM-2 reads a ROS workspace, builds it and runs Python programs. |
| [Source builds and local validation](development/local-validation.md) | Build ROSM-2 and run its checks. |
| [Typed ROS–Harmonic bridge](development/bridge.md) | Map Gazebo topics to ROS topics in a simulation configuration. |
| [Native scene stream](development/scene.md) | Learn how the simulation reaches the 3D viewport. |

## Look it up: reference

| Reference | Contents |
| --- | --- |
| [`rosm2` verbs](development/rosm2-cli.md) | Every `rosm2` verb, and every `ros2` verb group that passes through. |
| [Runtime selection](development/ros-contexts.md) | The `runtime.json` format and the observation context. |
| [Simulation configuration schema](../schema/simulation-v3.schema.json) | The JSON schema of simulation configuration version 3. |
| [Glossary](../GLOSSARY.md) | The terms the project uses, with one meaning each. |
| [Design system](../DESIGN.md) | The colors, type and components of the window. |

## Understand the design

### Product

| Document | Subject |
| --- | --- |
| [Product charter](../PRODUCT.md) | Who ROSM-2 is for and what it must do. |
| [Implementation specification](../SPEC.md) | The accepted implementation plan. |
| [Roadmap](../ROADMAP.md) | The phases of the implementation. |
| [Runtime and extension boundaries](product/runtime-architecture.md) | The process and language boundaries. |
| [General ROS workspace experience](product/workspace-ux.md) | The accepted workspace layout and flows. |
| [First usable release: scope](product/first-release-scope.md) | What the first release includes. |
| [Release gates](product/release-gates.md) | What a release must prove, and how it is measured. |
| [Generic ROS compatibility coverage](product/compatibility-coverage.md) | How compatibility is organized and reported. |
| [Installation and dependency maintenance](product/distribution.md) | The plan for a signed app and its dependencies. |

### Architecture decision records

| ADR | Decision |
| --- | --- |
| [0001](adr/0001-native-ros-and-simulation-reuse.md) | Reuse native ROS and simulation behind a Rust-owned application. |
| [0002](adr/0002-independent-owned-viewport.md) | Keep the user viewport independent of physics and sensor cameras. |
| [0003](adr/0003-run-record-retention.md) | Keep every run record until the user deletes it. |
| [0004](adr/0004-console-session-is-a-view.md) | A console session is a recorded view of the window, not an owned program. |
| [0005](adr/0005-launch-run-executor.md) | ROSM-2 executes launch descriptions itself. It does not wrap `ros2 launch`. |
| [0006](adr/0006-third-party-assets-fetched-at-build.md) | Third-party robot and world assets are fetched at build time, never vendored. |

### Research

| Study | Question |
| --- | --- |
| [Launch files to simulation configuration](research/launch-to-simulation-corpus.md) | How much of a real launch-file corpus converts to a simulation configuration. |
| [Simulation configuration format](research/simulation-config-format.md) | JSON or another format for the simulation configuration. |
| [YAML for simulation configuration version 3](research/yaml-deep-dive.md) | The facts, risks and recommendation behind YAML for version 3. |

## Evidence

The [validation evidence index](validation/README.md) lists each test run, what it proves and what it does not prove. The dated folders under `docs/validation/` keep the original output and checksums. Do not edit them.

The internal engineering notes for earlier phases are in [foundation](development/foundation.md), [Harmonic control](development/harmonic.md), [ROS relocation](development/ros-relocation.md), [supervision evidence](development/supervision-evidence.md), [bounded reset](development/reset.md), [run diagnostics](development/diagnostics.md) and the [Phase 2 final review](development/phase2-final-review.md). The TurtleBot3 fixture studies are in [`product/`](product/first-lab-ux.md).

## How the project is run

Decisions and status live in [GitHub Issues](https://github.com/yoelfme/rosm-2/issues). The [wayfinding map](https://github.com/yoelfme/rosm-2/issues/1) indexes the decisions behind the specification and the roadmap. The [tracker conventions](agents/issue-tracker.md) describe labels, claims and dependencies. The [design packages](design/ui-v2/README.md) hold the accepted window designs.
