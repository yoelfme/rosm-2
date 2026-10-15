# Native Python compatibility around a Rust robotics core

Research date: 2026-10-14. Context: [Investigate native Python ROS compatibility around a Rust core](../../.scratch/native-robotics/issues/02-python-runtime-and-language-boundary.md).

This report resolves the documentary investigation, not the architecture choice. No package was installed, no candidate was built, and no simulation or performance test was run. “Documented” below means upstream source or documentation was inspected; “inference” means a proposed consequence or design option; “unverified” means an experiment is still required.

## Finding

Three paths remain credible: keep native upstream Python ROS components while putting the application in Rust; implement a bounded Python compatibility layer over a Rust ROS client; or separate the Python node and Rust application through a process/protocol boundary. These choices overlap: process isolation can accompany either runtime. The decisive distinction is **who implements ROS behavior**, not which language draws the UI.

Upstream `rclpy` depends on native ROS libraries and generated C message support. `ros2-client` avoids those ROS libraries but explicitly has a different programming model from `rclpy`. Neither a Rust UI nor successful DDS traffic automatically preserves existing Python tutorials, package installation, or launch files. [rclpy build][rclpy-build], [rclpy type support][type-support], [ros2-client overview][client-readme]

The first compatibility fixture is the [course FSM package at the agreed revision][course]. Its planning contract includes `rclpy`, `Node`, `Twist`, `LaserScan`, publishers/subscribers, a 0.1-second timer, logging, initialization, spinning, shutdown, and simulation time. The exercise contains TODOs: passing platform tests must not require completing the student's assignment. Preserve the scaffold separately from an instructor-approved reference behavior.

## Compatibility is a set of separate contracts

| Contract | What must be demonstrated | What does not demonstrate it |
| --- | --- | --- |
| Python source/API | Existing imports, constructors, fields, method signatures, exceptions and callbacks behave as specified for the selected Jazzy subset. | A replacement Python SDK with differently named methods. |
| Message types | Correct nested fields, numeric ranges, arrays, timestamps, serialization and type identity; agreed handling of generated/custom interfaces. | Two hand-written classes named `Twist` and `LaserScan`. |
| Execution | Timer readiness, callback ordering/concurrency, shutdown and resource destruction match the agreed executor behavior. | A render loop ticking at about 10 Hz. |
| Simulation time | `use_sim_time`, `/clock`, pause, startup before clock delivery, and backward/forward jumps have defined behavior. | Replacing wall time with a scaled floating-point counter. |
| ROS graph and middleware | Naming, namespaces/remaps, discovery, endpoints, QoS and selected ROS tool observations match. | Receiving one UDP packet or exchanging JSON on a socket. |
| Package/CLI/launch | The agreed `colcon`, package metadata, `ros2 run` and `ros2 launch` workflow resolves installed executables and resources. | Running a Python file directly from the app. |
| Wire interoperability | The selected message types work bidirectionally with a pinned Jazzy reference and named middleware configuration. | A Rust-only publisher and subscriber agreeing with each other. |

These are proposed acceptance dimensions, grounded in the separation of client libraries, middleware and type support in ROS's [middleware design][rmw-design], and in the concrete [rclpy message checks][type-support]. They are not a claim of a universal “ROS compliant” certification.

One immediate behavioral trap is QoS: Jazzy's default publisher/subscription profile is reliable, whereas the sensor profile uses best effort. A best-effort publisher does not satisfy a reliable subscription. The lab's actual scan publisher and subscription profiles must be inspected together before diagnosing missing scans as a simulator or transport failure. [Jazzy QoS documentation][qos]

Another is time: Jazzy `rclpy` declares `use_sim_time` and subscribes to `/clock` with best-effort depth 1 when enabled. Its time source starts with uninitialized zero ROS time. A facade needs these observable semantics, not just the method name `create_timer`. [Jazzy time source][time-source], [ROS clock design][clock-design]

## Candidate comparison

| Candidate | Reuse and language boundary | Advantage inferred from evidence | Main uncertainty / disqualifier |
| --- | --- | --- | --- |
| A. Native upstream Python ROS plus Rust application | Keep CPython, `rclpy`, `rcl`, `rmw`, selected DDS implementation and generated interfaces. Rust communicates through DDS, a native ROS binding, or an app protocol. | Strongest starting point for existing Python behavior and ROS tooling; the behavior remains upstream's responsibility. | Native arm64 dependency closure and packaging remain unproved. Rejected if the requirement forbids existing C/C++ ROS components. |
| B. Rust ROS runtime plus Python compatibility layer | Use a Rust client such as `ros2-client`; expose an isolated Python package through PyO3 or a protocol client. Implement the selected `rclpy` surface and message classes. | Avoids linking the ROS C/C++ core in the Rust runtime; lets the project own installation and runtime behavior. | Substantial semantic implementation and conformance maintenance. Rejected for an initial milestone that promises unrestricted `rclpy`, arbitrary binary Python extensions, or unchanged ecosystem packages without a compatibility audit. |
| C. Separate Python worker and Rust app/simulator | Native upstream `rclpy` worker talks ROS wire protocol, or a Python facade talks a versioned local app protocol to a Rust service. | Can isolate student crashes and stop/restart workers independently of GPUI; offers a language-neutral extension point. | IPC alone does not eliminate upstream native dependencies or facade work. A Linux VM/remote worker would violate a strict all-native first-lab requirement unless explicitly accepted. |

Candidate C is a process topology, not an alternative ROS implementation. A native `rclpy` worker combined with a RustDDS simulator is also a viable hybrid to test. It retains upstream Python execution while testing a Rust-owned simulation transport boundary. This is a design hypothesis, not a selected architecture.

### Native ROS reuse: prerequisites and support limits

The current REP source lists **Jazzy macOS amd64 as Tier 3/source**, with no macOS arm64 entry. The original `ros-infrastructure/rep` repository is archived and points to `openrobotics/reps`; this report checked the replacement source. Absence from the matrix does not prove impossibility, but it provides no official Apple Silicon support claim. [Current REP 2000][rep]

The Jazzy macOS source instructions still refer to Mojave, Xcode, Homebrew and an extensive desktop dependency set. They also contain SIP-disable instructions and a Qt-related package exclusion. That page is evidence of a source-build route and documentation age; it is not a validated recipe for this M4/macOS host. A proposed native feasibility check should stop at such system-level workarounds and record the blocker instead of applying them. [Jazzy macOS source instructions][macos]

The exact `rclpy` build requires a C/C++ toolchain, CMake/ament, Python interpreter and development components, pybind11, `rcl`, action/lifecycle/logging/parameter support, `rcutils`/`rcpputils`, `rmw` and C message type support. Its build skips the Python extension when no C type support is found. Building only the required core/interface packages may reduce the dependency closure; that is an experiment, not a verified installation recipe. [Jazzy package manifest][rclpy-package], [build configuration][rclpy-build]

Generated Python ROS messages have conversion and type-support hooks used by `rclpy`. Reusing just their Python files does not provide native message support. Conversely, replacing these with Python/Rust message classes can preserve a bounded source contract without preserving binary compatibility with arbitrary packages that expect those hooks. [Generator template][message-template], [validation code][type-support]

`rclrs` is useful for writing Rust clients against an existing ROS installation. Its build script explicitly links `rcl`, `rcl_action`, `rcl_yaml_param_parser`, `rcutils`, `rmw` and `rmw_implementation`; it is not a standalone Rust replacement for them. Its build guide requires ROS plus supporting tooling, and its README warns that the API has no stability guarantee. No Apple Silicon Jazzy runtime was established by this investigation. [rclrs build script][rclrs-build], [building guide][rclrs-guide], [README][rclrs-readme]

### Rust runtime: meaningful progress, still a compatibility project

The inspected `ros2-client` revision documents topics, QoS, services, actions, graph events, parameters, logging and simulated time. Message generation and security remain marked experimental. It uses asynchronous Rust operations rather than Python-style callbacks, so wrapping it does not automatically reproduce `rclpy.spin` or callback groups. [Feature and programming-model documentation][client-readme]

Current source declares version 0.11.0, Rust minimum 1.88, default DDS/Jazzy features, and RustDDS 0.14.1 as a dependency. Its README describes breaking API changes and an experimental Zenoh backend. These are **source-tree observations**, not an assertion that this exact source is a stable published release. Context7 returned older 0.10-era details; the inspected source takes precedence. [Cargo manifest][client-cargo], [README][client-readme]

An upstream interoperability report records Jazzy topic/service/action and some discovery checks, with 12 reported passes. Some server discovery cases explicitly were not asserted. That report concerns an earlier ros2-client/RustDDS revision; it neither validates all Python behavior nor certifies the current source. [Interop report][interop]

There is a macOS CI workflow running cargo tests, and the GitHub API reported a successful [macOS run on 2026-09-30][macos-run]. This is stronger evidence than a platform mention, but its workflow says `macos-latest`, and no exact runner hardware, M4/macOS match, or ROS Jazzy interop on that runner was established. [Workflow definition][client-ci]

RustDDS documents discovery, reliable/best-effort delivery, history and fragmentation. Its checklist also contains unimplemented items, including shared-memory transport, partition/time-based-filter policies and parts of ownership/presentation behavior. Therefore “supports QoS” must be narrowed to tested policies. The runtime should use the higher-level ROS client for ROS graph conventions rather than treating DDS alone as ROS. [RustDDS implementation status][rustdds-readme]

### Python and future-language boundaries

PyO3 can expose a Rust extension to CPython and documents macOS `aarch64-apple-darwin` linking. Its ordinary extension ABI is Python-version-specific; limited-API wheels can cover multiple Python versions with restrictions. Python thread attachment and releasing the GIL around blocking Rust work need deliberate treatment. These facilities establish a possible binding mechanism, not ROS semantics or an application-level scheduling policy. [PyO3 build/distribution guide][pyo3-build], [parallelism guide][pyo3-thread]

Two seams deserve a later choice:

- **In-process:** a narrow owned-handle C ABI, with a Python adapter and future language adapters. The contract must define ownership, callback thread, cancellation, errors and buffer lifetime. Do not make a Rust trait-object layout or Python object identity the public contract.
- **Process protocol:** versioned requests/events with explicit schemas, type identifiers, correlation IDs, capabilities, deadlines and error states. The contract must cover bounded queues, disconnect/restart, stale robot commands, simulation time and message ordering. Transport choice can wait until payload sizes and latency requirements are known.

These are design proposals. ROS itself uses a C middleware boundary to make multiple language clients possible; reusing that existing seam is a third option if C dependencies are accepted. [Middleware design rationale][rmw-design]

For either new seam, keep GPUI views outside the ownership of the simulator clock and student-node executor. Define the first contract in terms of nodes, endpoints, messages, clock and lifecycle, with explicit unsupported capabilities. Deferring another language implementation is compatible with exercising the boundary through language-independent serialized fixtures.

## Distribution and license observations

| Component inspected | Declared license | Planning consequence |
| --- | --- | --- |
| `rclpy`, `geometry_msgs` | Apache-2.0 | Preserve component attribution and applicable notices when redistributing. [rclpy manifest][rclpy-package], [message manifest][geometry-license] |
| `rclrs` | Apache-2.0 | Rust bindings do not remove the licenses of native ROS dependencies. [README][rclrs-readme] |
| `ros2-client`, RustDDS | Apache-2.0 | Dependency and optional-feature inventory is still needed for an application bundle. [client manifest][client-cargo], [RustDDS manifest][rustdds-cargo] |
| PyO3 | MIT OR Apache-2.0 | Binding license is separate from Python and any bundled extensions. [manifest][pyo3-cargo] |
| Fast DDS | Apache-2.0 | Candidate native middleware component. [license][fastdds-license] |
| Cyclone DDS | EPL-2.0 OR EDL-1.0 | Record the selected distribution/license route and exact version. [license][cyclone-license] |
| CPython | PSF license with included historical/component notices | A Rust application running CPython is not an entirely Rust dependency stack. [license][python-license] |

This is a component inventory, not legal clearance for the whole ROS ecosystem. The precise lockfile, bundled native libraries, Python runtime, simulator assets and notices belong in the delivery decision. Native extension/dylib architecture and discovery paths must be checked in a relocated app bundle, rather than relying on the developer's sourced shell. Optional RustDDS security also introduces nontrivial crypto dependencies, including optional OpenSSL; the “pure Rust ROS client” description should not be generalized to every enabled feature. [RustDDS manifest][rustdds-cargo]

## Small feasibility experiments to authorize later

The following are proposed timeboxed investigations; none has been run. They should precede architecture commitment and use pinned source/lockfiles. A supported Ubuntu Jazzy instance may serve as a reference oracle without becoming a dependency of the delivered macOS application.

| Experiment | Minimal artifact and pass criterion | Stop / evidence on failure |
| --- | --- | --- |
| Native Python closure, initial two-hour cap | Minimal arm64 CPython + rclpy + selected RMW + `Twist`, `LaserScan`, `Clock`. Record interpreter, extension and dylib architecture. Run a publisher/subscriber and 10 Hz timer without GUI or Rosetta. | Record the first reproducible build/load failure; do not expand into a full desktop build, OS security changes or a broad fork. |
| Rust wire boundary, initial two-hour cap | One arm64 executable using pinned ros2-client DDS/Jazzy. Exchange Twist/LaserScan/Clock both ways with the reference; inspect graph names and endpoint QoS. Include scan infinities/NaNs and timestamp values. | Fail on wrong fields, discovery, type identity or mismatched expected QoS; do not accept a Rust-to-Rust-only pass. |
| Python facade semantic sketch, initial half-day cap | A disposable contract fixture, not the completed assignment: run unchanged imports and synthetic callbacks against both the reference and proposed facade. Exercise timer, logging, exceptions, init/spin/shutdown. | List each divergence; a facade is viable only with an explicit supported API list. |
| Clock and lifecycle oracle, one-hour cap after either runtime starts | Pause, resume, step, backward reset, startup without `/clock`, Ctrl-C, node destruction, worker restart and UI-disconnect cases. Record expected/reference vs candidate outcomes. | Any uncontrolled command after stop, deadlock or unexplained clock behavior blocks the first-lab claim. |
| Package/launch boundary, one-hour audit after simulator choice | Enumerate actual entry points, launch imports, external executables, package resources and generated interfaces. Attempt only the declared preserved workflow. | Report an unsupported dependency explicitly; direct script execution must not be reported as an unchanged launch-file pass. |
| Distribution smoke, one-hour cap after a candidate exists | Run the artifact from a clean arm64 user environment without a sourced development workspace. Verify imports and runtime dylibs; record download/install size and launch latency. | No compatibility or convenience claim until the artifact works outside the build shell. |

These experiments produce feasibility evidence. Comparative speed claims require a later agreed workload, reference setup and measurements of simulation real-time factor, control latency, UI frame time, CPU and memory; language choice alone establishes none of them.

## Decisions now precise enough for the map

1. May the first native version reuse CPython and the ROS C/C++ core/DDS components, while Rust owns application and simulator code, or must it replace the ROS core immediately?
2. Is the first guarantee unchanged Python **node source**, or does it also include unchanged launch files, package builds and ROS CLI commands? Which observable `rclpy` behavior is required beyond the lab?
3. Must the first version interoperate over ROS wire protocol with classroom/physical robots, or can that be a later acceptance gate? If required, which Jazzy RMW and network environment are the reference?
4. Should each student node run in an independent process, and who owns executor/time semantics across that boundary?
5. Which native-core versus Rust-client experiment should run first, and what failure/time budget triggers reconsideration rather than expanding a port indefinitely?

## Source method

Context7 was queried using `library` then `docs` for ROS 2, PyO3 and RustDDS (which resolved to ros2-client). It supplied useful discovery but mixed Rolling and older library material; the report therefore checks Jazzy branch source and current upstream revisions directly. ROS documentation web pages encountered an access-denial challenge; their official repository sources were read instead. Source links are pinned where practical. Main-branch manifests are observations, not release selection. No unverified build, packaging or performance assertion is promoted to a finding.

[course]: https://github.com/Invimann/robotica-PIA/tree/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo
[rep]: https://github.com/openrobotics/reps/blob/b56cd165e503a59f4165891cc0fd49244b3d4c69/_posts/rep-2000.md
[macos]: https://github.com/ros2/ros2_documentation/blob/0ea463a2b27865c93acc928eccd2276e47c9f71c/source/Installation/Alternatives/macOS-Development-Setup.rst
[rclpy-package]: https://github.com/ros2/rclpy/blob/4e607c09d624debc39a4ae5405680c06d87fac35/rclpy/package.xml
[rclpy-build]: https://github.com/ros2/rclpy/blob/4e607c09d624debc39a4ae5405680c06d87fac35/rclpy/CMakeLists.txt
[type-support]: https://github.com/ros2/rclpy/blob/4e607c09d624debc39a4ae5405680c06d87fac35/rclpy/rclpy/type_support.py
[message-template]: https://github.com/ros2/rosidl_python/blob/fe4e01f2007d3451bf73c0cb334b96a7de759ef2/rosidl_generator_py/resource/_msg.py.em
[time-source]: https://github.com/ros2/rclpy/blob/4e607c09d624debc39a4ae5405680c06d87fac35/rclpy/rclpy/time_source.py
[qos]: https://github.com/ros2/ros2_documentation/blob/0ea463a2b27865c93acc928eccd2276e47c9f71c/source/Concepts/Intermediate/About-Quality-of-Service-Settings.rst
[rmw-design]: https://design.ros2.org/articles/ros_middleware_interface.html
[clock-design]: https://design.ros2.org/articles/clock_and_time.html
[rclrs-readme]: https://github.com/ros2-rust/ros2_rust/blob/3613934248000a760eca9df7401d43a5d2b98ed6/README.md
[rclrs-build]: https://github.com/ros2-rust/ros2_rust/blob/3613934248000a760eca9df7401d43a5d2b98ed6/rclrs/build.rs
[rclrs-guide]: https://github.com/ros2-rust/ros2_rust/blob/3613934248000a760eca9df7401d43a5d2b98ed6/docs/building.md
[client-readme]: https://github.com/atostek/ros2-client/blob/0e0e112fb5bb8332af931b3e973e046445f52799/README.md
[client-cargo]: https://github.com/atostek/ros2-client/blob/0e0e112fb5bb8332af931b3e973e046445f52799/Cargo.toml
[client-ci]: https://github.com/atostek/ros2-client/blob/0e0e112fb5bb8332af931b3e973e046445f52799/.github/workflows/tests-macos.yml
[macos-run]: https://github.com/Atostek/ros2-client/actions/runs/36763103468
[interop]: https://github.com/atostek/ros2-client/blob/0e0e112fb5bb8332af931b3e973e046445f52799/interop/results/report-ros2-client-0.9.0-4-g19c0af7-rustdds-0.13.txt
[rustdds-readme]: https://github.com/jhelovuo/RustDDS/blob/c0769199b41a5d2da3a729a5ee1d630e73d95965/README.md
[rustdds-cargo]: https://github.com/jhelovuo/RustDDS/blob/c0769199b41a5d2da3a729a5ee1d630e73d95965/Cargo.toml
[pyo3-build]: https://github.com/PyO3/pyo3/blob/4045f8d92045fbf55438eb6cae175b853c5835ce/guide/src/building-and-distribution.md
[pyo3-thread]: https://github.com/PyO3/pyo3/blob/4045f8d92045fbf55438eb6cae175b853c5835ce/guide/src/parallelism.md
[pyo3-cargo]: https://github.com/PyO3/pyo3/blob/4045f8d92045fbf55438eb6cae175b853c5835ce/Cargo.toml
[geometry-license]: https://github.com/ros2/common_interfaces/blob/jazzy/geometry_msgs/package.xml
[fastdds-license]: https://github.com/eProsima/Fast-DDS/blob/master/LICENSE
[cyclone-license]: https://github.com/eclipse-cyclonedds/cyclonedds/blob/master/LICENSE
[python-license]: https://github.com/python/cpython/blob/main/LICENSE
