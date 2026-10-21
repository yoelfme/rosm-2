# Native Harmonic control probe

This Phase 1 adapter implements [issue 28](https://github.com/yoelfme/rosm-2/issues/28)
through the existing Rust supervisor. It uses the separate, already-installed
Harmonic closure in `runtime-inputs/harmonic/pixi.lock`. No ROS library enters this
closure or the Rust process. The bounded sanctioned reset extension is documented
in [reset.md](reset.md). This probe does not implement rendering, sensors,
generic world import, a runtime installer, or G4/G5/G7 qualification.

## Build and reproduce

Select an existing native Apple Silicon prefix matching the preserved lock. These
commands read it without installing packages, copying its environment, changing a
global interpreter, or modifying shell profiles. CMake needs Apple command-line
tools and uses the prefix's pinned libraries. Every output directory must be new.

```sh
export ROSM_HARMONIC_PREFIX=/absolute/path/to/existing/harmonic/.pixi/envs/default
export ROSM_HARMONIC_NATIVE="$PWD/target/harmonic-native/harmonic-native"
"$ROSM_HARMONIC_PREFIX/bin/cmake" -S workers/harmonic -B target/harmonic-native -G Ninja \
  -DCMAKE_MAKE_PROGRAM="$ROSM_HARMONIC_PREFIX/bin/ninja" \
  -DCMAKE_PREFIX_PATH="$ROSM_HARMONIC_PREFIX" -DROSM_NATIVE_TESTS=ON
"$ROSM_HARMONIC_PREFIX/bin/cmake" --build target/harmonic-native
cargo build --locked --workspace
cargo test --locked --test harmonic_contract -- --ignored --nocapture
```

The native integration test is explicitly ignored during portable `cargo test`;
that is an unavailable prerequisite, never a native pass. Its explicit invocation
fails if the selected prefix or adapter is missing. The test retains all ten
cases under a fresh `target/harmonic-evidence/test-*` directory. Run one case with:

```sh
python3 scripts/check-harmonic.py --prefix "$ROSM_HARMONIC_PREFIX" \
  --native "$ROSM_HARMONIC_NATIVE" --case external \
  --output target/harmonic-evidence/manual-external-001
```

To operate the probe directly, create an explicit launch and connect the standard
supervisor JSONL control input/output:

```sh
python3 scripts/harmonic-launch.py --prefix "$ROSM_HARMONIC_PREFIX" \
  --native "$ROSM_HARMONIC_NATIVE" --output /tmp/harmonic-launch-001.json \
  --run-id harmonic-control
target/debug/rosm-supervisor run /tmp/harmonic-launch-001.json /tmp/harmonic-evidence-001
```

Wait for `ready`, then submit requests with the launch's complete `identity`, an
increasing decimal `request_id`, `operation` of `observe`, `pause`, or `resume`,
empty-object `arguments`, and a `timeout_ms` up to 60,000. Allow 10 seconds for the
first `observe` during cold startup. `{"type":"stop"}` stops only this owned tree.
EOF also ends ownership. The generated launch has a distinct `GZ_PARTITION` and
loopback `GZ_IP`, no inherited ROS environment, and the exact selected interpreter.

## Observed state and ownership

`worker.py` translates the shared protocol; `harmonic-native` is a small C++
Gazebo Transport adapter. A native `gz sim -s -r` child runs the included SDFormat
1.9 physics-only world. All three processes remain in the guardian's owned group.
The guardian is responsible for crash cleanup, including worker SIGKILL. A stop
reaches each owned process as one SIGINT from the guardian; the worker forwards
SIGINT to its exact child handles only when it stops on its own, then reaps them.
It never searches for a name or independently escalates. The shared
birth-identity cleanup authority alone waits five seconds after that attempt, sends
TERM, waits a full five seconds after actual TERM dispatch, then sends KILL if
needed. Its persisted schedule survives owner, supervisor and guardian death.
Escalation produces an unsuccessful stop and retains the original signal journal;
ordinary child exits also remain in worker diagnostics.

The resistant-child regression runs the actual worker and supervisor against an
explicitly injected native-boundary process plus the real Gazebo server. It does
not claim native transport behavior for that child. It checks requested stop and
SIGKILL of owner, supervisor and guardian, one launcher attempt, actual signal
intervals, matching process birth identities and external-process survival:

```sh
cargo test --locked --test harmonic_contract harmonic_shutdown_uses_shared_escalation_after_owner_loss -- --ignored --nocapture
```

The handshake retains the interpreter/prefix, 267 installed package URL and hash
records matched against the lock, actual selected package versions/builds, native
header versions, world and adapter hashes, partition, identities and capabilities.
The package-record check establishes installed package provenance, not a checksum
of every extracted file or a distributable payload attestation.

Receipt emits `ack`; it does not change observed simulation state. Pause requires
all native response flags (`executed`, service `result`, Boolean `data`), fresh
paused world statistics, and stable independent `/world/rosm_control/clock` and
statistics observations for a 350 ms wall-time window. Resume requires an accepted
response, fresh unpaused statistics and at least two increasing clock samples.
The clock and statistics subscriptions are capped at 50 samples/sec each, with a
256-sample bounded ring. Completion includes the original response fields and up
to 32 confirming observations; complete original samples remain in worker stderr.

Worker health uses wall time every 100 ms, including while paused. A running clock
without progress for one second, or established world statistics absent for one
second, is a fault. It cannot become `paused`. Backwards clock movement requires a
a sanctioned reset generation transition; otherwise it faults this probe. Unexpected clock advancement after a confirmed
pause also faults instead of retaining a false paused state. Unknown or rejected control, timeout, child
exit and stale completion never cause a retry or automatic restart. The worker
reports failure/unknown, closes, and the shared supervisor invalidates live data.
Consumers must stop using cached observations at `invalidated`, retaining them only
as history. A new run is an explicit launch with a new identity/generation.

The original native callback timestamp, worker monotonic observation timestamp,
context/run generations and simulation stamps are retained. Each clock domain is
explicit; timestamps from different processes are not a total order. Native
protobuf replies are preserved as JSON plus explicit Boolean flags (protobuf JSON
omits fields with default values). Native stderr is kept without replacing errors
with a generic success. In this minimal environment Gazebo may report that its
optional HOME-based console log is unavailable; supervisor stderr capture remains
available and this probe does not modify the user's home configuration.

## Failure injection boundary

`rejection` uses a real Gazebo Transport fault service returning a negative service
result on `/rosm_test/reject`; the real world and its independent observations keep
running. A test-only executable wrapper selects that endpoint using the native
adapter's optional service argument. Normal launches always use the selected world
control endpoint. `transport_timeout` selects a nonexistent endpoint and retains
the original native `executed: false` result. `completion_timeout` accepts a real
pause but grants only 150 ms, shorter than the observation requirement.

`stale-worker.py` retains every original real worker frame, then changes only one
completion's run generation at the protocol boundary. The supervisor must report
it stale and let the pending request time out. `stall` SIGSTOPs the exact owned
server; `worker_kill` SIGKILLs the worker with a pending control. `external` starts a
second real simulator in its own session/partition and proves continued clock
advancement after the owned run is stopped. Process inventories and raw commands
are retained. These are bounded C15 foundations, not the full ownership matrix,
independent ROS-peer interoperability, reset, or release-gate evidence.

## Bounded native initialization

The selected payload is validated before native launch. The `harmonic` role has a
12-second initial Hello budget; the native adapter gets at most ten seconds to
report its real transport/message headers after loading and subscription setup.
No world server starts before that native readiness. Stop is checked after payload
validation, throughout the 50 ms readiness polling, before Hello and before server
launch. Child exit and expired initialization fail visibly; cancellation takes the
normal graceful cleanup path. The live heartbeat remains three seconds and all
control/observation deadlines remain unchanged. This separates native dynamic
linking from live health without fabricating readiness or retrying initialization.

`cargo test --locked -p rosm-runtime --test harmonic_contract
harmonic_initialization_is_truthful_bounded_and_cancellable -- --ignored --nocapture`
uses the selected native prefix and executable through an explicit delay wrapper.
It proves eventual real Ready/clock observations, Stop before Ready, and bounded
never-ready failure with confirmed cleanup. The injected delay is a regression
control, not a measurement of normal startup. [Original failures and measurements](../validation/phase2-harmonic-startup.md)
remain distinct from these controlled tests.
