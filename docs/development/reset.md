# Bounded reset through real native workers

`rosm-supervisor reset-run <selection.json> <new-evidence-directory>` implements
issue 32's CLI/core foundation. It launches the existing native ROS observer,
an ordinary selected ROS program, upstream native `ros2 bag record` with SQLite3,
and a separate native Harmonic worker. The included world contains a falling body
at initial height 2 m. This is a bounded reset fixture, not generic world import,
a GUI reset flow, viewport restoration, or complete C15/G7 qualification.

The ROS recorder requires the **new** additive closure in
`runtime-inputs/ros-recorder/`, including its own context identity and lock. The
original ROS and Harmonic locks remain unchanged. Build the native adapter as in
[harmonic.md](harmonic.md), then `cargo build --locked --workspace`.

## Selected input and commands

Selection JSON contains absolute `ros_prefix`, `harmonic_prefix`,
`harmonic_native` paths; `domain`; `context_generation`; a nonempty `run_id`;
`program` as an executable/argv array; `record_topics`; and `scope_topics` for
shared command/clock influence. `scripts/check-reset.py` writes a concrete sample
selection. The fixture records `std_msgs/msg/String`; the inspection helper reads
all original serialized records and decodes that selected fixture type. No mock
recorder or ROS API substitutes are used.

Wait for `ready` and use its complete identity in standard `request` frames with
strictly increasing decimal request IDs, an object `arguments`, and
`timeout_ms` between 1 and 60,000. Operations are `observe`, `reset`, and `start`.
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

After those stops, it invalidates prior live run data and pending commands,
advances only the owned **run** generation, and sends one correlated
`reset_generation`/`reset_world` control to the Harmonic worker. The selected ROS
context ID and context generation remain separate and unchanged. The guardian
accepts only the exact next generation of the same owned world and blocks other
requests until reset completion. Mismatched old frames remain stale. The ordinary
`advance_generation` control still invalidates and stops; it does not reset.

Harmonic issues one native `WorldControl` with `reset.all=true` and `pause=true`.
Success requires an accepted original service reply, observed time zero, paused
statistics and stable clock for 350 ms, and the native scene pose restored to
2 m. The sanctioned transition clears historical observations and discards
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

## Ownership, diagnostics and privacy

Each role uses one independent existing supervisor/guardian/reaper ownership tree.
The coordinator holds their control-pipe leases and never nests ownership tokens
or signals native children directly. Owner or coordinator SIGKILL closes those
leases. The existing authority sends one graceful launcher attempt, then SIGTERM
after five seconds and SIGKILL no earlier than two seconds after TERM, tracking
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
