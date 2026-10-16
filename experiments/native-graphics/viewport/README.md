# Independent native inspection camera probe

This disposable C++ helper owns a `gz-rendering8` scene and **independent** Ogre2 Metal camera. It does not display a Gazebo GUI or consume a robot camera sensor. The Rust/GPUI process owns the visible window and controls. This helper proves the copied-frame boundary; it is not a production scene loader.

The scene contains red/blue reference boxes for color and picking checks, a ground box, a yellow falling cube, and a green pendulum. The dynamic cube and pendulum model transforms come from `/world/native_probe/dynamic_pose/info`. Their initial geometry matches the physics fixtures. Reference boxes are declared visualization fixtures; the helper does not import arbitrary SDF scenes. The two reference boxes deliberately remain separate from the sensor agent's red/blue target variants.

## Build and run

From `experiments/native-graphics`, after installing its locked environment:

```sh
../native-feasibility/.local/tools/pixi run --locked cmake -S viewport -B .local/viewport-build -G Ninja -DCMAKE_BUILD_TYPE=Release
../native-feasibility/.local/tools/pixi run --locked cmake --build .local/viewport-build -j 4
../native-feasibility/.local/tools/pixi run --locked .local/viewport-build/owned-camera .local/latest.frame 60
```

All renderer operations stay on the main thread. The default watchdog is 60 seconds; explicit durations are clamped to 1–600 seconds. `quit`, SIGINT, and SIGTERM end the helper. All rendering objects/controllers are destroyed before their engine unloads. The helper polls bounded stdin commands once per frame, stores only the latest two subscribed model poses, and atomically replaces one frame file. It deliberately targets approximately 15 frames/second for this probe. It does not demonstrate zero-copy rendering, release latency, or unbounded-world scalability.

`GZ_PARTITION` must match the server. The selected Ogre package writes its renderer log to `~/.gz/rendering/ogre2.log`; its `GZ_HOMEDIR` source macro refers to `HOME`, so setting an environment variable literally named `GZ_HOMEDIR` does not redirect that log. This helper does not change `HOME` or global configuration.

## Protocol

Arguments: `owned-camera FRAME_PATH [WATCHDOG_SECONDS]`.

Commands are UTF-8 lines on stdin:

- `orbit dx dy`: image-plane drag pixels, each clamped to ±200.
- `pan dx dy`: image-plane drag pixels, each clamped to ±200.
- `zoom amount`: world-space camera zoom, clamped to ±5; positive moves inward.
- `resize width height`: render size, clamped to 160–1600 by 120–1000.
- `pick u v`: normalized image coordinates from 0 to 1, origin top-left. A real `gz-rendering` ray query maps these to NDC. The helper prefers GPU picking and reports whether it used the GPU.
- `reset`: restore initial camera pose and orbit target.
- `pause` / `resume`: invoke the native `/world/native_probe/control` service with a 500 ms timeout.
- `quit`: stop cleanly.

The latest-frame file contains a 32-byte little-endian header followed by tightly packed BGRA8:

| Offset | Type | Value |
| --- | --- | --- |
| 0 | 8 bytes | ASCII `ROSMFRM1` |
| 8 | u64 | increasing sequence |
| 16 | u32 | width |
| 20 | u32 | height |
| 24 | u64 | steady-clock nanoseconds after GPU capture/conversion, before file write |
| 32 | bytes | width × height × 4 BGRA, alpha 255 |

The writer uses an adjacent temporary file and atomic rename. A per-frame CSV adjacent to the frame file records GPU capture duration, RGB-to-BGRA conversion plus file replacement duration, dimensions, pose message count, and simulation time. The producer timestamp does **not** include capture duration and is not a physical display-present timestamp.

Stdout contains prefixed JSON lines; consumers must ignore unrelated library log lines:

- `ROSM_META`: engine, `graphics_api`, camera name, `robot_sensor=false`, pixel format, pending frame bound, PID, output path, watchdog.
- `ROSM_FRAME`: sequence, size, capture/copy timings, pose count, simulation time, falling height, projected red/blue reference centers. Emitted on frame 1 and every 15 frames.
- `ROSM_PICK`: `hit`, `entity`, `id`, `distance`, `gpu`.
- `ROSM_COMMAND`: accepted operation and current camera position/render size.
- `ROSM_CONTROL`: operation, service `executed`, and request `accepted`; transport delivery alone is not success.
- `ROSM_STATE`: actual world-statistics `received`, `paused`, `simulation_seconds`, plus subscribed `pose_messages`, `falling_z`, `pendulum_pitch`.
- `ROSM_STOP`: frame count and requested/watchdog reason.

## Recorded checks

`smoke.py` verifies actual red/blue BGRA pixels, GPU ray selection of both named boxes, image changes after orbit/pan/zoom, initial-image restoration after reset, resize, and clean process exit. Runs `smoke-02` and `smoke-03` pass. Initial `smoke-01` passed rendering/controls but exited with SIGSEGV during teardown: the engine unloaded while the camera controller and visual owners still existed. The failed source, frame evidence, and logs are retained in that directory. One narrow lifetime-order repair moved unloading into an owner destroyed last; both repeated runs then exited 0. No Gazebo dependency or upstream source was patched.

`linked.py` starts only its own native server in a unique transport partition, observes the paused initial scene, resumes via the helper, verifies a real gravity fall to the 0.2 m contact height and changed pendulum angle, pauses and checks simulation time holds over two state intervals while transport keeps delivering poses, resumes and checks time advances, and verifies both processes exit 0. This establishes the camera scene's dynamic pose source and control path independently of GPUI; root-owned UI evidence is still required for the complete owned viewport claim.

## API evidence

The implementation was checked against the **installed 8.2.2 headers** (`Camera.hh`, `Image.hh`, `RayQuery.hh`, `OrbitViewController.hh`, `Scene.hh`, `RenderingIface.hh`) in the locked native environment. [The upstream Ogre2 implementation](https://github.com/gazebosim/gz-rendering/blob/gz-rendering8/ogre2/src/Ogre2RenderEngine.cc) documents the `metal=1` engine parameter and runtime choice of `Metal Rendering Subsystem`. Main-thread Metal rendering was then executed and checked, rather than inferred from successful compilation.
