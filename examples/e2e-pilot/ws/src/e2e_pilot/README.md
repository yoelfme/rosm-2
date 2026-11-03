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

`models/pilotnet.onnx` is PilotNet, trained by `train/train.py` (commit `9272ac8`) with `pixi run -e train train` from `examples/e2e-pilot`.

| Item | Value |
|---|---|
| Dataset | `JdeRobot/e2e-visual-control-combined-dataset`, revision `793b3dabc2c21c6663f2e62ba824056adfbcce6d`, 50,000 frames |
| Split | 45,000 train, 5,000 validation: every 10th block of 1,000 frames, because neighbouring frames look alike |
| Augmentation | horizontal flip with `w` negated, brightness, contrast, tint |
| Epochs | 40; the file is the best epoch, 36 |
| Validation | loss 0.0166; RMSE `v` 0.149 m/s, `w` 0.092 rad/s |
| SHA-256 | `28ecc016b2f2d61a662485c349514c2b00260c0619f372beed0d2e79158c2e85` |

The dataset carries no licence. The owner accepted this on 2026-10-28. The repository holds no dataset file and no image; `fetch-dataset` downloads them into the git-ignored `examples/e2e-pilot/data` folder.

## Test

`test/test_pilot.py` checks the contract on a tiny ONNX model that the test generates with the `onnx` package, and checks that the committed model loads and gives a finite `[v, w]`. It runs in the workspace build's test step (`colcon test`) when `pytest`, `onnx` and `onnxruntime` are in the environment.

## Licence

`MIT OR Apache-2.0`.
