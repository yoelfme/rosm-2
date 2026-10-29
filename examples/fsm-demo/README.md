# FSM demo lab in ROSM-2

ROSM-2 commit 24bc4e1 · 2026-10-21 · earlier report: [ROSM2 - FSM Demo Lab in ROSM-2](https://claude.ai/artifact/LmDSg3dzCkcEPbLe6G8wgf)

The TurtleBot3 obstacle-avoidance lab,
[robotica-PIA `fsm_demo`](https://github.com/Invimann/robotica-PIA/tree/main/fsm_demo)
at commit 9d5f4d9, run from the window: the lab's `sim.launch.py` is a launch
run, and ROSM-2 starts the Gazebo server, the Gazebo window, the robot spawn,
the ros_gz bridge and `robot_state_publisher` as one owned run. This folder was
run once on this machine at ROSM-2 commit 24bc4e1 on 2026-10-21. The earlier
report records the terminal setup of 2026-10-20 at commit 20d8393.

This folder holds no copy of the lab and no completed node. You clone the lab,
complete its four TODO blocks yourself, and run your own node.

## What this folder holds

| File | Purpose |
| --- | --- |
| `pixi.toml` | The workspace environment: RoboStack Jazzy, `ros_gz_sim`, `ros_gz_bridge`, `turtlebot3_gazebo`, `robot_state_publisher`, Fast DDS and colcon. The `platforms` line carries `macos = "14.0"`. |
| `pixi.lock` | The package versions of the validated run (2026-10-20). The install reads it, so every copy gets the same builds; delete it to solve again. |
| `runtime.json` | The runtime selection the window reads. Its prefix and lock point into this folder's own `.pixi` folder; `cwd` is the `ws` folder inside it. |
| `sim.launch.darwin.patch` | The macOS launch patch against `fsm_demo/launch/sim.launch.py` at 9d5f4d9. See section 3. |
| `img/` | Screenshots of the window at each step below. |

## 1. Before you start

- A Mac with Apple silicon and macOS 14 or later, and 3 GB of disk for the environment.
- pixi: `curl -fsSL https://pixi.sh/install.sh | sh`, then open a new shell so `~/.pixi/bin` is on the path.
- ROSM-2 built from this repository: `cargo build --locked -p rosm-runtime -p rosm-workbench -p rosm2`. The window is `target/debug/rosm2-app`.

## 2. Make the workspace

Copy this folder to the place the environment will live. This machine uses
`/Users/yoel/ros2-fsm-demo`, with the ROS workspace in its `ws` folder:

```sh
cp -R examples/fsm-demo ~/ros2-fsm-demo
```

`runtime.json` needs no edit: its paths are relative to the file, so they
point into your copy wherever it lives.

## 3. Clone the lab and apply the patch

```sh
git clone https://github.com/Invimann/robotica-PIA ~/robotica-PIA
git -C ~/robotica-PIA checkout 9d5f4d9
git -C ~/robotica-PIA apply ~/ros2-fsm-demo/sim.launch.darwin.patch
mkdir -p ~/ros2-fsm-demo/ws/src
cp -R ~/robotica-PIA/fsm_demo ~/ros2-fsm-demo/ws/src/fsm_demo
```

The patch changes three things in `_launch_setup`:

- On darwin, two `ExecuteProcess` actions replace the `gz_sim.launch.py` include: `gazebo` runs `gz sim -s -r <world>` and `gazebo_gui` runs `gz sim -g`, each with on-exit shutdown. `gz sim` on macOS refuses the server and the GUI in one process, and the include runs its command through a shell, which ROSM-2 refuses.
- Both Gazebo processes get `OGRE2_RESOURCE_PATH`, because the environment's activation script sets it in a pixi shell and ROSM-2 does not run activation scripts; without it the server stops with a segmentation fault when the robot's lidar loads the renderer.
- The spawn node starts last with no `TimerAction`, because ROSM-2 refuses `TimerAction`; `ros_gz_sim create` waits for the Gazebo server itself.

Only `fsm_demo` enters the workspace. The repository's other package,
`end2end_control`, needs packages the manifest does not provide and would block
the build.

Complete the four TODO blocks in `~/ros2-fsm-demo/ws/src/fsm_demo/fsm_demo/fsm_demo_node.py`
as the lab asks. The lab's own README describes the three states.

## 4. Open the workspace in ROSM-2, install and build

Start `target/debug/rosm2-app`, click "Open workspace…" and choose
`~/ros2-fsm-demo/ws`, then "Select runtime…" and choose
`~/ros2-fsm-demo/runtime.json`. The environment is not solved yet, so the
runtime line reads `/Users/yoel/ros2-fsm-demo/.pixi/envs/default · Not installed yet`
and the Install packages button is enabled.

Press "Install packages". No terminal step is needed. The status reads
"Installing packages…", the Run output tab shows the pixi output, and the
status ends in `install exited 0`. The install takes the versions from
`pixi.lock` and downloads about 3 GB; it takes a few minutes. After the install the window prepares the workspace by
itself, and the Packages view shows:

- the runtime line `/Users/yoel/ros2-fsm-demo/.pixi/envs/default · pixi.lock` and the Install packages button;
- the package `fsm_demo` at `ws/src/fsm_demo` with the line `Warning: test or doc dependency python3-pytest is not in the environment`. It is a `test_depend`; the build does not need it;
- two entry points, `fsm_demo_node · console script` and `sim.launch.py · launch file`.

Press "Install packages" again whenever you edit `pixi.toml`.

Click "Build workspace". The status reads `build exited 0`.

## 5. Run the lab from the window

1. Click `sim.launch.py · launch file`. The panel lists the one launch argument, `world · default obstacles`. Leave the arguments field empty for the obstacles world, or type `world:=empty` or `world:=corridor` (Fig. 1).
2. Click "Start program". The status reads `Owned program active`, and the Run output tab shows one merged stream with a `[name]` prefix on each line: `[robot_state_publisher-1]`, `[parameter_bridge-2]`, `[gazebo-3]`, `[gazebo_gui-4]` and `[create-5]`. Two `Unable to load Ogre Plugin` lines from each Gazebo process are normal; the next plugin path loads.
3. The Gazebo window opens on the obstacles world (Fig. 3). `[create-5]` prints `Requesting list of world names.` until the server answers, then `Entity creation successful.`, and the spawn process exits 0. The run stays live, because the other four processes are live.
4. Graph view: click "Refresh graph". `/robot_state_publisher` reads `owned by the launch run · robot_state_publisher-1` and `/ros_gz_bridge` reads `owned by the launch run · parameter_bridge-2`. The spawn node has already exited, so it is not in the graph. Click a node to see the same ownership line in the inspector (Fig. 2).
5. Click "Stop owned run". Every process of the run stops at once; on this machine all five had exited within two seconds, each with return code 0, and the status reads `launch stopped`. Closing the Gazebo window has the same effect, because `gazebo_gui` has on-exit shutdown.
6. Runs view: the record reads `launch-<id> · launch · stopped`. Click it for the arguments and the record (Fig. 4).

One owned run is active at a time, so `fsm_demo_node` cannot start from the
window while the launch run is live. To drive the robot with your node, add it
to the launch file as one more `Node`.

## 6. Open simulation

Not in this folder yet. The simulation configuration v2 of spec
[#181](https://github.com/yoelfme/rosm-2/issues/181), with relative paths,
the bridge mappings inside and your node started from Packages beside the
open world with `use_sim_time` pre-filled, arrives for this example with
[#186](https://github.com/yoelfme/rosm-2/issues/186), under the umbrella
[#180](https://github.com/yoelfme/rosm-2/issues/180). Until then the lab runs
as the launch run of section 5.

![Packages view: the sim.launch.py launch file selected, its world argument listed and the arguments field empty](img/01-launch-selected.jpg)

Fig. 1 — The launch file selected, before Start.

![Graph view during the launch run: /robot_state_publisher and /ros_gz_bridge owned by the launch run with their process names, the inspector repeating the ownership, and the merged run output with process prefixes](img/02-graph-owned.jpg)

Fig. 2 — Nodes attributed to the live launch run, and the merged output.

![The Gazebo window started by the launch run: the obstacles world with five boxes and turtlebot3_burger in the entity tree](img/03-gazebo.jpg)

Fig. 3 — The Gazebo window, started as the run's `gazebo_gui` process.

![Runs view after Stop: the launch record reads launch · stopped, above an earlier launch record that exited -11 before the OGRE2_RESOURCE_PATH line was in the patch](img/04-runs-stopped.jpg)

Fig. 4 — The Runs row of the stopped launch run. The row below it is the
first attempt on this machine, before the patch set `OGRE2_RESOURCE_PATH`.
