# Native Python/Jazzy runtime feasibility result

**The bounded local runtime pass succeeded on this Apple Silicon Mac.** A locked RoboStack Jazzy environment ran unchanged upstream Python ROS programs through normal ROS commands and built and exercised new custom interfaces with the installed Apple Command Line Tools. This supports continuing the native dependency-reuse investigation. It does not select the permanent ROSM-2 architecture or pass the broader [native execution and owned GPUI integration decision](https://github.com/yoelfme/rosm-2/issues/12).

The user authorized execution after reviewing the two-hour bound and prerequisites. Timed work began with the Pixi download at **2026-10-15 23:48:50 UTC** and the final runtime audit completed at **23:56:10 UTC**: approximately **7 minutes 20 seconds**, below the 120-minute maximum. Evidence review and publication followed. The cap was not a required soak duration. No timeout or dependency compatibility repair was needed; one harness shutdown repair was made and verified twice.

## Observations

| Planned stage | Result | Evidence |
|---|---|---|
| Resolve native Jazzy dependencies | Passed. 301 packages, only `osx-arm64`/`noarch`; explicit Jazzy distro mutex and Fast DDS; package URLs and hashes locked. | [Manifest](pixi.toml), [lock](pixi.lock), [resolution summary](evidence/resolution-summary.json), [full package metadata](evidence/list-resolved.log) |
| Load native components | Passed twice. Python, `rclpy` extension, actual loaded Fast DDS/RMW and inspected type-support libraries are arm64; `sysctl.proc_translated=0`; runtime reports `ROS_DISTRO=jazzy` and `rmw_fastrtps_cpp`. | [Initial load](evidence/native-load-01.log), [fresh-environment load](evidence/native-load-02.log) |
| Run ordinary packaged Python | Passed twice. Independent `ros2 run` talker/listener processes exchanged at least five identifiable messages; ordinary client/server returned `2+3=5`; graph names, types and endpoint QoS captured. | [Run 1](evidence/ordinary-1/result.json), [run 2](evidence/ordinary-2/result.json), [source comparison](evidence/demo-source-comparison.json) |
| Generate and use custom interfaces | Passed. `colcon` built a ROSIDL package and separate Python consumers. Each final run checked all fields of 20 nested/array messages, five correlated service responses, and an action with four feedback updates and result 10. Server launched through an installed Python launch file, client through `ros2 run`; interface CLI discovery passed. | [Build](evidence/custom-build-01.log), [frozen fixture contract](fixtures/README.md), [final run 3](evidence/custom-3/summary.json), [final run 4](evidence/custom-4/summary.json) |
| Repeat outside build shell and clean up | Passed. Repeat uses an explicit minimal parent environment, the locked activation and overlay, and `.local/repeat-cwd`; no inherited Python/ROS search paths or shell profiles. Final custom children finished cleanly and none of 20 recorded owned PIDs remained at audit. | [Repeat command](evidence/custom-run-4.log), [child exit](evidence/custom-4/launch.log), [final audit](evidence/final-audit.json) |

The publisher in each ordinary run was started through a separate tool/shell invocation before the observer harness, not as its child. Its four application sources (talker, listener, service client/server) match `ros2/demos` release `0.33.11` byte for byte. Domain/namespace and environment activation are invocation adaptations; application source was unchanged. The custom fixtures are newly written capability probes, not upstream tutorial passes. Tutorial pass counts have not changed.

## Exact candidate and cost

- Host: arm64 macOS 27.0.1. Active developer directory remains `/Library/Developer/CommandLineTools`.
- Pixi **0.82.0**, locally downloaded upstream arm64 binary with verified release SHA-256: [bootstrap provenance](evidence/pixi-bootstrap.json).
- Python **3.12.15**, `rclpy` **7.1.11**, Fast DDS **2.14.6**, `rmw_fastrtps_cpp` **8.4.4**, CMake **3.31.8**. Versioned `ros-jazzy-*` selectors resolve shared `ros2-*` packages constrained by the Jazzy mutex; their names alone must not be mistaken for a different ROS distribution.
- New C/C++ type support compiled with Apple CLT `cc`/`c++` and the macOS 27 SDK. All 11 inspected generated `.so`/`.dylib` files are arm64. The generator also emitted Rust source, but Rust consumers were not compiled or exercised.
- `ROS_DOMAIN_ID=173`, `ROS_AUTOMATIC_DISCOVERY_RANGE=LOCALHOST`, and explicit `RMW_IMPLEMENTATION=rmw_fastrtps_cpp`. These checks deliberately establish local native process communication only.
- Package archives totaled **90,846,133 bytes (86.6 MiB)**. Before installation, 17.08 GiB was available and the planning allowance was approximately 0.85 GiB. Final directory accounting reported about **1.06 GiB** across environment, local tools/cache and fixtures; it is directory accounting, not a unique-block measurement. Approximately **16.49 GiB** remained available. The estimate was not an upstream installed-size guarantee.
- Recorded dependency resolution took about **2.9 seconds**, install **23.9 seconds**, and the build command **13.9 seconds**. These are observations from one machine/network/cache state, not performance gates or evidence that ROSM-2 is faster than ROS 2.

No global Python/CMake selection, shell startup file, Xcode selection, security setting, or unrelated Docker service was changed. Dependencies, cache, build products and logs remain in this isolated worktree. Runtime data and dependency binaries are ignored by Git; the lock, fixtures and evidence are published on this prototype branch.

## Harness repair and retained failures

The first two custom runs passed every message/service/action check, but their server children exited `-2` during cleanup. The launch wrapper returned zero, which by itself was insufficient evidence of clean child shutdown. The original [run 1 log](evidence/custom-1/launch.log), [run 2 log](evidence/custom-2/launch.log), [runner source](evidence/custom_probe_before_cleanup_repair.py), and [initial audit](evidence/initial-audit.json) are retained.

The harness initially sent SIGINT to the entire process group while `ros2 launch` also forwarded it to its child. A single narrow repair signals the live launcher once, retaining owned-group fallback for an already-exited launcher or forced cleanup. No runtime dependency, ROS application, schema, payload or expected value changed. [Repair record and hashes](evidence/cleanup-repair.json).

Runs **3 and 4** repeated the complete custom observations and their launch logs both report the server finished cleanly. The final audit additionally checks child logs, native generated binaries, unchanged package sources, the repaired runner hash, and recorded owned PIDs. All original observations remain available; the earlier audit's wrapper-only exit check is not the final shutdown verdict.

The build also emitted a nonfatal CMake warning that `Python_EXECUTABLE` and `Python_FIND_VIRTUALENV` were unused; the `Python3_*` settings selected the isolated interpreter. No build-source changes were required.

## Reproduction and limits

Every timed command, exit status and duration is in [commands.jsonl](evidence/commands.jsonl). The committed evidence is a historical capture; its two-hour budget file is not reset automatically for later work. Do not overwrite existing run directories.

On this already-provisioned checkout, a new custom observation can be invoked from this experiment directory with an unused identifier:

```sh
PIXI_CACHE_DIR="$PWD/.local/cache/pixi" \
RATTLER_CACHE_DIR="$PWD/.local/cache/rattler" \
PIXI_HOME="$PWD/.local/pixi-home" \
ROS_HOME="$PWD/.local/ros-home" \
ROS_LOG_DIR="$PWD/.local/ros-logs" \
  .local/tools/pixi run --locked bash --noprofile --norc scripts/run_custom.sh review1
```

The helper sources the built overlay and records evidence under `evidence/custom-review1`. For a fresh checkout, bootstrap the pinned Pixi release with `scripts/bootstrap_pixi.py`, provision from `pixi.lock`, and run `scripts/build_custom.sh` inside that environment before using the run helper. Review available disk space and use task-local caches as above. This is developer experiment reproduction, not an installer or a clean-machine packaging claim.

The independent Ubuntu/Jazzy/Fast DDS LAN peer, native physics and sensors, GPUI-owned live 3D viewport, Rust integration, installation/distribution, wider packages/tutorials, broad QoS behavior, and sustained performance remain **not attempted**. Full Xcode/Metal readiness remains a separate prerequisite for the GPUI lane. The next feasibility work is to establish that toolchain and agree the bounded simulation/owned-viewport experiment; the LAN probe additionally needs an identified reference host. The broader feasibility issue stays open for those observations and user review.
