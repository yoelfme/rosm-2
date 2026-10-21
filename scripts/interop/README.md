# Interoperability fixture self-verification

These ordinary ROS peers prepare I01/I02 and local I06 controls for issue #36. They do not use the application protocol. Local Mac Python/Python and Ubuntu Python/C++ results are separate matrices; neither establishes native Mac ↔ independent Ubuntu LAN interoperability. The full scope and omissions are versioned in `fixtures/interop/inventory.json`.

`fixtures/interop/expected.json` contains independently authored literal payloads and Fibonacci results. Neither producer reads it. The checker compares every field including nested arrays, signed zero, NaN/infinities, integer extrema, UTF-8 strings and the smallest positive float64. The standard String contains a JSON sequence envelope. The complete upstream `example_interfaces` 0.12.1 package is vendored unchanged with its Apache license and source archive hash; the standard String source and license are also retained. Custom type support is generated independently in each runtime; no generated library is transferred between platforms.

Each fresh pair runs both directions, with standard/custom channels concurrently: 10,000 messages per reliable channel at a requested 100 Hz schedule, 100 service calls and 20 goals per interface/direction. Goals include five successes, five cancellations, five rejections and five aborts. Standard Fibonacci uses unique order values to identify requests (6–10 success, 101–105 cancel, −1…−5 reject, −11…−15 abort); generated UUIDs correlate feedback/cancel/result with the accepted goal. Custom operations carry an explicit ID and the complete Packet. Services retain both client and server request/response observations. Original output records each publication/receipt separately and timestamps all events. Observed scheduling jitter is reported, not relabeled as a deterministic 100 Hz network guarantee.

Each Python topic subscription uses its own mutually exclusive callback group to preserve per-publisher delivery order in the capture. Action execution uses a separate reentrant group. Peer discovery is bounded by 10 seconds, operations by 10 seconds, and the pair launcher bounds total lifetime and terminates only its own process groups on timeout. The negative domain controls retain two ready, live sets of endpoints with at least two seconds of overlap, their differing domains and absence of matching peers. Fault controls deliberately corrupt payload, omit a sequence, or return the wrong custom operation ID. They use 50 diagnostic messages and retain ordinary service/action counts; these expected failures never count as full reliable workload passes.

## Reproduce the complete local matrix

Use an existing immutable native ROS prefix and the pinned upstream image. The command creates new task-owned overlays and outputs; it does not modify either base runtime. It runs three fresh-process repetitions in each topology, including all live isolation and intentional-fault controls. No network is enabled in the container. Expect roughly 8–12 minutes.

```sh
export ROSM_INTEROP_NATIVE_PREFIX=/absolute/path/to/locked/native/ros/prefix
export ROSM_INTEROP_IMAGE=sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3
export ROSM_INTEROP_OUTPUT="$PWD/target/interop-evidence/full-NEW"
python3 tests/interop/test_full.py
```

The same public entry point is `python3 scripts/interop/run.py self-verify --native-prefix "$ROSM_INTEROP_NATIVE_PREFIX" --image "$ROSM_INTEROP_IMAGE" --output "$ROSM_INTEROP_OUTPUT"`. `--smoke` runs one short development repetition and marks its output `smoke_only`; it cannot satisfy the full acceptance test. Every output directory must be new. Build failures, peer exceptions, timeouts, nonzero exits and checker failures remain in place. Reruns never replace earlier observations.

`source.json` records the actual Git revision/status, fixture/script hashes, native lock hash and immutable image ID. Per-build provenance records input hashes, host, environment and exact command; colcon retains original compiler/build logs and generated install hashes. Per-pair records include source hashes, PID/command/environment/domain, actual discovered topic endpoints and QoS, service/action names/types, readiness, operation traces, original stderr and exit statuses. Python service QoS is explicitly labeled as the public object's configured profile; C++ records upstream request/response actual QoS readback. Hidden action feedback/status topics appear in graph snapshots. No ambient shell environment or credentials are copied into records.

## Build and launch the same fixtures on independent machines later

Build separately on each machine from the same source revision:

```sh
python3 scripts/interop/build.py --prefix /path/to/selected/ros --output /new/native-overlay
# On Ubuntu with locked upstream Jazzy:
python3 scripts/interop/build.py --prefix /opt/ros/jazzy --output /new/linux-overlay --cpp
```

Start one role per machine within the 10-second discovery window, using the same case and domain. Role `a` is Python and role `b` is the upstream C++ peer; each initiates and serves both directions. `launch.py` has a fixed full workload and writes original output to a new directory.

```sh
python3 scripts/interop/launch.py --prefix /path/to/native/ros --build /new/native-overlay --role a --case lan_trial_1 --domain 90 --discovery-range SUBNET --output /new/mac-trial-1
python3 scripts/interop/launch.py --prefix /opt/ros/jazzy --build /new/linux-overlay --cpp --role b --case lan_trial_1 --domain 90 --discovery-range SUBNET --output /new/linux-trial-1
```

These are execution fixtures for dependent tickets, not a preapproved LAN result. Those tickets must capture independent host identity, addresses/subnet, interfaces, firewall, locks, source/build hashes and all accepted cross-host controls before claiming interoperability. The full I03–I05, best-effort and remaining I06 cases are explicitly unexecuted here.

The rejected C++ client response retains `uuid: null` and an explicit availability note: upstream `async_send_goal` returns a null handle on rejection. The wire response carries acceptance, not an explanatory rejection string. Unique operation IDs and goal payloads still pair each rejection with exactly one server request; the C++ server records its native UUID where available. Rejected goals have no invented result.

Python output uses a 256 KiB text buffer and flushes at non-topic events or at most every 200 ms of topic logging. It never samples or discards records. A final `capture_complete` record contains the preceding record count and logging format/write/lock-wait timings; closing that writer must succeed. The parent closes its file descriptors after child exit and writes stdout/stderr hashes and exit metadata to `capture.json`. Missing/truncated/unsealed output is a machine-readable failure. C++ finalizes stdout explicitly and reports write failure via its process exit.

## Re-evaluate retained captures

A checker correction can be applied to original closed traces without issuing new ROS operations. It creates a new report and hashes every original case member; earlier reports remain unchanged. The fixed counts, three fresh-process repetitions, peer exits, final capture markers, every payload and all operation results are rechecked. This does not convert a missing or shortened workload into a full pass.

```sh
python3 scripts/interop/run.py verify-capture /path/to/original/full-capture --output /new/recheck-report
```

The short 50-message intentional-failure controls report actual timing but do not apply the full reliable workload's cadence check. A delayed first publication can distort that short interval; those controls never qualify reliable throughput. Full 10,000-message channels keep their count/order/payload checks, requested 100 Hz schedule and actual timing. All checker errors are retained, so unrelated failures cannot be hidden behind a truncated expected-fault list.
