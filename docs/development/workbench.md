# Native development workbench

The source-built `rosm-workbench` application uses GPUI on macOS and the same
[workspace provider](workspaces.md) as `rosm-workspace`. It opens original source
in place and invokes an external editor. The current tested subset is an engineering
workbench; it does not establish the complete ROS or simulation release contract.

Build the workbench and supervisor together using the pinned toolchain:

```sh
cargo build --locked -p rosm-runtime -p rosm-workbench
./target/debug/rosm-workbench /absolute/startup.json
```

Omit the optional startup file to select a workspace, runtime and program through
native file dialogs. Opening a workspace reads manifests; Build explicitly runs its
build system. The preview reserves the next build and selected program's real evidence
paths, identities, argument vector, cwd and selected environment without launching
project code. A program preview becomes available after its generated overlay has
been built. Start program requires a successful build and creates that reviewed owned run.
Cmd-O opens a workspace, Cmd-B builds, Cmd-R starts the selected program and Cmd-.
stops owned execution. Tab/Shift-Tab navigate controls; Return/Space activate them.

A startup selection is ordinary JSON with absolute paths. Optional fields may be
omitted; it is not executable shell configuration:

```json
{
  "workspace": "/absolute/workspace",
  "selection": "/absolute/runtime-selection.json",
  "program": "/absolute/workspace/src/package/program.py",
  "arguments": ["literal argument"],
  "supervisor": "/absolute/rosm-supervisor",
  "evidence_root": "/absolute/private-run-evidence",
  "editor": ["/usr/bin/open", "-t"],
  "repository": "/absolute/rosm-2",
  "scene_native": "/absolute/scene-native",
  "bridge_native": "/absolute/bridge-native",
  "bridge_mappings": "/absolute/mappings.json"
}
```

The development workbench binary is named `rosm-workbench`; the Phase 1 relocatable
launcher retains the separate `rosm` name.

The runtime selection uses the [native observation format](ros-contexts.md).
The supervisor executable defaults to the workbench's sibling binary; evidence
defaults to `.rosm/runs` inside the opened workspace. Worker assets use one selected
root: absolute `startup.repository` first, then absolute `ROSM_REPOSITORY`, then a
checkout beside an ancestor of the executable (or its bundle `Resources` directory).
An invalid explicit root fails without fallback; the working directory and compiler's
checkout path are never used for discovery. Preserve the complete `workers`, `scripts`
and `runtime-inputs` trees when moving a source build, including sibling worker helpers
such as `workers/overlay_integrity.py`. An executable stored outside that layout needs
an explicit root. The same root follows workspace preparation and all nested observer,
simulation, scene and bridge launches, without changing the application's process
environment. This is source-build relocation support, not signed bundle qualification. No hosted CI or Developer ID
credential is required for this development workflow.

Graph and message previews come from a native observer. Select a topic to obtain a
bounded typed sample, including the actual value and source timestamp. Refresh
requests a new graph snapshot. Missing support, no matching producer, malformed
configuration and disconnected workers stay visible. Graph discovery never creates
process-stop authority. Connection identity includes the selected environment,
domain and generation; obsolete observations cannot replace a current connection.
Topic selection also correlates request ID, actual topic and type. When selection
changes during a pending sample, the latest selection is queued and obsolete
successes or failures are discarded. Stop of an ordinary program preserves the
independent workspace observer and external nodes. Stopping an owned simulation
invalidates its simulation-specific observer and clears pending sample correlations.
A full observer request queue defers the latest selected sample until completions
free capacity; observation backpressure never grants or revokes run ownership.

Stop of an owned build or program sends the graceful request first. The supervisor
escalates after a 5 s grace and a 2 s terminate wait, and its cleanup emits the
`stop_escalated` event with the phase `terminate`, `kill` or `unresolved` at each
step, next to the journal records it already writes. The workbench renders each
phase as its own owned-run state: terminate sent, kill sent, and a failed run whose
owned processes are unresolved after kill. A finished update after the unresolved
phase leaves the failed state in place, and the original supervisor reason stays in
the inline diagnostic and the run output.

Runs and Recordings inspect retained executions. An unfinished record reopened from
disk is marked interrupted or unknown, never recovered as a live owned process.
Simulation starting history is flushed before spawning the coordinator, so forced
owner death before Ready remains discoverable. Runs sort by immutable creation time,
newest first across build, program and simulation kinds. Older generated IDs retain
their encoded creation time; records with no known time follow dated records and
sort by ID, with the same deterministic ID tie break for equal times. Recordings show parent run identity
and historical/live context. Historical recording flags are last observations;
they do not claim a currently active recorder or a finalization receipt.
Exact public command/context metadata and original stdout/stderr remain in each
private run directory. User arguments are redacted in durable command metadata.
The on-screen output is a bounded preview; omitted preview lines remain in original
files. Those files currently have no automatic disk quota or rotation.

## Native scene

Build the separate [native scene adapter](scene.md) and select its path with
`scene_native`. Open an explicit simulation configuration in Scene; its coordinator
supplies the actual world, transport partition and current identity. Its ROS context
can differ from the no-simulation workspace context and must be selected from the
coordinator's own observed connection metadata.

The scene worker renders authoritative native entities and transforms into three
fixed shared-memory slots. The GUI receives one latest immutable copied frame; a
producer lease never escapes into the UI. Reset, connection loss and producer death
clear stale pixels. Camera commands run independently from simulation and sensor
cameras. Drag or arrow keys orbit, Shift-drag pans, scroll or +/− zooms, right-click
picks the presented frame, and entity controls focus the application camera.

Pause and Resume report observed native completion. Reset requires a native warning,
stops owned programs/recording, retains historical output and bags, advances the run
generation and leaves the world paused. External ROS nodes continue to exist and can
still influence the shared domain. Starting configured programs after reset is an
explicit action.

The optional typed bridge requires both `bridge_native` and `bridge_mappings`.
Its mapping-only file uses the [versioned bridge format](bridge.md); paths are
absolute, and topics, frames and QoS are explicitly declared. It uses the
coordinator's actual ROS prefix, lock, domain, cwd and current run generation,
independently of the workspace's no-simulation selection. Initial simulation
startup may start the configured bridge. Reset requires each bridge guardian's
atomic cleanup receipt proving two empty owned-process scans, even if the
supervisor exits or is killed; failed cleanup prevents the reset request. Reset leaves the bridge
stopped until a successful explicit Start. Pause/Resume and scene reconnection
do not restart it. Faults and their evidence paths remain visible, and Stop or
controller destruction stops all its bridge, scene, observer and simulation
leases; Stop preserves the independent observer of an ordinary workspace run. External nodes are never acquired through discovery.

Message preview requests use KEEP_LAST depth 1, BEST_EFFORT reliability and
VOLATILE durability. This deliberately lossy live preview can match both reliable
and best-effort publishers; it does not request historical samples or promise
every sensor value. Samples retain declared preview QoS, source timestamps,
verified publisher identity and actual decoded message values.

The public controller rejects late Ready or successful completion after Stop.
Generation invalidation clears pending scene/history updates, and only a
correlated, verified paused-zero reset completion may establish the next
generation. Final stopped history cannot be overwritten active by a late
observation. Measurement snapshots are cloned under the UI mutex; serialization
and disk writes occur after releasing it. Native presentation polls a revision cursor:
unchanged ticks briefly check the mutex without copying the full state. The existing
render cadence continues so the native accessibility bridge can publish painted
labels/bounds and drain queued actions while idle. Published changes, including scene
frames and presentation feedback, advance the revision. Viewport size checks continue
even on unchanged ticks.

Presentation instrumentation retains a bounded sample of consumer-frame receipt to
GPUI paint submission times, with run/sequence identity. This excludes producer
rendering, GPU completion, scanout and sensor latency. It is a measurement hook, not
a passed release performance gate. The native scene tests separately exercise
backpressure, lease saturation, hidden/zero-sized views, resize and producer death.

## Scope

Workspace builds currently support `ament_cmake` and `ament_python` with already
provisioned dependencies and direct Python entrypoints. Full launch, service/action,
parameter/lifecycle, general recording/replay and asset/sensor breadth remain later
roadmap work. The Capabilities view exposes these boundaries. Independent Ubuntu LAN,
scientific fidelity, all release gates and binary-distribution signing remain
separate qualifications.
