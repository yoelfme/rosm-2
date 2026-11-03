# FSM demo lab in ROSM-2

ROSM-2 commit `7738579` · `2026-11-02` · report: [FSM demo validation](https://claude.ai/artifact/XzvXuJDtQi5bbjDC2FySkY)

The TurtleBot3 obstacle-avoidance lab,
[robotica-PIA `fsm_demo`](https://github.com/Invimann/robotica-PIA/tree/main/fsm_demo)
at commit 9d5f4d9, runs on ROSM-2's own simulation: the window opens the lab's
world, bridges the lab's topics and starts the complete node `tb3_avoidance_node`
beside it. The lab's own `sim.launch.py`, with the Gazebo window, stays available
as a launch run in the section
[Running the lab's own launch instead](#running-the-labs-own-launch-instead).

## What this folder holds

| File | Purpose |
| --- | --- |
| `pixi.toml` | The workspace environment: RoboStack Jazzy, `ros_gz_sim`, `ros_gz_bridge`, `turtlebot3_gazebo`, `turtlebot3_description`, `robot_state_publisher`, `rosbag2`, `pytest`, Fast DDS and colcon. The `platforms` line carries `macos = "14.0"`. |
| `pixi.lock` | The package versions of the validated run. The install reads it, so every copy gets the same builds. Delete it to solve again. |
| `runtime.json` | The runtime selection the window reads. Its prefix and lock point into this folder's own `.pixi` folder. Its paths are relative to the file, so no path is edited. |
| `ws/src/tb3_avoidance/` | The complete node, `tb3_avoidance_node`: FORWARD, BACK and LEFT with the lab's constants, the forward sector of ±30° and one log line per transition. Its [README](ws/src/tb3_avoidance/README.md) names its two differences from the lab. |
| `sim/empty.json`, `sim/obstacles.json`, `sim/corridor.json` | One simulation configuration per lab world: the world, the Burger at the origin, `robot_state_publisher` as a helper, the seven bridge mappings and the two recorded topics. See [sim/README.md](sim/README.md). |
| `sim/worlds/` | The lab's three SDF worlds, byte-exact copies, with their licence in `NOTICE.md`. |
| `sim/turtlebot3_burger.urdf` | The Burger description, expanded once from the pinned `turtlebot3_description` package. |
| `sim.launch.darwin.patch` | The macOS launch patch against `fsm_demo/launch/sim.launch.py` at 9d5f4d9, for the launch-run section. |
| `img/` | Screenshots of the window at each step. The `launch-` figures belong to the launch-run section. |

## Before you start

- A Mac with Apple silicon and macOS 14 or later, and 3 GB of disk for the environment.
- The Apple command-line tools: `xcode-select --install`. The native workers are C++ and need the Apple compiler.
- pixi: `curl -fsSL https://pixi.sh/install.sh | sh`. Open a new shell so that `~/.pixi/bin` is on the path.
- ROSM-2 built from this repository: `cargo build --locked --workspace`. The window is `target/debug/rosm2-app` and the command line is `target/debug/rosm2`.
- The three native workers: `python3 scripts/build-natives.py`, from the repository root. The script installs the repository's Harmonic prefix with pixi when it is absent, builds `scene-native`, `harmonic-native` and `bridge-native` and copies them beside the window. `rosm2 open` finds them there, so you write no startup file.

## Run the lab from the window

Every step names the control as the window labels it. The figures are from the
validation run of 2026-11-02 at ROSM-2 7738579, in a fresh copy of this folder
at `~/fsm-demo-validation-2026-11-02`. This README writes `~/ros2-fsm-demo`.

### 1. Copy the folder

Copy this folder to the place the environment will live. This machine uses
`/Users/yoel/ros2-fsm-demo`:

```sh
cp -R examples/fsm-demo ~/ros2-fsm-demo
```

Do not move the copy after the install. pixi stamps the manifest path into the
environment.

### 2. Open the workspace

From the repository root:

```sh
target/debug/rosm2 open ~/ros2-fsm-demo/ws
```

The window opens on the `ws` folder, in the Graph view. The sidebar lists
`tb3_avoidance` and its program `tb3_avoidance_node`. No runtime is selected
yet, and the banner reads `Workspace changed; connect graph explicitly`.

![The window after rosm2 open: the sidebar lists tb3_avoidance and reads No runtime selected](img/01-open-workspace.jpg)

Fig. 1 — The workspace open, no runtime selected.

### 3. Select the runtime

In the sidebar, under "Environment", click the runtime row. It reads `No runtime
selected`. The file picker "Select runtime JSON" opens. Choose
`~/ros2-fsm-demo/runtime.json`.

The environment is not installed yet. The sidebar row reads `pixi default` with
`4 issues`: the note `Not installed yet`, and one `Missing dependency` note
each for geometry_msgs, rclpy and sensor_msgs. The "Install packages" row is
under the notes. The banner can read `No such file or directory (os error 2)`
until the install; it goes away after it.

To skip this click, pass the selection on the command line:
`target/debug/rosm2 --selection ~/ros2-fsm-demo/runtime.json open ~/ros2-fsm-demo/ws`.

![The sidebar Environment row with Not installed yet and the Install packages row, beside the Packages view](img/02-runtime-selected.jpg)

Fig. 2 — The runtime selected from the sidebar row.

### 4. Install packages

Press "Install packages", the row in the sidebar. No terminal step is needed.
The status reads `installing packages`, and the Workbench tab of Run output
shows the pixi output. It ends in `[pixi] ✔ The default environment has been
installed.` The install takes the versions from `pixi.lock` and downloads about
3 GB; with an empty pixi cache it takes a few minutes, with a full cache a few
seconds.

After the install the sidebar row reads `pixi default` with `Jazzy, pinned`,
and the notes are gone. The Runs view lists the record `install`, `exited 0`.
Press "Install packages" again whenever you edit `pixi.toml`.

![The sidebar after Install packages and the pixi output in the Workbench tab](img/03-install-packages.jpg)

Fig. 3 — The install done, the environment pinned.

### 5. Build

Click "Build". The status reads `building`, then `built 20 s ago`. In the
Packages view the Build column reads `ok, 20 s ago`, and the Runs view lists the
record `build`, `exited 0`.

![The launch bar and the Packages view after Build](img/04-build.jpg)

Fig. 4 — The build, ok.

### 6. Select the program

Open the Packages view. In the Programs column, click `tb3_avoidance_node`. The
launch bar shows the name. The menu "Select program…" in the launch bar offers
only "Choose a Python file…"; the console script is selected from the Packages
view.

![The Packages view with tb3_avoidance_node selected and its name in the launch bar](img/05-select-program.jpg)

Fig. 5 — The program selected.

### 7. Open the simulation

In the "Simulation" group, click "Open simulation…". The file picker "Select
simulation JSON" opens. Choose `~/ros2-fsm-demo/sim/obstacles.json`.

The world opens paused, with nothing started:

- The world state reads `opening obstacles`, then `paused`, with the time: `paused at 0.076 s, observed`.
- The Scene view shows the obstacles world with the Burger at the origin.
- Under the banner, the bulk line reads `/scan: 3 buffers × 4.0 KiB, 0 dropped, 0 leased`. The lidar scan goes through the bridge's bulk ring.
- The sidebar lists `/robot_state_publisher` and the bridge node as `owned`, and eleven topics.
- Click the program name in the launch bar. The field "Arguments for tb3_avoidance_node" reads `--ros-args -p use_sim_time:=true`. The window fills it once, so the node's timers follow the bridged `/clock`.

The first open after a fresh install can take more than 30 s and fail with
`Simulation failed to open` and `/clock never published`: the first start of
the Gazebo server loads its libraries from a cold disk. Click "Open
simulation…" again; the second open succeeds.

![The window after Open simulation: Scene view paused and the bulk line](img/06-open-simulation.jpg)

Fig. 6 — The obstacles world open and paused.

![The program menu with the pre-filled Arguments field](img/06b-arguments.jpg)

Fig. 6b — The pre-filled argument.

### 8. Start the program

Click "Start program". The window starts `tb3_avoidance_node` beside the world,
then resumes the world and starts the recording. This takes up to one minute.
The status reads `Owned run 1, generation 1, running` and the world state reads
`running`. Run output shows `tb3_avoidance_node ready, waiting for the first
/scan`.

![The window right after Start program](img/07-start-program.jpg)

Fig. 7 — The program live beside the running world.

### 9. Watch the robot

- Scene view: the Burger drives forward, stops at the first box, backs off and turns left.
- Run output: one line per transition, in the shape `FORWARD -> BACK (min 0.47 m)`. The value is the smallest forward range at the transition, under the lab's threshold of 0.50 m. Then `BACK -> LEFT`, then `LEFT -> FORWARD`.
- Graph view: click "All topics", then the `/scan` box. The Inspector reads `Publishing at 5 Hz` and the rate `5.0 Hz measured`, with `/tb3_avoidance_node` among the subscribers.

![Scene view with the Burger past a box, and the transition lines in Run output](img/08-scene-and-output.jpg)

Fig. 8 — The first transitions.

![Graph view with /scan selected at 5 Hz](img/09-graph-scan.jpg)

Fig. 9 — The bridged topics in the Graph.

"Pause world" freezes the robot and the simulation time; the node stays live.
"Resume world" continues.

### 10. Stop

Click "Stop owned run". The node publishes a zero twist and exits: Run output
shows `stopped: zero twist published`. The status reads `No owned run active`.
The world keeps running with its recording. Click "Close simulation" to close
it. The banner then reads `Simulation context stopped`.

![The window after Stop owned run, the world still running](img/10-stop-owned-run.jpg)

Fig. 10 — The program stopped, the world still live (corridor world).

### 11. The run records

Open the Runs view. The program's records and the simulation's records are
listed newest first, with the generation, the program, the start time and the
result, for example `5, 1, tb3_avoidance_node, stopped, historical`. The
simulation record folder sits under `ws/.rosm/runs/simulation-*/` and holds the
bag the simulation recorded in `coordinator/bag-g1`. Its `metadata.yaml` lists
`/scan` and `/cmd_vel`.

Optional terminal check, from `~/ros2-fsm-demo`:
`pixi run ros2 bag info ws/.rosm/runs/simulation-*/coordinator/bag-g1`.

![Runs view with the program records and the simulation records](img/11-runs-record.jpg)

Fig. 11 — The records of the run.

### 12. The other two worlds

Click "Open simulation…" again. Choose `sim/empty.json` or `sim/corridor.json`.
The lab's world table is repeated with the same program: no obstacle in `empty`,
a 6 m × 3 m arena in `corridor`. In `corridor` the node turns at the walls.

![Scene view of the corridor world with the program live](img/12-corridor.jpg)

Fig. 12 — The corridor world.

### 13. Reset the world

Click "Reset world…". The dialog reads `Reset this simulation run?`. It lists
`/rosbag2_recorder`, the simulation's own recorder, as an external node.
Confirm with "Reset world". With the program live, the window stops the
program first, then the recording, then resets the world. The world comes back
`reset, paused at 0.000 s`, generation 2, with the Burger at the origin, and
"Start program" is enabled again.

Known limit (#272): on this build, a second "Start program" in the same open
simulation starts the node, but the bridge stops after about 1.4 s with
`reliable native queue saturated: tf`, and the robot does not move. Until #272
is fixed, click "Close simulation" and "Open simulation…" to run the node
again.

![The reset dialog](img/13-reset-world.jpg)

Fig. 13 — Reset world… with the program live.

## Running the lab's own launch instead

The lab's `sim.launch.py` runs as a launch run from the same workspace: ROSM-2
starts the Gazebo server, the Gazebo window, the robot spawn, the ros_gz bridge
and `robot_state_publisher` as one owned run. This path was run on this machine
at ROSM-2 commit 24bc4e1 on 2026-10-21; the report of that run is listed under
[Earlier runs](#earlier-runs). Close any open simulation first: "Close
simulation" in the "Simulation" group. One owned run is active at a time, and
"Open simulation…" is refused while a launch run is live.

### Clone the lab and apply the patch

```sh
git clone https://github.com/Invimann/robotica-PIA ~/robotica-PIA
git -C ~/robotica-PIA checkout 9d5f4d9
git -C ~/robotica-PIA apply ~/ros2-fsm-demo/sim.launch.darwin.patch
cp -R ~/robotica-PIA/fsm_demo ~/ros2-fsm-demo/ws/src/fsm_demo
```

The patch changes three things in `_launch_setup`:

- On darwin, two `ExecuteProcess` actions replace the `gz_sim.launch.py` include: `gazebo` runs `gz sim -s -r <world>` and `gazebo_gui` runs `gz sim -g`, each with on-exit shutdown. `gz sim` on macOS refuses the server and the GUI in one process, and the include runs its command through a shell, which ROSM-2 refuses.
- Both Gazebo processes get `OGRE2_RESOURCE_PATH`, because the environment's activation script sets it in a pixi shell and ROSM-2 does not run activation scripts; without it the server stops with a segmentation fault when the robot's lidar loads the renderer.
- The spawn node starts last with no `TimerAction`, because ROSM-2 refuses `TimerAction`; `ros_gz_sim create` waits for the Gazebo server itself.

Only `fsm_demo` enters the workspace, beside `tb3_avoidance`. The repository's
other package, `end2end_control`, needs packages the manifest does not provide
and would block the build.

Click "Build". The Packages view then lists `fsm_demo` with two entry points,
`fsm_demo_node, console script` and `sim.launch.py, launch file`.

### Run the launch

1. In the Packages view, click `sim.launch.py` in the Launch files column. The row lists the one launch argument, `world, default obstacles`. Leave the Arguments field empty for the obstacles world, or type `world:=empty` or `world:=corridor` (Fig. L1).
2. Click "Start program". The status reads `Owned program active`, and Run output shows one merged stream with a `[name]` prefix on each line: `[robot_state_publisher-1]`, `[parameter_bridge-2]`, `[gazebo-3]`, `[gazebo_gui-4]` and `[create-5]`. Two `Unable to load Ogre Plugin` lines from each Gazebo process are normal; the next plugin path loads.
3. The Gazebo window opens on the obstacles world (Fig. L3). `[create-5]` prints `Requesting list of world names.` until the server answers, then `Entity creation successful.`, and the spawn process exits 0. The run stays live, because the other four processes are live.
4. Graph view: `/robot_state_publisher` reads `owned by the launch run, robot_state_publisher-1` and `/ros_gz_bridge` reads `owned by the launch run, parameter_bridge-2`. The spawn node has already exited, so it is not in the graph. Click a node to see the same ownership line in the inspector (Fig. L2).
5. Click "Stop owned run". Every process of the run stops at once; on this machine all five had exited within two seconds, each with return code 0, and the status reads `launch stopped`. Closing the Gazebo window has the same effect, because `gazebo_gui` has on-exit shutdown.
6. Runs view: the record reads `launch-<id>, launch, stopped, <size>`. Click it for the arguments and the record (Fig. L4).

One owned run is active at a time, so `fsm_demo_node` cannot start from the
window while the launch run is live. To drive the robot with a node on this
path, add it to the launch file as one more `Node`. The native path above has
no such limit: the node is the owned run and the simulation is not.

![Packages view: the sim.launch.py launch file selected, its world argument listed and the arguments field empty](img/launch-01-launch-selected.jpg)

Fig. L1 — The launch file selected, before Start. The four `launch-` figures were captured at ROSM-2 24bc4e1.

![Graph view during the launch run: /robot_state_publisher and /ros_gz_bridge owned by the launch run with their process names, the inspector repeating the ownership, and the merged run output with process prefixes](img/launch-02-graph-owned.jpg)

Fig. L2 — Nodes attributed to the live launch run, and the merged output.

![The Gazebo window started by the launch run: the obstacles world with five boxes and turtlebot3_burger in the entity tree](img/launch-03-gazebo.jpg)

Fig. L3 — The Gazebo window, started as the run's `gazebo_gui` process.

![Runs view after Stop: the launch record reads launch · stopped, above an earlier launch record that exited -11 before the OGRE2_RESOURCE_PATH line was in the patch](img/launch-04-runs-stopped.jpg)

Fig. L4 — The Runs row of the stopped launch run. The row below it is the
first attempt on this machine, before the patch set `OGRE2_RESOURCE_PATH`.

## Your own lab clone

As a student you complete `fsm_demo/fsm_demo/fsm_demo_node.py` in your own
clone of robotica-PIA and run it against the same configuration. The
configurations under `sim/` are independent of the workspace, so you copy
nothing into your clone.

1. Copy your clone's `fsm_demo` package into the example copy's workspace: `cp -R ~/robotica-PIA/fsm_demo ~/ros2-fsm-demo/ws/src/fsm_demo`. Do not open the clone root as the workspace: `end2end_control` is discovered too, and its missing dependencies block the build.
2. Click "Build".
3. In the Packages view, click `fsm_demo_node` in the Programs column.
4. Click "Open simulation…" and choose `~/ros2-fsm-demo/sim/obstacles.json`. The Arguments field reads `--ros-args -p use_sim_time:=true`, the lab's own run line.
5. Click "Start program". Your transitions show in Run output as the lab's `FSM transition: FORWARD → BACK`.

Two facts your node must respect:

- Subscribe to `/scan` with `qos_profile_sensor_data` (from `rclpy.qos`). ROSM-2's bridge publishes the scan best effort. The lab's `create_subscription(LaserScan, '/scan', cb, 10)` is a reliable subscription: rclpy reports an incompatible QoS and the node never gets a scan.
- Run records stay under the workspace, in `ws/.rosm/runs/`. "Start program" refuses an install space outside the workspace folder.

Nothing of yours enters this repository: not your completed `fsm_demo_node.py`,
not your clone, not the folders the window writes (`.pixi/`, `ws/build/`,
`ws/install/`, `ws/log/`, `ws/.rosm/`). A worked example ships a complete
program of its own and never a coursework file.

## Tests

The workspace build runs no tests. The node's sector rule has one pytest; run
it from `~/ros2-fsm-demo`:

```sh
pixi run python -m pytest ws/src/tb3_avoidance
```

The example is documentation. Nothing in CI runs it. Its proofs are the
ignored native tests of the workbench crate and the validation run below.

## Earlier runs

- 2026-11-02, validation of this folder at 7738579 (#241): [FSM demo validation](https://claude.ai/artifact/XzvXuJDtQi5bbjDC2FySkY).
- 2026-10-21, the launch-run path at 24bc4e1: [ROSM2 - FSM Demo Lab in ROSM-2](https://claude.ai/artifact/LmDSg3dzCkcEPbLe6G8wgf). It also records the terminal setup of 2026-10-20 at 20d8393.
- #195, simulation configuration v2, the native proof on this Mac: [report](https://claude.ai/artifact/LKpAt9ZxUVUBdGVUvsnwwS).
- #203, world import, the native proof with the lab's `obstacles.sdf`: [report](https://claude.ai/artifact/8CfSiqY1gtZRDinAgqCC4f).
- #216, bulk bridge, the window proof with the lab's `/scan`: [report](https://claude.ai/artifact/MT3t4CTA4eYV8mzvX1p1rf).
