# Bounded reset through real native workers

`rosm-supervisor reset-run <selection.json> <new-evidence-directory>` implements
issue 32's CLI/core foundation. It launches the existing native ROS observer,
an ordinary selected ROS program, upstream native `ros2 bag record` with SQLite3,
and a separate native Harmonic worker. It now also accepts a declared custom SDF
world and scene-only execution. Omitting the world preserves the original falling
body fixture. This is native coordinator evidence, not full SDFormat import, a
GUI acceptance pass, viewport restoration, or complete C15/G7 qualification.

The ROS recorder requires the **new** additive closure in
`runtime-inputs/ros-recorder/`, including its own context identity and lock. The
original ROS and Harmonic locks remain unchanged. Build the native adapter as in
[harmonic.md](harmonic.md), then `cargo build --locked --workspace`.

## Selected input and commands

Selection JSON contains absolute `ros_prefix`, `harmonic_prefix`,
`harmonic_native` paths; `domain`; `context_generation`; a nonempty `run_id`;
`program` as an executable/argv array (or empty for no owned program); `record_topics`
(or empty for no dependent recording); and `scope_topics` for
shared command/clock influence. `scripts/check-reset.py` writes a concrete sample
selection. Optional `world` selects an absolute local SDF file; optional `world_name`
asserts its declared name. The SDF must contain exactly one world, whose name uses
ASCII letters, digits or underscores. Reading its metadata does not execute plugins.
Explicit start runs the selected world's actual plugins and local dependencies;
unavailable native assets/plugins fail through the original diagnostics.

By default, reset assertions derive each top-level model's six-value Euler pose in
the world frame. Relative frames, includes, non-default angle units or quaternion
pose syntax require explicit `initial_state` assertions, each with `name`,
`position: [x,y,z]` and normalized `orientation: [x,y,z,w]`. Explicit assertions must
cover every directly declared top-level model. The coordinator does not invent
expanded include transforms or claim full SDFormat frame resolution. All declared
assertions are checked against actual native pose observations after reset. The fixture records `std_msgs/msg/String`; the inspection helper reads
all original serialized records and decodes that selected fixture type. No mock
recorder or ROS API substitutes are used.

Wait for `ready` and use its complete identity in standard `request` frames with
strictly increasing decimal request IDs, an object `arguments`, and
`timeout_ms` between 1 and 60,000. Operations are `observe`, `reset`, `start`, `pause`, and `resume`. Pause/resume
accept empty arguments and complete only after the native service reply and
independent observed clock/statistics confirm the requested state. Pause leaves
owned programs and recording running; it controls world time.
`stop` closes the selected program/recorder cleanly and then the simulation and
observation leases. Startup and all operations are bounded. An acknowledgement
means receipt; only a successful completion confirms state. A running simulation
clock and actual finalized bag are observed independently of worker heartbeat.

`reset` first queries publishers on the selected scope topics. Observed sharing
requires `arguments: {"confirm_external": true}`. Without it, completion reports
`confirmation_required` and no reset mutations occur. Discovery does not grant
process ownership; even publishers with familiar node names remain external or
unknown. The response exposes the scope and explains that continuing DDS packets
can influence a later program. Separate domain/namespace selection provides
isolation; a run generation does not filter arbitrary external DDS traffic.

## Order and state

The coordinator verifies the ordinary native program's graceful exit, then the
native recorder's graceful exit and finalized, inspectable bag. The inspection
compares upstream metadata's count with every record actually read, retaining
original bag files and SHA-256 values. A finalized empty bag is valid; missing or
inconsistent metadata is a failure. The selected recorder disables its write cache
(`--max-cache-size 0`), allowing the harness to look for stored data before
reset. Its live readiness polling opens only a disposable byte copy of the
SQLite file: this is a nonauthoritative hint, not a consistent snapshot, and
copy/read errors are retained. Opening the live file even read-only can lock out
the native recorder's writer. Success still requires the clean-stop upstream
metadata/count/readback above, nonzero finalized records in positive cases, and
an actual external-command callback; no fixed startup sleep proves readiness.
The coordinator cannot advance generation or request
world reset if either prerequisite is unsuccessful.

A selected program may also finish independently of the world. Its adapter keeps
the existing supervisor lease and reports the original child exit record until
reset or stop cleans up that adapter through its original guardian.
`programs_stopped` then becomes
true and `program_exit` retains the exact exit code, whether interruption was
requested, and `completed`, `interrupted` or `failed` outcome. A nonzero ordinary
program result remains visible without terminating the world, observer or active
recording. A later reset/history record preserves that result. Starting another
program requires reset to a new generation; an attempted start in the completed
generation fails without invalidating the simulation. This does not relax worker,
guardian, transport or recorder failure handling.

Requested program interruption accepts exit code zero, Unix signal disposition
`-SIGINT`, or the shell representation `128 + SIGINT` (130). Other requested-stop
failures still prevent reset. Recorder prerequisites remain stricter: an explicitly
requested stop, exit zero, and successful native metadata/readback inspection.

After those stops, it invalidates prior live run data and pending commands,
advances only the owned **run** generation, and sends one correlated
`reset_generation`/`reset_world` control to the Harmonic worker. The selected ROS
context ID and context generation remain separate and unchanged. The guardian
accepts only the exact next generation of the same owned world and blocks other
requests until reset completion. Mismatched old frames remain stale. The ordinary
`advance_generation` control still invalidates and stops; it does not reset.

Harmonic issues one native `WorldControl` with `reset.all=true` and `pause=true`.
Success requires an accepted original service reply, observed time zero, paused
statistics and stable clock for 350 ms, and every declared initial pose restored in native scene observations. The
fixture default derives its 2 m assertion from its SDF instead of hardcoding an
entity name or height. Quaternions accept either equivalent sign; position and
quaternion component errors must be below 1e-6. The sanctioned transition clears historical observations and discards
pre-reset native observations while reset is pending. Unexpected backwards clock
movement outside this transition remains a fault. The [upstream Harmonic reset
API](https://gazebosim.org/api/sim/8/reset_simulation.html) defines the reset-all
request; scene/physics/clock observations establish completion in this fixture.

Successful reset leaves all owned user programs and dependent recording stopped,
and the world paused. A subsequent explicit `start` creates a distinct
`bag-g<generation>` and new native processes before resume. Earlier bags/logs
remain historical. Unrelated contexts, recordings and external processes keep
running. Rejection, deadline, lost worker, or failed stop ends in failed/unknown
state with invalidation and owned cleanup; there is no automatic retry/restart.

## Scene connection and retained history

Ready dependencies identify the selected world, partition, prefix, control adapter
and world hash. `observe`, `start`, `pause`, `resume` and successful `reset` expose
`scene_connection` with `partition`, `world`, `harmonic_prefix`, `harmonic_native`,
`world_path`, `world_sha256`, `initial_state`, authoritative `ros_selection`, and
the exact current `identity`. `ros_selection` is the native observer's resolved
selection, including the recorder-prefix lock, domain, cwd and context generation;
it has no owned run. Bridge and graph consumers must use this environment rather
than a previously selected no-simulation workspace. Owned bridge identity comes
from the separate current coordinator identity. The
coordinator verifies the native handshake against its selected world/partition.
Renderers select their own native adapter and attach to this observed connection;
the physics adapter path is not a renderer. A renderer or typed bridge must discard
old-generation data and reconnect only after the corresponding confirmed identity.

`recording` identifies active status, format, topics and generation. Its current
`bag` is null when no recorder is active; a finalized prior bag is separately marked
historical. `history` contains at most 32 recent generation summaries with evidence
paths; all full original generation records remain as `history-gN.json`. They keep
program exits, finalized bag counts/readback and generation identity. A scene-only
run never creates a fake bag or program role. Reset is permitted with no owned
program/recording, while the same external-influence confirmation remains enforced.
The coordinator bounds output frames at 64 KiB; oversized observations fail visibly.

## Ownership, diagnostics and privacy

Each role uses one independent existing supervisor/guardian/reaper ownership tree.
The coordinator holds their control-pipe leases and never nests ownership tokens
or signals native children directly. Owner or coordinator SIGKILL closes those
leases. The existing authority sends one graceful launcher attempt, then SIGTERM
after five seconds and SIGKILL no earlier than five seconds after TERM, tracking
PID birth identities and descendants. The process adapter forwards the initial
interrupt once, leaving escalation to that authority.

LaunchSpecs cross an initial private stdin frame (`run-private`) before ordinary
controls, using the same buffered reader so no queued bytes are lost. The program
adapter receives execution configuration only through that private launch path;
its complete JSON argument is explicitly redacted from durable metadata. The
coordinator's copied selection omits program arguments. The caller's original
selection remains caller-owned. Native program output is captured unchanged and
may contain what that program chooses to print; the adapter does not echo argv.

Original stdout/stderr, capture indexes, guardian/reaper journals, process
identities, bag metadata and original decoded payloads are retained. Root event
and injection timestamps use host `CLOCK_MONOTONIC`. Native/helper monotonic clock
origins remain distinct and are never compared as a total ordering.

## Reproduce native checks

```sh
export ROSM_RECORDER_PREFIX=/absolute/recorder/.pixi/envs/default
export ROSM_HARMONIC_PREFIX=/absolute/harmonic/.pixi/envs/default
export ROSM_HARMONIC_NATIVE="$PWD/target/harmonic-native/harmonic-native"
cargo test --locked --test reset_contract -- --ignored --nocapture
```

The native test requires these explicit prerequisites and is ignored in portable
Cargo checks. An unavailable native environment is not a pass. Per-case evidence
is retained under fresh directories; `scripts/check-reset.py --help` lists cases.
The matrix uses ROS domains 84/85 and unique Gazebo partitions, requiring those
ROS domains to be reserved for this test. It includes original stop escalation,
service rejection/timeout, native world loss, owner/coordinator SIGKILL,
confirmation, continuing external influence, unrelated contexts/recordings,
stale commands, and a harmless credential-canary regression.

`selected_program_completion_and_interrupt_leave_the_world_owned` additionally
reserves ROS domain 89 and runs `scripts/check-program-lifecycle.py` through the
public coordinator, actual native world and recorder. Its cases retain natural
exit zero and seven, both SIGINT representations, reset and shutdown outcomes,
historical records and strict finalized empty bags. Killing the protocol adapter
itself must still invalidate and clean up the owned run. The portable adapter
regression runs without ROS or Harmonic and checks the actual Python child/status
protocol, retaining every attempt under `target/program-adapter-evidence/`.

Additional Phase 2 checks use the same explicit native prerequisites:

```sh
cargo test --locked -p rosm-runtime --test world_contract
python3 scripts/check-reset.py --case custom_world \
  --binary "$PWD/target/debug/rosm-supervisor" --ros-prefix "$ROSM_RECORDER_PREFIX" \
  --harmonic-prefix "$ROSM_HARMONIC_PREFIX" --native "$ROSM_HARMONIC_NATIVE" \
  --output "$PWD/target/custom-world-new-attempt"
python3 scripts/check-simulation-world.py \
  --binary "$PWD/target/debug/rosm-supervisor" --ros-prefix "$ROSM_RECORDER_PREFIX" \
  --harmonic-prefix "$ROSM_HARMONIC_PREFIX" --native "$ROSM_HARMONIC_NATIVE" \
  --output "$PWD/target/scene-only-new-attempt"
```

The first native case uses a different world/body name and translated/rotated initial
pose, real program/recording, pause/resume, reset, historical bags, stale generations
and independent-peer survival. The second uses static ground plus a dynamic box,
no program or recording, and repeated confirmed resets. These remain scoped native
engineering checks on the selected host; they establish no signing, LAN or fidelity
qualification.
