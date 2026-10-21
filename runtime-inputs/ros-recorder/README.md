# Additive native recorder closure

This **separate development closure** supplies upstream Jazzy rosbag2 for the
bounded reset probe. It does not replace the accepted ROS closure in `../ros`,
change that ABI, qualify a distributable payload, or claim Linux reference parity.
The associated context identity uses this closure's own lock digest.

`pixi.toml` pins every one of the original 301 ROS artifacts by version, build,
channel, filename and SHA-256. The solver-added recorder packages are fixed by
`pixi.lock`; the resulting closure contains 326 artifacts. The exact URLs and
hashes of all original 301 artifacts must remain present. Reproduce using the
selected Pixi 0.82.0 tool with `pixi install --locked --manifest-path
runtime-inputs/ros-recorder/pixi.toml`; never resolve or update the original ROS
manifest to obtain recording support.

Verify both preservation and a selected existing prefix before running:

```sh
python3 scripts/check-recorder-inputs.py --prefix /absolute/recorder/.pixi/envs/default
```

The verifier rejects missing/replaced base artifacts, duplicate installed records,
or any installed artifact URL/hash set different from the extension lock. This
is package provenance verification, not an extracted-file integrity attestation.

The first locked installation used the task-owned temporary prefix recorded in
`docs/validation/real-reset-2026-10-16/recorder-preflight/`. Its original solve,
install, CLI-availability output and preservation comparison are retained there.
Actual native recording, metadata finalization and record decoding are separate
reset evidence, not inferred from package installation or `ros2 bag --help`.
