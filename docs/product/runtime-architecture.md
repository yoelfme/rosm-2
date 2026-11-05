# Runtime and extension boundaries

Status: **accepted on 2026-10-15 (workspace date)** under [Choose the runtime, language, simulator, and UI boundaries](https://github.com/yoelfme/rosm-2/issues/7). The user answered “I accept all recommendations” to the architecture, feasibility staging, gates and UX review. This is an architecture contract, not a product validation result. It preserves the [accepted first-release scope](first-release-scope.md).

## Decision and evidence

Build the application, process supervisor, workspace/environment manager, diagnostics and GPUI interface in Rust. Initially reuse native Jazzy client/runtime/type-support dependencies and native Harmonic physics/sensors. Keep those dependency closures outside the GUI process. Use an application-owned visualization camera and interaction model, with a replaceable native rendering worker. Do not implement a new Python ROS API or physics engine in the first release.

The [Python experiment](https://github.com/yoelfme/rosm-2/blob/45eaa2ed5df4f08f779ff9eb05fdaedcc811e2af/experiments/native-feasibility/RESULTS.md) exercised unchanged upstream Python programs and newly generated interfaces with native Jazzy. The [graphics experiment](https://github.com/yoelfme/rosm-2/blob/08d7999828e10db46d5f4c305de04a9326ad68ee/experiments/native-graphics/RESULTS.md) exercised native physics, GPU sensors, live transforms, a separately controlled visualization camera in GPUI, and ordinary Python in the same running world. The user accepted this bounded evidence as sufficient to select the architecture; it does not establish generic asset support, failure supervision, LAN interoperability, distribution, or release performance.

Reimplementing `rclpy`, DDS, or Gazebo behavior before delivering these workflows would make compatibility depend on reproducing mature semantics. Native reuse retains those semantics and accepts a larger dependency/distribution burden. The first release is Rust-owned, not an all-Rust dependency tree. A future replacement must pass the same contracts before a supported capability changes implementation.

## Ownership

| Boundary | Owns | Does not own |
|---|---|---|
| Rust application core | Workspace model, run identity and generation, desired/observed state, configuration, capability registry, diagnostics and history | ROS wire semantics or simulator physics |
| Rust supervisor | Environment activation, argv/cwd, process groups, stdout/stderr, health, ordered stop, owned-child reaping | External processes discovered on the ROS graph |
| Workspace/build adapter | Package discovery, dependency plan, ROS resource paths, colcon invocation, generated interface artifacts, immutable build provenance | Rewriting user packages or silently installing unlisted dependencies |
| Native ROS worker | Upstream `rclpy` introspection, generic messages, parameter/lifecycle/action operations, recording/replay adapters | UI state, automatic external-node mutation, hardcoded robot topics |
| User programs | Their normal language API, executors, timers and ROS interactions | ROSM-2's private application protocol |
| Native simulation worker | Harmonic world state, physics, sensor generation, simulation clock, validated world systems and bridge mappings | User-facing camera or application navigation |
| Native visualization worker | Render scene from declared assets/live transforms; camera, picking, frame production | Physics truth, ROS sensor production, application lifecycle |
| GPUI presentation | Panels, keyboard/input focus, camera intent, selection, diagnostics, render-image presentation | Loading native simulator plugins or blocking on build/render/ROS calls |

The ROS worker is initially a small Python adapter using the selected native Jazzy installation. Replacing this internal adapter with Rust later does not require changing user programs or the UI's protocol. Native simulation/rendering glue may use C++ where required by upstream libraries; keep it narrow and process-isolated.

Create a ROS worker context for each effective runtime lock, ordered workspace overlay/type-support set and ROS domain/discovery configuration. Do not let one global Python interpreter import competing versions of a custom interface package. Workspaces can share an observer only when those identities match. Known schema conflicts in a domain are surfaced and incompatible decoding is refused; an endpoint whose schema identity cannot be established remains explicitly unverified rather than being silently decoded with another project's definitions.

## Workspace and language contracts

Opening a project selects its existing directory. ROSM-2 records application settings outside source files unless the user chooses a portable project configuration. Package discovery reads normal manifests and resource indexes. A dependency plan names package/version/channel, source and binary requirements, disk cost, licenses and unsupported items before execution. Build uses declared colcon arguments and environment overlays. It retains the command, exit status, build logs and content hashes of inputs/outputs.

Existing `ros2 run`, `ros2 launch` and normal shell workflows remain available in an explicitly activated environment. A launch file is a program, not a visual form that ROSM-2 can safely rewrite. The UI lists declared launch arguments and passes overrides; source editing opens the user's editor. Unknown launch arguments or dependencies yield their real errors. Source/build/launch adaptations have separate compatibility records.

Define one internal `RuntimeProvider` contract with operations to resolve an environment, discover packages/entrypoints, build an overlay, describe a launch, start/stop owned processes, and report supported capabilities. Its initial provider is Jazzy/Python 3.12 with Fast DDS. A provider returns structured diagnostics plus original commands/output. This is a local adapter boundary, not a public ABI or universal language framework.

Additional language programs use their upstream ROS interfaces and generated type support, in an environment that supplies the required compiler/runtime. They do not speak the UI protocol. A later C++/Rust client provider reuses package, run and graph models; its build/API compatibility requires its own gates. The initial release does not claim arbitrary local C++ builds or a Python-compatible Rust reimplementation.

## ROS communication and inspection

Use the pinned native Jazzy `rmw_fastrtps_cpp` closure as the initial backend. Ordinary nodes communicate directly over ROS; the application is not their required message relay. ROS domain/discovery configuration is explicit in both UI and CLI. UI introspection is an ordinary participant in that domain. Support for switching the internal middleware backend is deferred; the accepted external peer profile stays Ubuntu 24.04/Jazzy/Fast DDS.

Discover node/topic/service/action names and endpoint type/QoS metadata. Preserve duplicate node names with endpoint/process identifiers where available; do not infer process ownership from a ROS name. A topic with zero observed samples, a missing producer, incompatible QoS, missing type support and a disconnected observer are distinct states. Decoding requires the exact available type support; unavailable types retain visible metadata and an actionable diagnostic. Large images/clouds use bounded sampling and dedicated viewers without blocking generic graph updates.

Subscriptions and history have explicit capacity/drop policies. A dropped UI preview does not change ROS delivery semantics or count as a sensor/recording success. Recording has its own data path and counters. Graph inspection and harmless reads can include external nodes. Parameter writes, lifecycle transitions and action goals to external endpoints require an explicit user operation; Stop Run never terminates them.

## Process and data protocol

Use a versioned, local IPC protocol over a per-session Unix-domain socket or inherited pipe; workers receive only their endpoint and selected environment. The initial protocol is JSON for control/metadata, with out-of-band frame buffers for large images. A handshake declares protocol version, worker role, observation-context ID, optional run ID, supported operations and effective dependency versions. An observation context identifies the selected workspace environment and connected domain independently of any owned run, so graph inspection works when no user program was started by ROSM-2. Reject incompatible majors and missing required capabilities with a visible diagnostic.

Every command includes `request_id`, `context_id`, optional `run_id`, `generation`, operation and validated arguments. Context generations change when environment/domain identity changes; an associated run also has its own reset generation. Every response/event includes correlation, applicable generations, monotonic observation time, optional simulation stamp and origin. Commands resolve to success, failure, cancelled or timed out. Acknowledgement means receipt; state-changing operations succeed only after observed completion. Timeouts must not turn an uncertain world state into an apparent success. Stopping one run does not close the workspace's independent observer or an unrelated recording; starting a recorder creates an owned execution with its own identity even when its publishers are external.

The supervisor owns worker lifetime. Logs are ordered per stream with source/time metadata; cross-process total ordering is not assumed. Heartbeats detect missing workers. On worker exit, pending requests fail and dependent features become unavailable; unrelated runs continue. Do not automatically rerun user programs or repeat external ROS mutations after a crash. Restart creates a new generation after explicit user action.

Native libraries load in a bounded, owned step before workers start (#60). The first load of each Mach-O file costs macOS 0.1 to 0.5 s; a new environment's worker set took 8 to 29 s and the Harmonic server's first world up to 50 s. The step imports what the worker scripts import, in each worker's own environment, and runs each native once. It runs at the end of Install packages and, visible as "Loading native libraries…", before a simulation's coordinator starts its workers. It has its own limit (`warmup::LIMIT`); a failure is named and fails the open. The worker limits (12 s Hello, 10 s native start, first request) count only after it. The coordinator's observer wait adds only the context resolution to the supervisor's Hello budget, which governs (#302).

## Simulation, descriptions and rendering

Load URDF/Xacro and declared SDFormat versions/features through native parsers with a reproducible resource resolver. Derive the visualization entity/asset description from the simulator's resolved authoritative model, including resolved resource URIs, hierarchy and runtime entity creation/removal, plus its versioned live transforms. The viewport must not independently reinterpret source files into a potentially different world. Stable entity IDs map render picking to simulator entities; deletion invalidates selections. Materials, meshes, hierarchy, joint poses and sensor frames must remain consistent with the declared supported scene features. Unsupported materials/assets/plugins produce an explicit diagnostic rather than a fabricated substitute passed off as equivalent.

The simulator owns clock, reset state, contacts, actuation and sensor cameras. Sensor output is tested independently of the viewport. The visualization worker owns a different camera controlled by orbit/pan/zoom/focus/reset input from GPUI. Picking reports entity ID and frame generation so stale picks can be discarded. It never feeds UI camera movement back into sensor extrinsics.

Bridge mappings are explicit entries naming simulator endpoint, ROS endpoint/type, direction, frame policy, units and QoS. Implement the accepted standard message contracts using validated upstream conversions where available; test any new conversion independently. The disposable JSON bridge from the experiment is not a production bridge or proof of `ros_gz_bridge` compatibility. Custom ROS messages remain native ROS interfaces, not automatic arbitrary simulator conversions.

Keep the production bridge paired across the two closures: a Gazebo-side adapter reads native world/sensor data and applies validated command conversions; a ROS-side adapter publishes/subscribes using that run's native type support. Their versioned local protocol declares typed message fields, units, stamps and frames. Images, depth arrays and point clouds use separate leased bulk buffers with declared shape, encoding, length and stride; they do not pass through JSON arrays or the viewport's lossy preview queue. The same rule applies to command traffic in the opposite direction. Per-mapping queue capacity, QoS, backpressure and drop counters are visible and tested. A full reliable queue drops its oldest message, like a ROS KEEP_LAST publisher of its depth, and counts and logs the drop rather than discarding data silently (#311). Recording consumes the ROS message path and reports its own loss; success cannot be inferred from a smooth viewport. A future single-process upstream bridge is an alternative only after its combined native closure is independently qualified.

Initially transport visualization frames in a bounded shared-memory ring with a copied upload into GPUI. A descriptor declares width/height, byte stride, BGRA8 format, color space/alpha convention, sequence, run generation and buffer lease. The producer cannot overwrite a leased buffer. The consumer copies the selected frame into an immutable owned image before releasing the shared-memory lease; GPUI retains that owned image for as long as presentation requires it. Drop superseded preview frames rather than accumulating latency. Keep at most three transport buffers and the documented current/pending GPU images. Resize creates a new size generation and drains old leases; zero-size/hidden views suspend rendering. No disk polling belongs in the product data path.

The experimental copied-frame path demonstrated feasibility, not this ring implementation or the 30 FPS release floor. The first implementation increment must validate synchronization, memory bounds, resize, picking and presentation timing. If copy cost misses the accepted gate, investigate an IOSurface/Metal sharing path behind the same descriptor/lease contract. That optimization must preserve ownership and cannot lower the gate. Changing rendering engines is a separate architecture review if neither path meets the declared workload.

## Run state and control

A run has process state (`starting`, `running`, `stopping`, `stopped`, `failed`) independent of simulation state (`absent`, `initializing`, `running`, `paused`, `resetting`, `failed`). UI desired state and observed state are separate. Managed-node lifecycle and bag replay state are also independent; their transitions never imply the OS process stopped.

Pause sends a world-control request and displays paused only after simulation time is observed stopped. Python stays alive, so wall timers and external IO may still run. Resume confirms time advances. A stalled clock without an acknowledged pause is a fault, not a successful pause. For projects with no simulator, these controls are absent.

Reset applies only to the selected owned simulation run: stop its owned user programs and record completion, stop recording cleanly, advance generation, reset world/time, clear live previews/TF caches and outstanding commands, and leave the simulation paused with programs stopped. Preserve source, previous bag files and logs. Confirm every step or show a failed reset. External publishers remain outside ownership; warn when their traffic can still influence the world and isolate the run using a distinct domain/configuration when requested. A run-generation filter cannot prevent external ROS packets from arriving.

Stop first requests normal launcher shutdown, allowing the launcher to forward signals once. After a recorded deadline, the supervisor escalates to its own surviving process group, verifies exit and reaps workers. Prototype evidence exposed helper survival after exceptional UI termination; production requires an independent supervisor/watchdog and OS-level parent-death/disconnect handling, with injected failure tests. No process-name killing or domain-wide stop is permitted.

## Extension policy and constraints

Ship versioned internal providers and a declared supported capability/feature manifest. Do not promise a stable public plugin ABI in the first release. Simulation executable plugins are allowed only from the validated dependency/profile set; report unsupported ones before running a world. Source projects and launch files execute user code with ordinary user permissions; selecting a directory does not automatically execute it.

Each provider identifies schema/API version, dependency lock, accepted inputs and unsupported operations. New language, simulation, decoder and viewer adapters are separate seams, not one universal plugin interface. A new adapter must supply its own conformance fixtures and cannot silently widen compatibility claims.

## Risks assigned to implementation gates

| Risk | Required resolution before the associated claim |
|---|---|
| Independent Ubuntu host not yet exercised | Run bidirectional standard/custom interactions on the declared LAN topology |
| Fixture-only scene mapping | Load materially different descriptions and validate assets, hierarchy and picking against simulator truth |
| Exceptional worker cleanup | Kill GUI/worker/launcher during startup, operation and reset; verify owned PIDs exit and external peers survive |
| Separate native dependency closures | Build relocatable, signed distribution and validate isolation, clean installation and rollback |
| Frame transfer performance | Measure full input-to-presentation and CPU/GPU memory in fixed workloads; optimize without reducing fidelity |
| Compatibility breadth exceeds experiments | Execute selected package, API/CLI, bag, lifecycle, sensor and tutorial cases with separate ledgers |

These are explicit implementation tasks with acceptance gates. Their results can block a release or force an architecture review; their absence is not an assertion that the product already works.
