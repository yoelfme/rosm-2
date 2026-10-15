# Jazzy / Harmonic Linux reference experiment

Evidence for [Capture the pinned Jazzy and Harmonic reference behavior](https://github.com/yoelfme/rosm-2/issues/15), a prerequisite to the validation decision. This is disposable planning instrumentation. It does not implement ROSM-2 or solve the course FSM.

The reference uses Ubuntu 24.04, ROS 2 Jazzy and Gazebo Harmonic on Linux ARM64. Ogre2 uses Mesa llvmpipe through EGL in Docker Desktop. This establishes reference behavior, not native macOS UI or GPU performance.

## Reproduce

Run from the repository root with Docker Desktop's engine running and Python 3.12 or later. The initial download is approximately 510 MB; the image and build cache take several GB. Existing cached archives are reused and checked. Only the named task containers and `.reference/` belong to this experiment.

```sh
python3 experiments/jazzy-reference/bundle.py .reference/build
docker build --platform linux/arm64 --network none \
  -t rosm-2-reference:jazzy-harmonic-20261015 \
  -f experiments/jazzy-reference/Dockerfile .reference/build
mkdir -p .reference/runs
docker run --rm --init --platform linux/arm64 --shm-size=1g \
  --name rosm-2-reference-trials \
  --label org.rosm2.purpose=reference-calibration \
  --mount "type=bind,source=$PWD/.reference/runs,target=/evidence" \
  rosm-2-reference:jazzy-harmonic-20261015 \
  bash -c 'source /opt/ros/jazzy/setup.bash; python3 /reference-tools/run_trials.py /evidence/calibration'
python3 experiments/jazzy-reference/summarize.py \
  .reference/runs/calibration .reference/runs/summary.json
```

Use a fresh output directory for subsequent runs. `capture.py` can run one world/seed/mode instead of the suite. `lifecycle.py /evidence/lifecycle` runs the separate backend reset observation. Do not run these simultaneously in the same container: they share ROS domain 73. Each trial gets a separate Gazebo transport partition.

`debs.lock.json` records exact Debian archive URLs, versions, architectures and SHA-256 hashes. `packages.lock.tsv` records the complete resulting package set. The build verifies all archives and requires the installed package manifest to match exactly. `--network none` proves the build uses the supplied archives. The base image is pinned by ARM64 manifest digest in the Dockerfile. If an upstream archive disappears, use the retained cache; the script fails rather than silently selecting a newer version. Keep `.reference/build` to preserve that cache. Image bitwise identity is not promised by rebuilding: runtime packages and input assets are the pins.

## Reference adaptations

`prepare.py` fetches checksum-verified archives for the pinned course and Burger source. Original files remain under `/reference/sources`. It generates three worlds with the same original physics, geometry, friction, noise and sensor rates, adding the accepted IMU system and including the Burger at `(0, 0, 0.01)` before simulation starts. This replaces the course launcher's three-second wall-time spawn delay. The supplied Python assignment is never edited or executed.

The installed `turtlebot3_description` 2.3.6 URDF contains Xacro expressions despite its `.urdf` extension. The reference expands it with an empty namespace before starting `robot_state_publisher`. Both original and expanded description hashes are recorded. Reading this file literally, as the course launcher does, produces `${namespace}` frame/joint names and omits animated wheel transforms.

Seven explicit bridges carry `/clock`, `/cmd_vel`, `/scan`, `/odom`, `/tf`, `/joint_states` and `/imu`. Their pinned default configuration is reliable and volatile, with configured queues of ten. Live endpoint discovery and representative messages are saved; discovery may report `UNKNOWN` history / depth zero, which does not establish an actual zero-length queue. `robot_state_publisher` supplies retained `/tf_static` and `/robot_description`; real nodes supply `/rosout` and `/parameter_events`. There is no fabricated `/diagnostics` producer: application health remains a future native-app acceptance case.

The IMU's upstream sensor frame remains `turtlebot3_burger/imu_link/tb3_imu`, absent from the URDF TF tree. Do not silently rename it to `imu_link`: the SDF/URDF sensor placement must be reconciled before claiming a complete sensor transform contract. Raw metadata is retained as reference evidence.

## Measurements and limits

`run_trials.py` runs 12 motion trials (all three worlds; seeds 42, 42 repeated, 43 and 44) and six contact trials (obstacles/corridor; seeds 42–44). Commands follow simulation time and never depend on sensor readings. Motion exercises settling, forward, stop, reverse, turn, one held command and stop. Contact trials start at declared positions near the box or wall and push against it. No noise or contact parameter is reduced. Each trial observes a pause with the Python node alive, late-joining retained readers, actual logging/parameter events and wheel TF edges.

The raw gzip JSONL stores ROS messages, simulation-clock timer firings, sent commands, world poses, simulator statistics and control outcomes. Non-finite numbers use explicit `Infinity`, `-Infinity` and `NaN` strings. Observation wall time is separate from message simulation timestamps. Paused publishers can repeat unchanged timestamps; reported sensor cadence uses distinct message stamps. `inspect_state.py` captures live serialized state and decodes the engine/solver/collision-detector components using the installed Gazebo component-ID algorithm. `effective.sdf` is an additional runtime-generated description, not sufficient evidence of the loaded engine by itself.

`summarize.py` computes descriptive statistics and pose snapshots from raw data. These short calibration runs do not establish statistical equivalence margins, full threshold/edge-ray coverage, penetration-force limits or long-run performance. Seed reuse is not a claim of bit-identical asynchronous ROS/Gazebo trajectories. Full raw evidence and limitations belong in the linked report; the native application, external interoperability, completed FSM and release gates remain untested.

## Cleanup

The scripts stop their owned child process groups and preserve evidence. The reproducibility command removes only its own container on exit. For an interrupted named run, use `docker stop rosm-2-reference-trials`. Delete the specifically named reference image or `.reference/` only when its cache/evidence is no longer needed; do not prune unrelated Docker resources.
