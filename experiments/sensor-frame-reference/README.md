# Corrected sensor-frame reference

Disposable verification for [Verify the corrected sensor-frame reference profile](https://github.com/yoelfme/rosm-2/issues/16). The user accepted preserving physical sensor locations and correcting the published description/transforms. This implements that reference adaptation, not the native application.

Profile `burger-measurement-frames-v1` changes only the expanded URDF consumed by `robot_state_publisher`:

- `base_link → imu_link` has zero translation and rotation.
- `base_link → base_scan` has translation `(-0.032, 0, 0.171)` m and zero rotation.
- `imu_link → turtlebot3_burger/imu_link/tb3_imu` is a fixed identity alias. The actual upstream IMU header stays intact and becomes resolvable by a normal Jazzy TF consumer.

The original simulator SDF, world geometry, noise, sensor rates, inertia, collisions and physics remain byte-identical. `profile.py` verifies all 99 input hashes before preparing the correction. It records the original and corrected description hashes. Gazebo continues reading its original assets; the corrected URDF is not fed back into physics.

## Reproduce

First reproduce or retain the pinned image from the [original reference experiment](../jazzy-reference/README.md). The exact image used for these observations is recorded below. A rebuild may have a different image ID: validate its package and asset manifests before substituting that explicitly recorded ID.

Run from the repository root. Use fresh output directory names for a new capture; existing output is deliberately not overwritten.

```sh
mkdir -p .reference/frame-runs
docker run --rm --init --platform linux/arm64 --shm-size=1g \
  --name rosm-2-frame-profile-20261015 \
  --label org.rosm2.purpose=sensor-frame-verification \
  --mount "type=bind,source=$PWD/.reference/frame-runs,target=/evidence" \
  --mount "type=bind,source=$PWD/experiments/sensor-frame-reference,target=/frame-tools,readonly" \
  sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3 \
  bash -c 'source /opt/ros/jazzy/setup.bash; export ROS_DOMAIN_ID=73; python3 /frame-tools/verify.py /evidence/profile-v1'

docker run --rm --init --platform linux/arm64 --shm-size=1g \
  --name rosm-2-frame-reset-20261015 \
  --label org.rosm2.purpose=sensor-frame-verification \
  --mount "type=bind,source=$PWD/.reference/frame-runs,target=/evidence" \
  --mount "type=bind,source=$PWD/experiments/sensor-frame-reference,target=/frame-tools,readonly" \
  sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3 \
  bash -c 'source /opt/ros/jazzy/setup.bash; export ROS_DOMAIN_ID=73; python3 /frame-tools/reset.py /evidence/profile-v1-reset --motion-evidence /evidence/profile-v1'
```

`verify.py` reuses the unchanged reference probe installed in the pinned image. It adds actual TF-buffer lookups, numerical local-pose checks against simulator state, retained-frame checks, a connected-tree check, and a distinct-stamp cadence smoke check. It runs seed 101 through motion and turns in all three worlds. The `1e-9` local-coordinate assertion handles serialized roundoff, and the `0.1 Hz` cadence assertion checks instrumentation completeness; neither is a proposed native fidelity margin.

`reset.py` uses a separate fixed-command Python worker. It pauses with the worker alive, stops the worker before reset, checks paused zero simulation time, creates a fresh observer, receives retained transforms, and explicitly resumes to inspect new sensor stamps and TF lookups. It records missing backend metadata as missing. The worker is an infrastructure stimulus, not a student FSM solution.

Both commands clean up their own child processes and remove their own container on exit. Do not run reference trials concurrently in the same ROS domain/container or prune unrelated Docker resources.

## Interpretation

See [the measured report](../../docs/validation/sensor-frames-2026-10-15/README.md) for results and checksums. These checks verify sensor-local frame consistency, not world-ground-truth equivalence of wheel odometry, native GPUI integration, or statistically calibrated fidelity. The physical model's base frames and the ROS planar odometry/base offset retain different conventions; the application must keep estimated and actual world poses distinct.
