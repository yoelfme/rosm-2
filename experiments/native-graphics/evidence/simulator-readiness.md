# Native simulator dependency readiness, 2026-10-15

Read-only investigation for issue #12. No installation, environment resolution, simulator execution, native build, Homebrew mutation, or change to the successful Python/Jazzy environment was performed. Public package archives were downloaded into memory to inspect their metadata/file inventories; no binaries were executed or installed. This note is evidence for choosing a bounded experiment, not a successful simulator result or architecture choice.

## Finding

The smallest credible **prebuilt, isolated** candidate is a separate Pixi environment using conda-forge's versioned Harmonic packages. Native osx-arm64 archives exist for the simulator, rendering, sensors, physics and Ogre Metal renderer. Request the versioned `libgz-*` packages below, rather than unversioned `gz-sim`, whose current default is Gazebo 10. The simulator package itself still brings Qt, Python, Ruby and other dependencies even when only the server is run. A solver must establish the full compatible closure and its size before installation.

Missing `xcrun metal` is **not inherently a blocker for running this prebuilt Ogre renderer**: the inspected Ogre source compiles shader strings through the operating system's Metal API. Whether these binaries actually load and render correctly on macOS 27 is still untested. This is distinct from GPUI's default build path, which invokes the external Metal compiler.

## Exact conda candidate observed

All entries below are conda-forge `osx-arm64` archives, selected from the package owner's live Anaconda API on 2026-10-15. The filenames and SHA256 values are immutable package pins reported by that metadata, not a resolved environment lock. Bytes in the last column are the sum of the archive's `info/paths.json` sizes, not a complete installation estimate; symlinks, filesystem allocation, relocation, caches and dependencies affect real disk use.

| Package archive | Compressed bytes | Recorded path bytes |
| --- | ---: | ---: |
| `libgz-sim8-8.10.0-py312h997059c_3.conda` | 11,664,442 | 84,081,009 |
| `libgz-rendering8-8.2.2-h1db4ddd_0.conda` | 4,962,995 | 21,853,508 |
| `libgz-sensors8-8.2.2-h0e0d952_2.conda` | 451,337 | 3,581,332 |
| `libgz-physics7-7.5.0-h0bac3df_7.conda` | 2,372,935 | 33,044,231 |
| `ogre-next-2.3.3-h167f6a0_1.conda` | 3,341,212 | 25,714,358 |
| `libgz-tools-2.0.3-h82ceeb4_1.conda` | 43,800 | 111,715 |

Metadata sources: [simulator](https://api.anaconda.org/package/conda-forge/libgz-sim8), [renderer](https://api.anaconda.org/package/conda-forge/libgz-rendering8), [sensors](https://api.anaconda.org/package/conda-forge/libgz-sensors8), [physics](https://api.anaconda.org/package/conda-forge/libgz-physics7), [Ogre](https://api.anaconda.org/package/conda-forge/ogre-next), [tools](https://api.anaconda.org/package/conda-forge/libgz-tools).

Declared SHA256 values, in table order:

```
8ffaaf2d455976fa2c0b65fff82b40a7248d52d8bb829ef32918f4f7f03dae0c
4acb024d7c4c28003ce6dfc15c808d1e98b6be9961c6813a9231c8abffeca1ed
a6187d1375826aa0fafbe4fc88aae726b2bb956af42d9342a0a758a14a6a09ac
4ccbb7cde259f804e35e186dd3ebd3901824bab188a03447be2e565f1f03dda2
2b0264c083bd8aca296fe65fd2807963338d87109cd9e658d653f122bb5b7130
04f94a69381f89f0ac7862b064f1d235e8190a14f27b04f581defe535f367262
```

These six archives total **22,836,721 compressed bytes** and **168,386,153 recorded path bytes**. They are only a small subset of the dependency closure. In particular, `libgz-rendering8` also requires Ogre 1.10, whose newest native archive observed is `ogre-1.10.12.1-h4fbf918_10.conda`, **114,996,215 compressed bytes** alone. `libgz-sim8` requires `qt-main >=5.15.15,<5.16`, `python 3.12`, `libgz-gui8`, protobuf, abseil, fuel tools and the remaining Harmonic libraries. `libgz-tools` requires Ruby. Thus it would be misleading to present the six-package subtotal as the environment size. [Ogre package metadata](https://api.anaconda.org/package/conda-forge/ogre), package metadata above.

The inspected simulator build requires `libprotobuf >=7.35.1,<7.35.2`, `libabseil >=20260526.0,<20260527.0`, and macOS >=12; physics requires DART 6.19.4 and Bullet 3.25. These are dependency constraints, not proof of mutually satisfiable resolution or macOS 27 support. Use a new environment; do not append this candidate to or alter the proven ROS environment. A later ROS bridge may need a different compatible closure.

The `gz-sim8` convenience package is a small metapackage that adds `gz-sim8-python`; the initial server/transport probe can start from `libgz-sim8` without requesting those additional Python simulation bindings. The C++ library still depends on Python for its Python-system loader. [Pinned v8 recipe](https://github.com/conda-forge/gz-sim-feedstock/blob/e3edecfa08458868006b801d84619d91590c4517/recipe/recipe.yaml), [build script](https://github.com/conda-forge/gz-sim-feedstock/blob/e3edecfa08458868006b801d84619d91590c4517/recipe/build_cxx.sh).

Follow-up archive inspection confirmed that `libgz-tools` supplies `bin/gz`; `libgz-sim8` supplies `share/gz/sim8.yaml` and `gz-sim8` CMake configs; `libgz-transport13-13.5.0-ha7add57_3.conda` supplies `libexec/gz/transport13/gz-transport-topic`, `gz-transport-service`, `Node.hh`, and CMake configs; `libgz-msgs10-10.3.2-h4c13e50_5.conda` supplies generated `image.pb.h`, `laserscan.pb.h`, `imu.pb.h` and CMake configs. These are the intended CLI/development components; command execution remains unverified. [Transport metadata](https://api.anaconda.org/package/conda-forge/libgz-transport13), [messages metadata](https://api.anaconda.org/package/conda-forge/libgz-msgs10).

Suggested explicit resolution inputs, with transitive dependencies still resolved normally:

```toml
[workspace]
name = "rosm-native-simulator-probe"
channels = ["conda-forge"]
platforms = ["osx-arm64"]

[dependencies]
python = "3.12.*"
libgz-sim8 = "8.10.*"
libgz-rendering8 = "8.2.2.*"
libgz-sensors8 = "8.2.2.*"
libgz-physics7 = "7.5.*"
ogre-next = "2.3.3.*"
libgz-tools = "2.0.3.*"
libgz-transport13 = "13.5.*"
libgz-msgs10 = "10.3.2.*"
cmake = "<4"
ninja = "*"
pkg-config = "*"
```

The final three packages support building a small C++ observer against the installed development headers using existing Command Line Tools clang. They are not additional simulator runtime components. This manifest is a candidate, not a solved or installed environment.

## Renderer/toolchain evidence

The actual `ogre-next-2.3.3-h167f6a0_1.conda` file inventory includes `lib/OGRE-Next/RenderSystem_Metal.2.3.3.dylib` and its unversioned dylib link. This is stronger than a recipe's intended configuration, but remains a file-presence observation rather than a load/render test. The [pinned conda build script](https://github.com/conda-forge/ogre-next-feedstock/blob/c59afe762bb2ed5c14551c80855df253a7ea5b79/recipe/build.sh) explicitly enables Metal for osx-arm64 and enables NEON rather than SSE2.

[Ogre 2.3.3 MetalProgram.mm](https://github.com/OGRECave/ogre-next/blob/v2.3.3/RenderSystems/Metal/src/OgreMetalProgram.mm#L225) calls `newLibraryWithSource` on `MTLDevice`; it does not invoke `xcrun metal` for this runtime shader path. [Gazebo Sim 8.10.0 Sensors.cc](https://github.com/gazebosim/gz-sim/blob/gz-sim8_8.10.0/src/systems/sensors/Sensors.cc#L803) defaults to the Metal backend on Apple and initializes the render engine on the main thread. Use server-only operation in the logged-in Mac session. Do not copy the Linux EGL `--headless-rendering` flag into this Metal probe: [the documented flag selects EGL](https://gazebosim.org/api/sim/8/headless_rendering.html).

[GPUI Apple build.rs at the existing selected source pin](https://github.com/zed-industries/zed/blob/28d0a3547f16b9609b301b48ab363bfca649c864/crates/gpui_apple/build.rs#L20) distinguishes two paths. Its default path runs `xcrun metal` and `xcrun metallib`; its `runtime_shaders` feature instead emits stitched shader source. This feature is a separate build candidate for the GPUI investigator to assess; this note does not establish that a complete GPUI build works with only Command Line Tools.

## Homebrew comparison

Current tap HEAD is still `b4ddc90d05250658c1bd53f3b8a83c43de5952d6`. At this exact snapshot, these four Harmonic formulas contain **no `bottle do` block**:

| Formula | Source version / revision |
| --- | --- |
| [gz-sim8](https://github.com/osrf/homebrew-simulation/blob/b4ddc90d05250658c1bd53f3b8a83c43de5952d6/Formula/gz-sim8.rb) | 8.15.0 / 7 |
| [gz-rendering8](https://github.com/osrf/homebrew-simulation/blob/b4ddc90d05250658c1bd53f3b8a83c43de5952d6/Formula/gz-rendering8.rb) | 8.3.0 / 1 |
| [gz-sensors8](https://github.com/osrf/homebrew-simulation/blob/b4ddc90d05250658c1bd53f3b8a83c43de5952d6/Formula/gz-sensors8.rb) | 8.2.2 / 46 |
| [gz-physics7](https://github.com/osrf/homebrew-simulation/blob/b4ddc90d05250658c1bd53f3b8a83c43de5952d6/Formula/gz-physics7.rb) | 7.8.0 / 5 |

The tap does have [Ogre 2.3.1 revision 1 bottles](https://github.com/osrf/homebrew-simulation/blob/b4ddc90d05250658c1bd53f3b8a83c43de5952d6/Formula/ogre2.3-with-freeimage.rb) for `arm64_tahoe` and `arm64_sequoia`, and explicitly enables Metal. This does not supply missing binaries for the four formulas above. The simulator formula additionally requests Python 3.15, Qt5 and Ruby. It is therefore a broader source-build/global-dependency route, not the smallest isolated binary experiment. No older bottle set with a fully verified dependency closure was established here.

[Official macOS documentation](https://gazebosim.org/docs/harmonic/install_osx/) still describes a Homebrew binary route on older macOS releases; live formula contents are the more precise evidence for current availability. [Harmonic support policy](https://gazebosim.org/docs/harmonic/install/) marks macOS and ARM as best effort. Neither source verifies this host's macOS 27 combination.

## Tiny decisive probe to propose

1. Resolve a **new** osx-arm64 conda-forge environment for the versioned packages above, preserving the working Python/Jazzy lock and environment. Inspect all resolved URLs, hashes and download sizes, estimate extracted paths/cache footprint, and check current free disk before installing. No broad source-build fallback and no `brew install` mutation.
2. Check native architecture of simulator, physics and renderer binaries and existence/loadability of Ogre Metal, DART/Bullet and Sensors plugins. Run a minimal server-only primitive SDF with gravity, a falling body/contact and a hinged pendulum. Observe poses/contacts and finite simulation time; a startup banner is insufficient.
3. In a second small scene/configuration, enable Sensors with Ogre2/Metal plus the Imu system. Place colored targets at known distances, a GPU lidar, RGB/depth sensor and a moving-body IMU. Use a bounded transport observer to collect payloads, dimensions, timestamps and rates. Move a target/body and require corresponding scan/depth/image/IMU changes; record renderer name and diagnostics. Use low initial resolution, explicit rate and no Fuel network assets.
4. Repeat both short scenes, with watchdogs and cleanup. Report physics, GPU lidar, RGB, depth and IMU separately. A missing GPU output is not repaired by substituting a CPU ray sensor. Do not call this complete simulation fidelity, ROS bridge compatibility or an owned GPUI viewport.

This proposal needs a bound selected by the root task. The initial simulator probe can use Gazebo transport directly and does not require changing the validated ROS environment. ROS command/sensor integration, GPUI camera navigation/picking, performance/fidelity acceptance and independent LAN interoperability remain later observations within the existing issue.

## Documentation lookup

Context7 `library Gazebo` resolved `/gazebosim/docs`; `docs` was then queried for the full native Harmonic/macOS/Metal prerequisites question (two commands total). It returned upstream examples of the Physics, UserCommands, SceneBroadcaster, Sensors/Ogre2 and Imu systems and sensor definitions. Version-specific dependency and runtime conclusions above were verified against the cited package-owner metadata and pinned source, not inferred from those generic examples.
