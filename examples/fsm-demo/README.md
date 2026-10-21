# FSM demo lab in ROSM-2

ROSM-2 commit 4d884bb · 2026-10-20 · report: [ROSM2 - FSM Demo Lab in ROSM-2](https://claude.ai/artifact/LmDSg3dzCkcEPbLe6G8wgf)

The TurtleBot3 obstacle-avoidance lab,
[robotica-PIA `fsm_demo`](https://github.com/Invimann/robotica-PIA/tree/main/fsm_demo)
at commit 9d5f4d9: Gazebo Harmonic, the ros_gz bridge and the robot run from a
terminal in the workspace environment; the FSM node runs as a ROSM-2 owned run.
The report records the run of 2026-10-20 at commit 20d8393, when the lab's
published `package.xml` could not build in ROSM-2 and the package was trimmed by
hand. This folder repeats the setup at 4d884bb, where the workspace environment
provides the Gazebo packages and a `test_depend` warns instead of blocking, so
the lab builds unchanged.

This folder holds no copy of the lab and no completed node. You clone the lab,
complete its four TODO blocks yourself, and run your own node.

## What this folder holds

| File | Purpose |
| --- | --- |
| `pixi.toml` | The workspace environment: RoboStack Jazzy, `ros_gz_sim`, `ros_gz_bridge`, `turtlebot3_gazebo`, `robot_state_publisher`, Fast DDS and colcon. The `platforms` line carries `macos = "14.0"`. |
| `runtime.json` | The runtime selection the window reads. Its prefix and lock point into this folder's own `.pixi` folder. |
| `sim.launch.darwin.patch` | The macOS launch patch against `fsm_demo/launch/sim.launch.py` at 9d5f4d9: on darwin the launch starts the Gazebo server only (`gz_args` `-s -r`), because `gz sim` on macOS refuses the server and the GUI in one process. |
| `img/` | Screenshot of the window after the setup. |

## 1. Before you start

- A Mac with Apple silicon and macOS 14 or later, and 3 GB of disk for the environment.
- pixi: `curl -fsSL https://pixi.sh/install.sh | sh`, then open a new shell so `~/.pixi/bin` is on the path.
- ROSM-2 built from this repository: `cargo build --locked -p rosm-runtime -p rosm-workbench -p rosm2`. The window is `target/debug/rosm2-app`.

## 2. Make the workspace

Copy this folder to the place the workspace will live. This machine uses
`/Users/yoel/fsm-demo-ws`:

```sh
cp -R examples/fsm-demo ~/fsm-demo-ws
```

Open `~/fsm-demo-ws/runtime.json` and edit the two lines that name the
environment, so they point into your copy:

```json
"runtime_prefix": "/Users/yoel/fsm-demo-ws/.pixi/envs/default",
"runtime_lock": "/Users/yoel/fsm-demo-ws/pixi.lock",
```

`cwd` carries the same folder; set it to your copy too.

## 3. Clone the lab and apply the patch

```sh
git clone https://github.com/Invimann/robotica-PIA ~/robotica-PIA
git -C ~/robotica-PIA checkout 9d5f4d9
git -C ~/robotica-PIA apply ~/fsm-demo-ws/sim.launch.darwin.patch
mkdir -p ~/fsm-demo-ws/src
cp -R ~/robotica-PIA/fsm_demo ~/fsm-demo-ws/src/fsm_demo
```

Only `fsm_demo` enters the workspace. The repository's other package,
`end2end_control`, needs packages the manifest does not provide and would block
the build.

Complete the four TODO blocks in `~/fsm-demo-ws/src/fsm_demo/fsm_demo/fsm_demo_node.py`
as the lab asks. The lab's own README describes the three states.

## 4. Solve the environment once in a terminal

```sh
cd ~/fsm-demo-ws && pixi install
```

The first solve downloads about 3 GB and takes a few minutes; later solves come
from the pixi cache in seconds. The window cannot run this first solve: it
prepares the runtime from the prefix the selection names, and until that prefix
exists the Install packages button answers `Select a valid runtime before
installing`. After this, "Install packages" in the window re-solves whenever you
edit `pixi.toml`.

## 5. Open the workspace in ROSM-2 and build

Start `target/debug/rosm2-app`, click "Open workspace…" and choose
`~/fsm-demo-ws`, then "Select runtime…" and choose its `runtime.json`. The
Packages view (Fig. 1) shows:

- the runtime line `/Users/yoel/fsm-demo-ws/.pixi/envs/default · pixi.lock` and the Install packages button;
- the package `fsm_demo` at `src/fsm_demo` with the line `Warning: test or doc dependency python3-pytest is not in the environment`. It is a `test_depend`; the build does not need it and is not refused. The three `ament_*` test dependencies are in the environment, so they show no line;
- two entry points, `fsm_demo_node · console script` and `sim.launch.py · launch file`.

Click "Build workspace". The status reads `build finished: Some(0)` with the
lab's `package.xml` unchanged.

![Packages view of fsm-demo-ws: the runtime line, the Install packages button, the fsm_demo package with the python3-pytest warning line and its two entry points](img/01-packages.jpg)

Fig. 1 — The lab in the window, before the build.

## 6. Run the lab

1. Terminal A: `cd ~/fsm-demo-ws && pixi shell`, then source the install space of the build record, `source .rosm/runs/build-<id>/install/setup.zsh` where `build-<id>` is the build row of the Runs view, then `ros2 launch fsm_demo sim.launch.py`. Wait for "Entity creation successful". On macOS this starts the Gazebo server, the bridge, the robot and `robot_state_publisher`, and no window.
2. Terminal B: `cd ~/fsm-demo-ws && pixi shell`, then `gz sim -g`. The Gazebo window opens on the obstacles world.
3. Window: click `fsm_demo_node · console script`, type `--ros-args -p use_sim_time:=true` in the arguments field, click "Start program". The run output shows your node's FSM transitions and the robot moves in Gazebo.
4. Window: "Connect graph", "Refresh graph", click `/cmd_vel` for the Twist preview. Nodes · 5, Topics · 10.
5. Terminal tab: `rosm2 topic hz /scan` and `rosm2 topic echo /odom --once`.
6. "Stop owned run", then Ctrl-C in Terminal A.

The report records what each step showed on 2026-10-20, the lab's node bug on
exit, and the `/scan` preview that stopped the observer at that commit.
