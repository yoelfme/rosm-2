<h1 align="center">ROSM-2</h1>

<p align="center">
  <strong>A native ROS 2 workbench for macOS, written in Rust.</strong><br>
  Open a ROS workspace, install its packages, build it, run it, simulate it and inspect it from one window. No Linux VM, no container.
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="examples/README.md">Examples</a> ·
  <a href="docs/README.md">Documentation</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/status-pre--release-orange" alt="Status: pre-release">
  <img src="https://img.shields.io/badge/platform-macOS%2014%2B%20(Apple%20silicon)-lightgrey" alt="Platform: macOS 14 or later on Apple silicon">
  <img src="https://img.shields.io/badge/ROS%202-Jazzy-blue" alt="ROS 2 Jazzy">
  <img src="https://img.shields.io/badge/rust-1.93-b7410e" alt="Rust 1.93">
  <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green" alt="License: MIT OR Apache-2.0">
</p>

![The ROSM-2 window runs the TurtleBot3 obstacle-avoidance lab. The 3D scene shows the robot among boxes, the sidebar lists the owned nodes and topic rates, and the run output shows the node's state transitions.](examples/fsm-demo/img/08-scene-and-output.jpg)

<p align="center"><sub>The <a href="examples/fsm-demo/README.md">fsm-demo example</a>: a TurtleBot3 avoids obstacles in ROSM-2's own simulation.</sub></p>

> [!IMPORTANT]
> ROSM-2 is **pre-release software**. You build it from source. There is no signed binary, no Homebrew formula and no crates.io package yet. The [first-release scope](docs/product/first-release-scope.md) and the [release gates](docs/product/release-gates.md) say what a release must prove. Expect rough edges and breaking changes.

## Why ROSM-2

ROS 2 on a Mac usually means a Linux VM, a container or a long manual source build. ROSM-2 runs ROS 2 Jazzy natively on macOS and puts the whole development loop in one native window:

- **Workspaces.** Open a ROS workspace folder. ROSM-2 reads each `package.xml` and the console scripts in `setup.py` and `setup.cfg`. It lists the packages and their entry points, and names each missing dependency with the package that provides it.
- **Install and build.** **Install packages** solves the workspace environment with [pixi](https://pixi.sh) and [RoboStack](https://robostack.github.io). **Build** runs `colcon`. You type no terminal command.
- **Owned runs.** Start a program or a launch file from the window. The window owns every process that it starts, shows the output by source and stops the complete process tree when you press **Stop owned run**.
- **Live graph.** See the nodes, topics, measured rates and the owner of each node, for owned and external nodes.
- **Integrated 3D simulation.** ROSM-2 runs Gazebo Harmonic physics and sensors headless and draws the world in its own GPU viewport. You can pause, reset and follow the robot.
- **Records.** Each install, build and run writes a record with its command, environment and output. You can open a past run at any time.
- **A familiar command line.** `rosm2` passes every `ros2` verb through under the selected runtime, so `rosm2 topic list` works like `ros2 topic list`.

ROSM-2 keeps ROS concepts as they are: nodes, topics, services, parameters, launch files and `colcon`. The goal is to run ROS packages without changes. Today one example launch file still needs a small macOS patch, and broad compatibility is not measured yet. The [product charter](PRODUCT.md) gives the full goals.

## Status

| Area | State |
| --- | --- |
| Workspace discovery, install, build and owned runs | Works in the worked examples. |
| ROS graph, topic rates and run records | Works in the worked examples. |
| Native simulation (Gazebo Harmonic physics, ROSM-2 viewport) | Works for the worked examples. |
| Launch files as owned launch runs | Works for the worked examples. |
| `rosm2` command line with `ros2` passthrough | Works. Programs that `rosm2 run` and `rosm2 launch` start are not owned runs. See [the verb list](docs/development/rosm2-cli.md). |
| Signed and notarized app, installer | Not started. See [distribution](docs/product/distribution.md). |
| Broad ROS package compatibility | Not measured yet. See [compatibility coverage](docs/product/compatibility-coverage.md). |

The [validation evidence index](docs/validation/README.md) records what each test run proves and what it does not prove.

## Install

### Requirements

- A Mac with Apple silicon and macOS 14 or later.
- The Apple command-line tools: `xcode-select --install`.
- [rustup](https://rustup.rs). The repository's `rust-toolchain.toml` selects Rust 1.93.0 for you.
- Python 3.11 or later.
- [pixi](https://pixi.sh): `curl -fsSL https://pixi.sh/install.sh | sh`. Open a new shell after the install so that `~/.pixi/bin` is on your `PATH`.

You do not install ROS 2 yourself. Each workspace declares its ROS packages in a `pixi.toml` file, and ROSM-2 installs them into that workspace.

### Build from source

```sh
git clone https://github.com/yoelfme/rosm-2.git
cd rosm-2
cargo build --locked --workspace
```

The build writes two programs to `target/debug/`:

| Program | What it is |
| --- | --- |
| `rosm2-app` | The native window. |
| `rosm2` | The command line. `rosm2 open` starts the window. Every `ros2` verb passes through. |

Check the command line:

```sh
target/debug/rosm2 version
```

It prints `rosm2 0.1.0`. Until you select a runtime, it also prints `No runtime selection was found.` and the ways to select one.

### Simulation workers (optional)

The 3D simulation needs three native workers. Build them once, from the repository root:

```sh
python3 scripts/build-natives.py
```

The script installs the repository's Gazebo Harmonic prefix with pixi, builds `scene-native`, `harmonic-native` and `bridge-native`, and copies them beside the window. You do not need them for workspaces that do not simulate.

## Quickstart

This quickstart runs the ROS 2 turtlesim tutorial in ROSM-2. It needs no simulation workers.

1. Copy the example to a new workspace folder:

   ```sh
   cp -R examples/turtlesim ~/turtle_ws
   ```

2. Open the window on the workspace, with the workspace's runtime selection:

   ```sh
   target/debug/rosm2 --selection ~/turtle_ws/runtime.json open ~/turtle_ws
   ```

3. Click **Install packages**. The first install downloads about 2.3 GB of RoboStack packages and takes a few minutes.
4. Click **Build**.
5. Start `turtlesim_node`, then select the `drive` program and click **Start program**. The [turtlesim example](examples/turtlesim/README.md) gives each step with screenshots.

## Examples

Each worked example is a complete ROS workspace that you copy and open. Its README reads top to bottom and shows the window at each step.

| Example | What it shows | Needs simulation workers |
| --- | --- | --- |
| [turtlesim](examples/turtlesim/README.md) | The Jazzy turtlesim tutorial, driven from a ROSM-2 owned run. | No |
| [fsm-demo](examples/fsm-demo/README.md) | A TurtleBot3 obstacle-avoidance state machine in three worlds on ROSM-2's own simulation, and the same lab as a launch run. | Yes |
| [e2e-pilot](examples/e2e-pilot/README.md) | A camera-driven F1 car that laps four Gazebo Harmonic circuits with a PilotNet ONNX model. | Yes |

## Documentation

The [documentation index](docs/README.md) lists every guide. Start with these:

- [Workbench guide](docs/development/workbench.md): the window, its views, shortcuts and records.
- [`rosm2` command line](docs/development/rosm2-cli.md): native verbs and `ros2` passthrough.
- [Workspaces](docs/development/workspaces.md): how ROSM-2 reads a ROS workspace.
- [Runtime selection](docs/development/ros-contexts.md): the `runtime.json` format.
- [Glossary](GLOSSARY.md): the terms the project uses.

## How it works

ROSM-2 is a Cargo workspace of six crates, plus Python and C++ workers that run inside the ROS environment.

| Crate | Role |
| --- | --- |
| [`rosm-workbench`](crates/rosm-workbench) | The GPUI window `rosm2-app` and its state. |
| [`rosm2`](crates/rosm2) | The command line. |
| [`rosm-runtime`](crates/rosm-runtime) | Runtime selection, process supervision and run records. |
| [`rosm-workspace`](crates/rosm-workspace) | ROS workspace discovery and launch file conversion. |
| [`rosm-scene`](crates/rosm-scene) | Frame transport from the simulation to the viewport. |
| [`rosm-bridge`](crates/rosm-bridge) | The bridge between the simulation and ROS topics. |

The [runtime architecture](docs/product/runtime-architecture.md) and the [architecture decision records](docs/adr) explain the design. The [implementation specification](SPEC.md) and the [roadmap](ROADMAP.md) say what comes next.

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) for the build, the checks and the pull request flow. Everyone who takes part agrees to the [code of conduct](CODE_OF_CONDUCT.md). To report a vulnerability, follow [SECURITY.md](SECURITY.md).

## Acknowledgements

ROSM-2 builds on [ROS 2](https://docs.ros.org/en/jazzy/), [Gazebo](https://gazebosim.org), [RoboStack](https://robostack.github.io), [pixi](https://pixi.sh) and [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui). The fsm-demo and e2e-pilot examples follow labs from [robotica-PIA](https://github.com/Invimann/robotica-PIA). The e2e-pilot car and circuits come from [JdeRobot](https://github.com/JdeRobot).

## License

ROSM-2 is dual-licensed under the MIT license ([LICENSE-MIT](LICENSE-MIT)) or the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), at your option. Every crate manifest declares `license = "MIT OR Apache-2.0"`.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

Some example files carry their own licence. See the notes in each example's folder.
