# Turtlesim in ROSM-2

ROSM-2 commit 4d884bb · 2026-10-20 · report: [ROSM2 - Turtlesim Validation Run](https://claude.ai/artifact/8Ei3PkUXaSnJbaJsbGXzRD)

The Jazzy turtlesim tutorial, with the turtle driven by a ROSM-2 owned run. The
report records the tutorial run of 2026-10-20 at commit 20d8393 against the
repository's pinned runtime. This folder repeats its setup at 4d884bb with a
workspace environment: the workspace declares `turtlesim` itself in `pixi.toml`,
and the window installs, builds and runs against that environment.

## What this folder holds

| File | Purpose |
| --- | --- |
| `pixi.toml` | The workspace environment: RoboStack Jazzy, `turtlesim`, `rqt`, Fast DDS and colcon. The `platforms` line carries `macos = "14.0"`, which `ros-jazzy-rqt` needs; without it pixi refuses the solve. |
| `runtime.json` | The runtime selection the window reads. Its prefix and lock point into this folder's own `.pixi` folder. |
| `turtle_workbench/` | The driver package from the owner's guide: one console script, `drive`, with the parameters `turtle`, `linear` and `angular`. |
| `img/` | Screenshots of the window at each step below. |

## 1. Before you start

- A Mac with Apple silicon and macOS 14 or later.
- pixi: `curl -fsSL https://pixi.sh/install.sh | sh`, then open a new shell so `~/.pixi/bin` is on the path. The window finds pixi on the login path; the Install packages button reads `Install packages · pixi not found on the path` until it does.
- ROSM-2 built from this repository: `cargo build --locked -p rosm-runtime -p rosm-workbench -p rosm2`. The window is `target/debug/rosm2-app`.

## 2. Make the workspace

Copy this folder to the place the workspace will live. This machine uses
`/Users/yoel/turtle_ws`:

```sh
cp -R examples/turtlesim ~/turtle_ws
```

Open `~/turtle_ws/runtime.json` and edit the two lines that name the
environment, so they point into your copy:

```json
"runtime_prefix": "/Users/yoel/turtle_ws/.pixi/envs/default",
"runtime_lock": "/Users/yoel/turtle_ws/pixi.lock",
```

`cwd` carries the same folder; set it to your copy too. Nothing else in the
file changes: domain 173, localhost discovery, no overlays.

## 3. Solve the environment once in a terminal

```sh
cd ~/turtle_ws && pixi install
```

The first solve downloads the RoboStack packages (2.3 GB on disk) and takes a
few minutes; later solves come from the pixi cache in seconds. This first solve
runs in a terminal, not in the window: the window prepares the runtime from the
prefix the selection names, and until that prefix exists the Packages view lists
every dependency of `turtle_workbench` as missing (Fig. 1) and the Install
packages button answers `Select a valid runtime before installing`.

![Packages view before the first solve: the runtime line, the Install packages button and three Missing dependency lines under turtle_workbench](img/01-before-install.jpg)

Fig. 1 — Before the solve. Each missing line names the ROS key, the RoboStack
package that provides it and the manifest to add it to.

## 4. Open the workspace in ROSM-2

Start `target/debug/rosm2-app`, click "Open workspace…" and choose
`~/turtle_ws`, then "Select runtime…" and choose its `runtime.json`. The banner
reads "Runtime changed; connect graph explicitly". The Packages view shows:

- the runtime line `/Users/yoel/turtle_ws/.pixi/envs/default · pixi.lock`, the workspace environment told from the pinned runtime by its path;
- the Install packages button, present because `pixi.toml` sits beside the selected `runtime.json`;
- the package `turtle_workbench` with its one entry point, `drive · console script`, and no missing dependency line.

A startup file does the same without the dialogs:
`target/debug/rosm2-app startup.json` with
`{"workspace": "/Users/yoel/turtle_ws", "selection": "/Users/yoel/turtle_ws/runtime.json"}`.

## 5. Install packages from the window

Click "Install packages". The status reads "Installing packages…", the Run
output tab shows the pixi output, and the status ends in `install finished:
Some(0)` (Fig. 2). The Runs view gains a row `install-… · exited Some(0)`
(Fig. 3); its folder under `.rosm/runs` holds `stdout.log`, `stderr.log` and
`command.json` with the manifest path. Use this button whenever you edit
`pixi.toml`, for example to add a package a Missing dependency line names.

![Packages view after Install packages: status install finished: Some(0), the Install packages button focused, the drive console script row and the pixi line in the run output](img/02-install-finished.jpg)

Fig. 2 — The install from the window.

![Runs view with the rows install-… exited Some(0), console-… and build-…](img/03-runs-install-record.jpg)

Fig. 3 — The install record beside the build and console records.

## 6. Build

Click "Build workspace". colcon runs from the workspace environment
(`colcon-common-extensions` is in `pixi.toml`) and the status reads
`build finished: Some(0)` (Fig. 4). The `drive` row now points at the installed
script under the build record.

![Packages view after the build: status build finished: Some(0), the runtime line, the Install packages button and the drive console script row](img/04-built.jpg)

Fig. 4 — Built against the workspace environment.

## 7. Run the tutorial

1. Terminal A: `cd ~/turtle_ws && pixi shell`, then `ros2 run turtlesim turtlesim_node`. Wait for "Spawning turtle [turtle1]". The TurtleSim window opens.
2. Window: "Connect graph", then "Refresh graph". Nodes · 2 (turtlesim and the observer), Topics · 7.
3. Window: click `drive · console script`, then "Start program". The run output reads `[INFO] [turtle_driver]: driving turtle1` and the turtle drives in a circle.
4. Window: select `/turtle_driver` in the Graph view, "List parameters", set `linear` to `0.0` and `angular` to `2.0`; the turtle spins in place.
5. Terminal tab: `rosm2 service list` lists `/spawn`, `/turtle1/set_pen` and the others. Then `cd ~/turtle_ws && pixi shell` in the tab and:
   `ros2 service call /spawn turtlesim/srv/Spawn "{x: 2.0, y: 2.0, theta: 0.0, name: turtle2}"` and
   `ros2 service call /turtle1/set_pen turtlesim/srv/SetPen "{r: 255, g: 0, b: 0, width: 5, 'off': 0}"`.
   The key `off` must be quoted; bare `off` is YAML for `false`.
6. Window: set the parameter `turtle` to `turtle2`; the run output reads `driving turtle2` and `/turtle2/cmd_vel` gains the publisher `turtle_driver`.
7. Window: "Stop owned run". The status reads `run finished: Some(0)` and the Runs row reads `run-… · stopped`. Ctrl-C in Terminal A ends turtlesim.

The report has the counts and labels of every step, the two guide commands that
fail as written, and the findings about the window.
