# e2e_pilot

`pilot_node` drives a robot from its camera image. It runs each frame through an ONNX model and publishes the model's `[v, w]` as a Twist.

## Parameters

| Parameter | Default | Meaning |
|---|---|---|
| `image_topic` | `/f1/camera/image_raw` | The `sensor_msgs/Image` input. |
| `cmd_vel_topic` | `/f1/cmd_vel` | The `geometry_msgs/Twist` output: `linear.x = v`, `angular.z = w`. |
| `model_path` | `share/e2e_pilot/models/pilotnet.onnx` | The ONNX model. If the file does not exist, the node stops at start with a message that names `model_path`. |
| `max_v` | `0.0` (no limit) | When `v` is more than `max_v`, the node scales `v` to `max_v` and `w` by the same factor, so the path curvature `w / v` does not change. |

## Behaviour

- The subscription is reliable with a depth of 1. Frames that arrive during inference replace each other, so the node always runs on the newest frame.
- It is reliable because a best-effort subscription loses most 640×480 images on this Mac's loopback (UDP fragments). The camera's publisher must be reliable too; the bridge's Image mapping is. To change it, start the node with `qos_overrides./f1/camera/image_raw.subscription.reliability:=best_effort` (use the topic that `image_topic` names).
- Inference uses `onnxruntime` on the CPU. At start, the node logs the providers that onnxruntime loaded.
- The node accepts `rgb8` and `bgr8`. For any other encoding it logs one error line that names the encoding, one time, and publishes nothing.
- On SIGINT or SIGTERM (Stop in ROSM-2, or Ctrl-C), the node publishes one zero Twist and then exits.

## Model contract

Any ONNX model that obeys this contract can replace ours. `e2e_pilot/pilot.py` applies the contract, and the training script must apply the same steps.

**Input.** One float32 tensor, shape `[1, 3, 66, 200]` (NCHW). Our model names it `image`; the node feeds the model's first input, whatever its name. The node makes the tensor from a 640×480 frame in this order:

1. If the encoding is `bgr8`, convert to RGB with `cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)`. An `rgb8` frame and a `bgr8` frame of the same pixels give the same tensor.
2. Crop the bottom half: rows 240 to 480 (`frame[height // 2:]`), all 640 columns.
3. Resize to 200 wide × 66 high: `cv2.resize(crop, (200, 66), interpolation=cv2.INTER_AREA)`.
4. Scale to 0–1: `pixels.astype(float32) / 255`.
5. Transpose HWC to CHW (channel 0 is red) and add the batch axis.

**Output.** The first output, shape `[1, 2]`, float32: `[v, w]` in the dataset's units. `v` is the forward speed in m/s (`linear.x`). `w` is the yaw rate in rad/s (`angular.z`), positive to the left.

**File.** The package installs `models/pilotnet.onnx` to `share/e2e_pilot/models/pilotnet.onnx`.

## Provenance

`models/pilotnet.onnx` is PilotNet, trained by `train/train.py` (commit `6a5237c`) with `pixi run -e train train` from `examples/e2e-pilot`.

| Item | Value |
|---|---|
| Dataset | `JdeRobot/e2e-visual-control-combined-dataset`, revision `793b3dabc2c21c6663f2e62ba824056adfbcce6d`, 50,000 frames |
| Simulation frames | 14,778 frames recorded in ROSM-2's simulation on all four circuits of this example: `simple_circuit`, `montmelo_line`, `montreal_line` and `nurburgring_line` (see below) |
| Split | 58,778 train, 6,000 validation: every 10th block of 1,000 frames, because neighbouring frames look alike |
| Labels | `v` above 5 m/s is scaled to 5 m/s, and `w` by the same factor (`--max-v 5`) |
| Augmentation | horizontal flip with `w` negated; brightness, contrast, tint; a sideways shift of up to 15 input pixels with `w` changed by 0.015 rad/s per pixel |
| Epochs | 40; the file is the best epoch, 38 |
| Validation | loss 0.0654; RMSE `v` 0.134 m/s, `w` 0.163 rad/s |
| SHA-256 | `426652f03b4ae3c96d4e0b942877c35bd0c5bfb34c5b57bca119a328d4c6e18c` |

**The training data covers the four test circuits.** The laps on these circuits are therefore not a test on unseen tracks.

### Why simulation frames

With the dataset alone, the model lapped `simple_circuit` and `montreal_line` but left `montmelo_line` after the first hairpin and `nurburgring_line` at about 250 m (#233). The causes are in the dataset and in the window's delay, not in the preprocessing:

- The camera, the crop and the colours match the simulation: the horizon is at the same row, and the mean pixel values differ by less than 4 of 255.
- In a random sample of 4,000 dataset frames, the red line is always in view, never more than 0.61 of the half-width from the centre, and past 0.5 in only 1.4% of frames. The two failing corners take the line out of view for about 2 s, so the model sees frames it never saw in training and steers at random.
- The dataset drives at up to 7 m/s on straights. The Harmonic car cannot take these corners from that speed, so the labels are capped at 5 m/s.
- In the window, a command reaches the car about 50 to 80 ms after the camera frame (#247). Headless with an added 60 ms delay, both the model and the lap-gate follower turn round in `montmelo_line`'s first chicane. A follower that steers on rows 242–290 (nearer the horizon) instead of 250–330 laps it with 60 and 80 ms.

Augmentation and the speed cap alone did not fix the two circuits. `pixi run record-sim <circuit> <mode>` (`train/record_sim.sh` and `train/record_sim.py`) records frames with a red-line expert over gz transport. The expert has the lap-gate follower's gains, steers on rows 242–290, and every command reaches the car 70 ms late:

| Mode | Runs | What it adds |
|---|---|---|
| `expert` (seed 0) | one lap per circuit | the line seen from the expert's path |
| `noisy` (seed 1, noise 0.8 rad/s; seed 2, noise 0.4 rad/s) | two runs per circuit | a held random steering offset moves the car off the line; the label is the clean expert command, so the data shows the way back |
| `dagger` (seed 3) | one run per circuit | the model of commit `725f18d` (SHA-256 `e11a963d…`, trained on frames from the follower's rows without delay) drives, and the expert takes over when the line is out of view or more than 35% off centre |

A second run of `train` on the same frames can give a different file: on identical code, one training lapped all four circuits headless and another left `montmelo_line`. The committed file is the one that the laps below validate.

Frames after the line has been out of view for more than 3 s, and the last 10 s of a run that did not end in a lap, have no label.

The dataset carries no licence. The owner accepted this on 2026-10-28. The repository holds no dataset file, no recorded frame and no image; `fetch-dataset` and `record-sim` write them into the git-ignored `examples/e2e-pilot/data` folder.

## Laps

One lap per circuit, simulation time, with this file. Headless: a gz server with the patched car, the model fed over gz transport, with no added delay and with a 70 ms delay on each command. Window: ROSM-2 built from this branch merged with `main` (2026-11-03), Start program from Packages with only `--ros-args -p use_sim_time:=true`.

| Circuit | Headless | Headless, 70 ms | Window |
|---|---|---|---|
| `simple_circuit` | 95.64 s, 427 m | 96.18 s, 427 m | 95.74 s, 427 m |
| `montmelo_line` | 163.98 s, 737 m | 165.20 s, 739 m | 164.02 s, 737 m |
| `montreal_line` | 299.40 s, 1430 m | 301.40 s, 1431 m | 299.70 s, 1430 m |
| `nurburgring_line` | 122.58 s, 553 m | 124.14 s, 555 m | 122.82 s, 554 m |

`montmelo_line` also laps with a 100 ms delay (169.78 s).

## Test

`test/test_pilot.py` checks the contract on a tiny ONNX model that the test generates with the `onnx` package, and checks that the committed model loads and gives a finite `[v, w]`. It runs in the workspace build's test step (`colcon test`) when `pytest`, `onnx` and `onnxruntime` are in the environment.

## Licence

`MIT OR Apache-2.0`.
