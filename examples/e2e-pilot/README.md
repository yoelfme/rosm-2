# E2E pilot in ROSM-2

ROSM-2 commit `dca5bb1` · `2026-11-03` · report: [E2E Pilot Four Laps](https://claude.ai/artifact/TH19TKHh29peotWDVcJRhU)

A JdeRobot F1 car drives four Gazebo Harmonic circuits on ROSM-2's own
simulation. Its only input is the camera image. The complete node `pilot_node`
runs each frame through a committed PilotNet ONNX model and publishes the
model's `[v, w]` on `/f1/cmd_vel`. The example follows the robotica-PIA
[`end2end_control`](https://github.com/Invimann/robotica-PIA/tree/9d5f4d961396a7a9a4d97e3020c067a27744421c/end2end_control)
lab at commit 9d5f4d9 (spec #205), but it is not the coursework: it ships a
complete program of its own.

The window laps were driven on 2026-11-03 from `feat/e2e-pilot-train` 9337d7d
merged with `main`, which then merged to `main` as `dca5bb1`. This folder holds
no screenshot: the screenshots show the GPL-3.0 car and circuits, so they stay
on the review pages listed under [Earlier runs](#earlier-runs).

## What this folder holds

| File | Purpose |
| --- | --- |
| `pixi.toml` | The workspace environment: RoboStack Jazzy, `ros_gz_sim`, `ros_gz_bridge`, `robot_state_publisher`, `xacro`, `image_transport` with the compressed plugin, `rosbag2`, `onnxruntime`, `onnx`, `numpy`, `py-opencv`, `pytest`, Fast DDS and colcon. Domain 174. A second environment, `train`, is for the optional retraining. |
| `pixi.lock` | The package versions of the validated run, for both environments. |
| `runtime.json` | The runtime selection the window reads. Its paths are relative to the file. |
| `simple_circuit.json`, `montmelo_line.json`, `montreal_line.json`, `nurburgring_line.json` | One simulation configuration per circuit: the world, the car at upstream's start pose, `robot_state_publisher` and an `image_transport` republisher as helpers, and the bridge mappings for the camera Image, `/f1/cmd_vel`, `/f1/odom` and `/clock`. Only `simple_circuit` sets `record_topics`. |
| `ws/src/e2e_pilot/` | The node `pilot_node` and the committed model `models/pilotnet.onnx`. Its [README](ws/src/e2e_pilot/README.md) gives the parameters, the model contract, the provenance and the laps. |
| `ws/src/f1_assets/` | The fetch package. At Build it downloads the car and the circuits, checks each file's SHA-256, applies `f1.patch` and installs them under `share/f1_assets`. |
| `train/` | The optional retraining: `train.py`, `record_sim.sh` and `record_sim.py`. |

## Before you start

- A Mac with Apple silicon and macOS 14 or later.
- The Apple command-line tools: `xcode-select --install`.
- pixi: `curl -fsSL https://pixi.sh/install.sh | sh`. Open a new shell so that `~/.pixi/bin` is on the path.
- ROSM-2 built from this repository and the three native workers, as in the [fsm-demo README](../fsm-demo/README.md#before-you-start): `cargo build --locked --workspace`, then `python3 scripts/build-natives.py`.
- Network access for the install and for the first Build.

## Run the example from the window

The [fsm-demo README](../fsm-demo/README.md#run-the-lab-from-the-window) shows
each window step with figures. The steps here are the same; only the files
differ. This README writes `~/ros2-e2e-pilot` for the copy.

### 1. Copy the folder and open the workspace

```sh
cp -R examples/e2e-pilot ~/ros2-e2e-pilot
target/debug/rosm2 --selection ~/ros2-e2e-pilot/runtime.json open ~/ros2-e2e-pilot/ws
```

Do not move the copy after the install. pixi stamps the manifest path into the
environment. The sidebar lists `e2e_pilot` and `f1_assets`.

### 2. Install packages

Until the install, the sidebar row has the note `Not installed yet`.
Press "Install packages", the row in the sidebar. No terminal step is needed.
The install takes the versions from `pixi.lock`.

### 3. Build

Click "Build". The first Build fetches the car and the four circuits: 49 files
from RoboticsInfrastructure `d6a17341986c03bda84ef12d7f12a852ad13fa3e` and
robotica-PIA `9d5f4d9`, listed in `ws/src/f1_assets/assets.txt`. The files go
to `ws/src/f1_assets/.download/`, which git ignores. A later Build reuses them
with no network.

- A wrong digest, an unreachable URL or a patch that does not apply stops the Build, and the message names the file or the URL.
- The window shows "1 package had stderr output" on every Build. It is CMake's unused-variable warning for `Python_EXECUTABLE`; the Build still exits 0.
- After each successful Build, the workbench points `ws/.rosm/install` at the latest install folder. The simulation configurations read the car and the worlds from there.

### 4. Open a simulation

In the "Simulation" group, click "Open simulation…" and choose
`~/ros2-e2e-pilot/simple_circuit.json`. The Scene view shows the circuit with
its red line and the car `f1` on the start line, at (53.5, -9.0, 0.1). The
other three circuits are in the same folder.

### 5. Start the program

In the Packages view, click `pilot_node` in the Programs column. The field
"Arguments for pilot_node" reads `--ros-args -p use_sim_time:=true`. Change
nothing. Click "Start program". Run output shows the providers onnxruntime
loaded, `['CPUExecutionProvider']`, and the car drives.

### 6. Watch the car

- Graph view: `/f1/camera/image_raw` at 20 Hz, `/f1/camera/image_raw/compressed` from the republisher, `/f1/cmd_vel` from `pilot_node` and `/f1/odom`.
- Click `/f1/camera/image_raw`: the Inspector shows the live camera, 640×480 `rgb8`, 20 Hz.
- On `simple_circuit` the lap takes about 96 s of simulation time.

### 7. Pause, Resume and Reset

These were checked on `simple_circuit` after a full lap:

- "Pause world" freezes the car and the simulation time. `pilot_node` stays live.
- "Resume world" continues.
- "Reset world…" returns `f1` to (53.5, -9.0, 0.1) and starts a new generation. The node publishes a zero Twist. "Start program" then drives the car again.

### 8. The recording

`simple_circuit.json` records `/f1/camera/image_raw/compressed`, `/f1/cmd_vel`
and `/f1/odom`. The bags show in the Recordings tab; the simulation run shows in
the Runs view. In the validation run, `ros2 bag info` of the bag `bag-g3` listed
3838 compressed images, 3816 Twists and 9593 odometry messages over 342 s.

The course's own command also works, from a console session of the window:

```sh
ros2 bag record -o lab02_bag --topics /f1/camera/image_raw/compressed /f1/cmd_vel
```

## The four circuits

One lap per circuit with the committed model, simulation time. Each window lap
started from "Start program" with only `--ros-args -p use_sim_time:=true`,
checked with `ps` on each run.

| Circuit | Window | Headless | Headless, 70 ms delay |
| --- | --- | --- | --- |
| `simple_circuit` (the default) | 95.74 s, 427 m | 95.64 s, 427 m | 96.18 s, 427 m |
| `montmelo_line` | 164.02 s, 737 m | 163.98 s, 737 m | 165.20 s, 739 m |
| `montreal_line` | 299.70 s, 1430 m | 299.40 s, 1430 m | 301.40 s, 1431 m |
| `nurburgring_line` | 122.82 s, 554 m | 122.58 s, 553 m | 124.14 s, 555 m |

No lower `max_v` was needed: `max_v` stays at its default, `0.0` (no limit).
One window lap per circuit is a single sample.

## The model

The model contract and the provenance are in the
[package README](ws/src/e2e_pilot/README.md#model-contract). In short:

- Input: the bottom half of the frame, resized to 66×200, RGB scaled to 0–1. Output: `[v, w]`. Training and the node use the same function, `e2e_pilot.pilot.image_to_tensor`.
- Training data: the dataset `JdeRobot/e2e-visual-control-combined-dataset` at revision `793b3dabc2c21c6663f2e62ba824056adfbcce6d` (50,000 frames), plus 14,778 frames recorded in ROSM-2's simulation.
- **The simulation frames come from the four test circuits.** The laps are therefore not a test on unseen tracks.
- 40 epochs, best epoch 38, validation loss 0.0654, SHA-256 `426652f03b4ae3c96d4e0b942877c35bd0c5bfb34c5b57bca119a328d4c6e18c`.

## Licences

- The dataset `JdeRobot/e2e-visual-control-combined-dataset` carries **no licence**. The owner accepted this on 2026-10-28. The repository holds no dataset file and no recorded frame.
- `f1_assets` is `GPL-3.0-only`. The files it fetches (the car and the circuits from RoboticsInfrastructure and robotica-PIA) are GPL-3.0. No fetched file is committed, apart from the context lines inside `f1.patch`.
- `e2e_pilot`, with its committed model, is `MIT OR Apache-2.0`.

## Optional: retrain the model

This is the only terminal step, and it is optional. It needs MPS: `train.py`
refuses to train on the CPU. Run every command from `~/ros2-e2e-pilot`. All
data goes to the git-ignored `data/` folder.

1. Fetch the dataset, 50,000 PNG files at 640×480, 4.8 GB, at the pinned revision:

   ```sh
   pixi run -e train fetch-dataset
   ```

2. Record frames in the simulation. Do a Build in the window first: the task reads the worlds from `ws/.rosm/install`, and without them it stops with `Build the workspace first`. Each run starts its own headless gz server, drives the car with a red-line expert and writes `data/sim/<circuit>-<mode>-<seed>/`. Modes are `expert`, `noisy` and `dagger`; the [package README](ws/src/e2e_pilot/README.md#why-simulation-frames) lists the runs behind the committed model.

   ```sh
   pixi run record-sim simple_circuit expert 0.4 0
   ```

   The arguments are `<circuit> <mode> [noise rad/s] [seed] [model.onnx]`. A run that already exists with the same name is deleted first. On 2026-11-03 one `expert` run on `simple_circuit` took 2 min 21 s and ended with `LAP after 427 m; 968 frames saved, 968 labelled`.

3. Train. The task reads `data/dataset` and every run under `data/sim`, and writes **over the committed** `ws/src/e2e_pilot/models/pilotnet.onnx`:

   ```sh
   pixi run -e train train
   ```

   Arguments after the task name are added to its command. For a short check that does not touch the committed file: `pixi run -e train train --epochs 1 --work /tmp/e2e-work --out /tmp/pilotnet.onnx`.

A second training on the same frames can give a different file. On identical
code, one training lapped all four circuits headless and another left
`montmelo_line`. Drive the laps again before you keep a new file.

## Tests

The node's contract has one pytest file. Run it from the package folder:

```sh
cd ~/ros2-e2e-pilot/ws/src/e2e_pilot
pixi run python -m pytest test
```

## Earlier runs

- 2026-11-03, the retrained model, four laps from the window (#232, #233): [E2E Pilot Four Laps](https://claude.ai/artifact/TH19TKHh29peotWDVcJRhU).
- 2026-11-02/03, the window run: lap gate with the line follower, the first model, Pause, Resume, Reset, the recording and the Inspector camera (#231, #232, #233): [e2e-pilot Window Run](https://claude.ai/artifact/KyFoa8KcmAxebmd1B5aPSH).
- The first lap gate (#231): [report](https://claude.ai/artifact/8FrPyD346TtCt55MzEZfzn).
