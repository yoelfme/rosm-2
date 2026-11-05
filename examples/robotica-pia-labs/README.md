# robotica-PIA labs in ROSM-2

ROSM-2 commit `c74db09` or later · validated `2026-11-04` · report: [Labs validation](https://claude.ai/artifact/GZoKzBsFFFz2ZyFVVcN8tT)

This kit runs the two robotica-PIA labs at commit 9d5f4d9 on ROSM-2's own
simulation, on a Mac, with no Docker:

- [`fsm_demo`](https://github.com/Invimann/robotica-PIA/tree/main/fsm_demo): the TurtleBot3 FSM obstacle avoidance.
- [`end2end_control`](https://github.com/Invimann/robotica-PIA/tree/main/end2end_control): the F1 car driven by a CNN from the camera.

The deliverable of each lab is a bag recorded with `rosm2 bag record` and a
screen recording of the window. The kit holds no lab solution. You write the
TODO blocks and train the model.

## What this folder holds

| File | Purpose |
| --- | --- |
| `rosm/pixi.toml`, `rosm/pixi.lock` | One environment for both labs: RoboStack Jazzy, `ros_gz_sim`, `ros_gz_bridge`, `ros_gz_image`, TurtleBot3, `image_transport` with the compressed plugin, `rosbag2`, `onnxruntime`, `numpy`, `pillow`, `pyyaml`, `pytest` and colcon. Domain 175. |
| `rosm/runtime.json` | The runtime selection. Its `cwd` is `..`, the worktree root. |
| `rosm/COLCON_IGNORE` | colcon and ROSM-2 skip the `rosm/` folder. |
| `rosm/fsm/empty.json`, `obstacles.json`, `corridor.json` | One simulation per fsm_demo world. They read the lab's own worlds from `fsm_demo/worlds/`. The `/scan` bridge mapping is `reliable`, so the lab's subscription with depth 10 receives the scan. |
| `rosm/fsm/turtlebot3_burger.urdf` | The Burger description for `robot_state_publisher`. |
| `rosm/e2e/simple_circuit.json`, `montmelo_line.json`, `montreal_line.json`, `nurburgring_line.json` | One simulation per circuit. They read the car and the circuits from the Build of `f1_assets`. |

## The layout in your worktree

The worktree root is the ROSM-2 workspace. Add `rosm/` and `f1_assets/`
beside the two labs:

```
<labs worktree>/
├── fsm_demo/            the lab; you edit fsm_demo/fsm_demo_node.py
├── end2end_control/     the lab; you edit end2end_control/e2e_node.py
├── f1_assets/           copied from ROSM-2; downloads the car and the circuits at Build
└── rosm/                copied from this folder
```

Do not use symbolic links for `rosm/` or `f1_assets/`. ROSM-2 does not follow
links when it looks for packages.

## Before you start

- A Mac with Apple silicon and macOS 14 or later. About 4 GB of disk for the environment.
- The Apple command-line tools: `xcode-select --install`.
- pixi: `curl -fsSL https://pixi.sh/install.sh | sh`. Open a new shell so that `~/.pixi/bin` is on the path.
- ROSM-2 at `c74db09` or later, built from its repository:
  `cargo build --locked --workspace`, then `python3 scripts/build-natives.py`.
  If `build-natives.py` stops with `CMake Error: The source ... does not match the source ... used to generate cache` (#309), build with an empty target folder:
  `CARGO_TARGET_DIR=target/labs cargo build --locked --workspace` and
  `CARGO_TARGET_DIR=target/labs python3 scripts/build-natives.py`. Then use `target/labs/debug/rosm2`.
- Network access for the install and for the first Build.

This README writes `ROSM2=/path/to/rosm-2` for the ROSM-2 repository and
`rosm2` for `$ROSM2/target/debug/rosm2`.

## 1. Set up the worktree (one time)

From the worktree root:

```sh
cp -R $ROSM2/examples/robotica-pia-labs/rosm ./rosm
rsync -a --exclude .download $ROSM2/examples/e2e-pilot/ws/src/f1_assets/ ./f1_assets/
cat >> .gitignore <<'EOF'
# ROSM-2 run records, build and install spaces
.rosm/
# rosm2 bag record -o <name>_bag writes the bag at the worktree root
*_bag/
EOF
```

- pixi ignores `rosm/.pixi/` by itself. `f1_assets/.gitignore` ignores the downloads.
- Do not move the worktree after the install. pixi stamps the path into the environment.
- `f1_assets` downloads the GPL-3.0 car and circuits at Build. Do not commit `f1_assets/.download/` or `.rosm/`.

## 2. Open, install and build

```sh
rosm2 --selection rosm/runtime.json open .
```

1. The sidebar lists `end2end_control`, `f1_assets` and `fsm_demo`. Under "Environment", the row has the note `Not installed yet`.
2. Click "Install packages". It takes the versions from `rosm/pixi.lock`, then shows "Loading native libraries…" for up to one minute on a new copy.
3. Click "Build". The first Build downloads the car and the circuits. All three packages read `ok`.
4. The sidebar keeps 7 warnings. Five are `Warning: exec, test or doc dependency <key> is not in the environment` for `custom_robots`, `python3-numpy`, `python3-onnxruntime-gpu-pip`, `python3-pil` and `python3-yaml`. They are normal: the environment provides numpy, pillow, pyyaml and onnxruntime, and `f1_assets` replaces `custom_robots`. Do not edit `package.xml`.

After the window selects the runtime once, `rosm2` finds it from any folder in
the worktree, so `--selection` is optional from then on. Check with
`rosm2 version`: it prints `selection .../rosm/runtime.json (settings)`.

Click "Build" again after each edit of a lab file.

## 3. Lab 1: fsm_demo

1. Complete STEP 0 to STEP 4 in `fsm_demo/fsm_demo/fsm_demo_node.py`, as the lab README says. Click "Build".
2. In the "Simulation" group, click "Open simulation…". Choose `rosm/fsm/obstacles.json`. The Scene view shows the Burger at the origin and five boxes.
3. In the Packages view, click `fsm_demo_node` in the Programs column. Set "Arguments for fsm_demo_node" to `--ros-args -p use_sim_time:=true`. Click "Start program".
4. Run output shows `FSM transition: FORWARD → BACK`, `BACK → LEFT` and `LEFT → FORWARD`. The robot drives and turns at the boxes.
5. Record the bag (section 5) with `/scan /cmd_vel /odom`.
6. Click "Stop owned run". The lab's `main()` prints a traceback that ends in `publisher's context is invalid`. It comes from the lab's own shutdown code and does no harm.
7. Repeat with `rosm/fsm/empty.json` and `rosm/fsm/corridor.json`: click "Open simulation…" again and choose the other file.

Lab debug commands, in the ROSM-2 form:

```sh
rosm2 topic echo /cmd_vel
rosm2 topic echo /scan --once
rosm2 topic echo /odom --once
```

## 4. Lab 2: end2end_control

1. Train your CNN on the lab dataset and export it to ONNX. Complete `image_callback` in `end2end_control/end2end_control/e2e_node.py`. Click "Build".
2. Click "Open simulation…". Choose `rosm/e2e/simple_circuit.json`. The car spawns on the start line.
3. Click `e2e_node` in the Programs column. Set "Arguments for e2e_node" to
   `--ros-args -p use_sim_time:=true -p model_path:=/absolute/path/to/model.onnx`. Click "Start program".
4. Run output shows `Specified provider 'CUDAExecutionProvider' is not in available provider names`, then `Loaded ... with providers: ['CPUExecutionProvider']`. The Mac has no CUDA. The CPU is fast enough for 20 Hz.
5. Record the bag (section 5) with the compressed camera topic.
6. Repeat with `montmelo_line.json`, `montreal_line.json` and `nurburgring_line.json`. The lab asks for all four circuits.

Notes for your code:

- In `e2e_node.py`, `from sensor_msgs.msg import Image` comes after `from PIL import Image`, so `Image` is the ROS message class. Import PIL under another name if you use it, for example `from PIL import Image as PILImage`.
- The camera is 640×480 `rgb8` at 20 Hz on `/f1/camera/image_raw`. In the Graph view, click that topic: the Inspector shows the live camera.

## 5. Record the bag with `rosm2 bag`

Start the bag after "Start program", from a terminal or from the window's
Terminal tab:

```sh
# fsm_demo, one bag per world
rosm2 bag record -o fsm_obstacles_bag /scan /cmd_vel /odom

# end2end_control, one bag per circuit
rosm2 bag record -o e2e_simple_circuit_bag /f1/camera/image_raw/compressed /f1/cmd_vel /f1/odom
```

Press Ctrl-C to stop the recording. Then check it:

```sh
rosm2 bag info fsm_obstacles_bag
```

- `rosm2 bag` runs in the worktree root, so the bag folder is at the root from any folder. It is an MCAP bag with a `metadata.yaml`.
- Every topic must show a message count above 0.
- Record `/f1/camera/image_raw/compressed`, not `/f1/camera/image_raw`. The raw camera is about 17.5 MiB/s, which is about 1 GiB per minute. The compressed topic is about 0.26 MiB/s.
- Run one recorder at a time. Two recorders at once, one on the raw camera, stopped the bridge in the validation run (#311).
- The window also records a bag by itself: `/scan` and `/cmd_vel` for fsm_demo, the compressed camera, `/f1/cmd_vel` and `/f1/odom` for end2end_control. It is under `.rosm/runs/simulation-*/coordinator/bag-g1`. Use `rosm2 bag record` for the deliverable.

Reference results from the validation run:

| Bag | Duration | Messages | Size |
| --- | --- | --- | --- |
| fsm_demo, obstacles | 57.1 s | `/cmd_vel` 557, `/odom` 2783, `/scan` 283 | 2.9 MiB |
| end2end_control, simple_circuit | 56.8 s | compressed images 1114, `/f1/cmd_vel` 1114, `/f1/odom` 2789 | 14.6 MiB |

## 6. Record the video

Use the macOS screen recording: press Cmd-Shift-5, choose "Record Selected
Portion" over the ROSM-2 window, and click "Record". Show the Scene view with
the robot or the car, Run output with your node's log, and the terminal with
`rosm2 bag record`. Stop it from the menu bar.

## Known limits

- #314: in the validation run, the Scene view did not draw the F1 car and the circuits in this layout. It reported `1 not rendered as reported: visual: mesh …`. The simulation ran normally. A fix is in progress. Until then, show the car through the Inspector's live camera.
- #312: the sidebar does not scroll. With many notes, the last rows are out of view.
- #313: long text in the "Arguments for …" field draws past the field's edge. The value is still correct.
- The labs' own `ros2 launch` files are not used. ROSM-2 starts the simulation, the bridge and `robot_state_publisher` from the `rosm/` configurations.
