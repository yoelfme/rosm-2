# Native development workbench

The source-built workbench, binary `rosm2-app` from the `rosm-workbench` crate, uses GPUI on macOS and the same
[workspace provider](workspaces.md) as `rosm-workspace`. It opens original source
in place and invokes an external editor. The current tested subset is an engineering
workbench; it does not establish the complete ROS or simulation release contract.

Build the workbench and supervisor together using the pinned toolchain:

```sh
cargo build --locked -p rosm-runtime -p rosm-workbench
./target/debug/rosm2-app /absolute/startup.json
```

Omit the optional startup file to select a workspace, runtime and program through
native file dialogs. Opening a workspace reads manifests; Build explicitly runs its
build system. The preview reserves the next build and selected program's real evidence
paths, identities, argument vector, cwd and selected environment without launching
project code. A program preview becomes available after its generated overlay has
been built. Start program requires a successful build and creates that reviewed owned run.
Start program keeps the view that is shown (#251).
Cmd-O (File, Open workspace…) opens a workspace, Cmd-B builds, Cmd-R starts the
selected program and Cmd-. stops a started run, also while a past run is selected in Runs. Cmd-. does nothing while a
simulation is open and not started; Close simulation in the Simulation group closes it, started or not. Cmd-Shift-C (Help, Supported
capabilities…) opens the Supported capabilities modal and Cmd-W closes the window.
The Help menu also lists Keyboard shortcuts and About ROSM-2. Keyboard shortcuts opens an in-window modal with a search
field and the shortcuts by area; the search matches the area, the keys and the action (#355). Cmd-Option-I toggles the Inspector, Cmd-Option-O toggles the
run output, Cmd-0 toggles the sidebar and Cmd-\ opens or closes the split view (see [Layout](#layout)). Cmd-1 to Cmd-5 select
Packages, Graph, Scene, Runs and Recordings in the pane that has focus, with the swap rule of the view tabs. Tab/Shift-Tab navigate controls; Return/Space
activate them.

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
  "harmonic_native": "/absolute/harmonic-native",
  "bridge_native": "/absolute/bridge-native",
  "pixi": "/absolute/pixi"
}
```

`pixi` names the executable an install runs (#121) in place of the login path
lookup described under [Record kinds](#record-kinds); a path that is not a
file is refused like an absent pixi.

`scene_native`, `harmonic_native` and `bridge_native` name the three native
workers. `python3 scripts/build-natives.py` builds them against the
repository's Harmonic prefix (`runtime-inputs/harmonic/.pixi/envs/default`,
installed with `pixi install` when it is absent, or `ROSM_HARMONIC_PREFIX`)
and copies them to `target/debug/scene-native`, `target/debug/harmonic-native`
and `target/debug/bridge-native`, beside `rosm2-app`: the same sibling
convention as the supervisor below. `rosm2 open` fills the three keys from
there (see [open](#open)), so a reader writes no startup file (#236). Each
binary keeps one `LC_RPATH` to the prefix it was built against; a
configuration's `harmonic_prefix` with the same gz versions runs against it
unchanged (the payload identity rule in [harmonic.md](harmonic.md)).

The window binary is named `rosm2-app` since 2026-10-20 (it was `rosm-workbench`, then briefly `rosm2`; validation records before that date use the old names). The bare `rosm2` name is reserved for the command line, which opens this binary with `rosm2 open`, and both read apart from the ROS 2 `ros2` command line. `rosm2-app --help` prints `rosm2-app [startup.json]` and the configuration summary. The Phase 1 relocatable
launcher retains the separate `rosm` name.

The runtime selection uses the [native observation format](ros-contexts.md).
The supervisor executable defaults to the workbench's sibling binary; evidence
defaults to `.rosm/runs` inside the opened workspace. Each successful Build points
the symbolic link `.rosm/install` of the opened workspace at its install space
(#231), so a simulation configuration reaches the workspace's built files, such
as a fetched world or robot description, by a relative path. Worker assets use one selected
root: absolute `startup.repository` first, then absolute `ROSM_REPOSITORY`, then a
checkout beside an ancestor of the executable (or its bundle `Resources` directory).
An invalid explicit root fails without fallback; the working directory and compiler's
checkout path are never used for discovery. Preserve the complete `workers`, `scripts`
and `runtime-inputs` trees when moving a source build, including sibling worker helpers
such as `workers/overlay_integrity.py`. An executable stored outside that layout needs
an explicit root. The same root follows workspace preparation and all nested observer,
simulation, scene and bridge launches, without changing the application's process
environment. At startup the Workbench tab names that root,
`Worker scripts from {root}`: a window built in a worktree whose target
directory sits in another checkout reads that checkout's scripts unless
`ROSM_REPOSITORY` names the worktree (#274). This is source-build relocation support, not signed bundle qualification. No hosted CI or Developer ID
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

A worker that completes a sample or a graph request without success puts one
line in the banner. The outcome is a word from `outcome_word`: `failed`,
`cancelled`, `timed out` or, never shown here, `succeeded` (#111).

| Text | Shown when |
| --- | --- |
| Sample {topic} ({type}): {outcome}: {detail} | The sample of the selected topic completes without success. |
| Observation {outcome}: {detail} | A graph request completes without success. |

Stop of an owned build or program sends the graceful request first. The supervisor
escalates after a 5 s grace and a 5 s terminate wait, and its cleanup emits the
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
newest first across build, program, simulation and install kinds. Older generated IDs retain
their encoded creation time; records with no known time follow dated records and
sort by ID, with the same deterministic ID tie break for equal times. Recordings show parent run identity
and historical/live context. Historical recording flags are last observations;
they do not claim a currently active recorder or a finalization receipt.
Exact public command/context metadata and original stdout/stderr remain in each
private run directory. User arguments are redacted in durable command metadata.
The on-screen output is a bounded preview; omitted preview lines remain in original
files. Those files have no automatic disk quota or rotation: a run record is kept
until the user deletes it (see [Run records](#run-records)).

## Owned-run and world states

The workbench keeps two state machines in `crates/rosm-workbench/src/state.rs`:
`OwnedRun` for the owned build or program and `World` for the simulation world.
A third, `ParameterState`, drives the parameter list of the selected node (see
[Parameters of a selected node](#parameters-of-a-selected-node)), and a fourth,
`LifecycleState`, drives its lifecycle section (see
[Managed lifecycle of a selected node](#managed-lifecycle-of-a-selected-node)).
Each state has one display string from its `display()` function and one tone
from its `tone()` function. `WorkbenchState::status_nodes()` returns the four
status regions with a stable id, the display string as the label and the tone.
The UI renders the command-row status, the Scene-view world status and the
inspector's parameter and lifecycle status from that function only. Each region
is an accessibility static-text node with the id `owned-run-status`,
`world-status`, `parameter-status` or `lifecycle-status` and the display string
as its label, so a state change is announced with the words the sighted user
reads. A test reads this file and checks every display string and tone below
against the code.

Tones map to the visual system tokens in `DESIGN.md` through `Tone::tokens()`:
plain uses `state-settled`, muted uses `state-idle`, amber uses `state-waiting`,
and coral uses `state-fault`. No tone fills its surface: a failure is coral text.
The token module `tokens.rs` resolves each role to its color, and a test checks
the roles and their colors against `DESIGN.md`.

### Owned run

| State | Display string | Tone | Entered when |
| --- | --- | --- | --- |
| Idle | No owned run | muted | Startup, before any build or program request. |
| Building | Building workspace… | plain | Build is requested and accepted. |
| Installing | Installing packages… | plain | Install packages is requested and accepted (#121). |
| Starting | Starting program… | plain | Start program is requested and accepted. |
| Running | Owned program active | plain | The started program is observed. |
| Stopping, graceful | Stopping owned execution… | plain | Stop owned run is pressed while building, starting or running. |
| Stopping, terminate | Stopping owned execution… terminate sent | amber | The supervisor reports the terminate phase after the 5 s grace. |
| Stopping, kill | Stopping owned execution… kill sent | amber | The supervisor reports the kill phase after the 5 s terminate wait. |
| Finished, stopped | {kind} stopped | muted | Stop owned run ended the build, install or program (#111). |
| Finished, exit zero | {kind} exited 0 | muted | The build, install or program ends by itself with exit 0. |
| Finished, other exit | {kind} exited {code} | amber | The build, install or program ends by itself with a nonzero exit. |
| Finished, signal | {kind} ended by signal {number} | amber | A signal the owner did not send ends the build, install or program. |
| Finished, unknown exit | {kind} exited; status unknown | amber | The run ends and no exit code was recorded. |
| Failed, cleanup requested | Failed; owned cleanup requested | coral | The worker connection fails and owned cleanup is requested. |
| Failed, unresolved after kill | Failed; owned processes unresolved after kill | coral | The supervisor reports owned processes still present two seconds after SIGKILL. |

A second Build, Install or Start request while the owned run is Building,
Installing, Starting, Running or Stopping is rejected with
`An owned operation is already active`. An open simulation is not an owned
operation for Build and Start (#193): both work beside it while no owned run
is live (`can_build` is a prepared preview and no active owned run, and the
entry point rows follow the same rule). Install is refused with the same words
while a simulation is open, and Open simulation… is refused with
`Stop the current run before opening a simulation` while a build, an install
or a program is live.

### World

| State | Display string | Tone | Entered when |
| --- | --- | --- | --- |
| NotConfigured | No simulation | muted | No simulation configuration is open. |
| Starting | Waiting for native world observations | plain | A simulation configuration is opened and the coordinator has not reported the world yet. |
| Running | running | plain | The coordinator observes the world with time advancing. |
| Paused | paused | plain | The coordinator observes the world paused, including after an accepted reset. |
| Pending | {operation} requested; awaiting observed completion | plain | Pause, Resume, Reset or Start configured run is sent. |
| Invalidated | Invalidated | amber | The simulation generation is invalidated and stale frames are cleared. |
| Stopped | Simulation stopped | muted | The coordinator exits or Stop ends the simulation. |
| Failed | {operation} failed: {reason} | coral | A request is rejected or fails, or a reset completion is not paused at time zero with the generation advanced by one. |

The `{operation}` placeholder is the request name: `pause`, `resume`, `reset` or
`start`. A failed state keeps its original reason in the inline diagnostic and the
run output next to the state.

The launch bar's `sim` and `wall` values are the world's `simulation_ns` and
`last_clock_observed_ns` from the latest coordinator completion; while the
world is Running, the `/clock` stamp on every observer envelope advances the
`sim` value (`WorkbenchState::observe_clock`, #222). The supervisor and the
guardian pass the worker's stamp on with each event they relay (#260); the
observer's heartbeats are not relayed, so the value moves with its events,
at least with the graph refresh every 2 s. The `wall` value advances with it,
by the observer's own clock from its first stamp after the completion (#269).
A paused world keeps the completion's values. Run output lines are stamped from the same clock.

### Guards

`can_stop` is true when no historical run is selected, `can_close_simulation` is
false, and the owned run is
Building, Starting or Running, or the world is live (Starting, Running, Paused,
Pending, Invalidated or Failed). `is_busy` is true when the owned run is Building,
Starting, Running or Stopping, or the world is live. An Invalidated world is live
because every reset invalidates the previous generation before it completes, and
the coordinator keeps running until it reports Stopped or exits. `can_start_simulation` is true when the
world is Paused, the owned run is not Building, Starting, Running or Stopping, no
historical run is selected, and the scene reports the world paused, programs
stopped and recording inactive. That is a simulation that is open and not
started. Open simulation… leaves the world paused with nothing started, so
this is the state right after Open simulation… and again after Reset world…
(#178, #193). In that state Start
program starts the entry point selected in Packages beside the simulation
(see [Start program with a simulation open](#start-program-with-a-simulation-open)),
`can_stop` is false. Close simulation shows while a simulation is open and
no build, install or program runs (`can_close_simulation`), started or not
(#259); Stop owned run shows only while a build, an install or a program runs
(`stop_owned_run_shown`), so the two never show together. Close simulation
closes the simulation through the same Stop command, with no confirmation and
no shortcut.

History records in Runs keep their own status strings, such as
`interrupted or outcome unknown` for a record whose outcome was lost. The owned-run
display describes the live run only.

## Parameters of a selected node

The Graph view renders each node as a selectable row, with its ownership
text kept on the row and in the inspector (#79). The text is
`owned by the launch run, {process}` when the live launch run's description
expects that full node name from that process, and
`owned by the simulation, helper {name}` when a helper of the open
simulation's configuration declares that full name as its `node`,
`owned by ROSM-2, bridge` for the typed bridge's own node (#182),
`owned by the simulation, recorder` for `/rosbag2_recorder` while the open
simulation's recording is active (#269), and
`external or unknown ownership` for every other node (#132). For an
unattributed node, the inspector lists each process of the live launch run,
and each helper of the open simulation, that has no expected node name as
`{process}, node name decided at runtime`, because such a process can own a
node that the workbench cannot name. The Reset dialog lists the external
nodes only; a helper's node and the bridge's node are owned by the lease the
reset keeps.
Selecting a node clears the selected topic, and selecting a topic clears the
selected node. The selected node lives in the workbench state as
`parameters.node`, because the backend correlates every result against it. The
inspector shows the node's parameter list: each parameter name, its declared
type, its last read value with the time it was read, and a last result word.
Get and Set are explicit user actions. Nothing is read or written without one.
Parameter operations on an external node are explicit operations and never
process authority.

The state machine is `ParameterState` in `crates/rosm-workbench/src/state.rs`,
with the transition table in `Parameters::apply` and the strings in
`ParameterState::display`. The status region has the id `parameter-status`. A
test reads this section and checks every row against the code.

| State | Display string | Tone | Entered when |
| --- | --- | --- | --- |
| NoSelection | Select a node to inspect its parameters | muted | No node is selected, the observer disconnects or the context is invalidated. |
| Listing | Listing parameters… | plain | A node is selected or List parameters is pressed. |
| Listed | {count} parameters | plain | The worker lists the names and declared types, and after every completed Get. |
| Getting | Getting {count} values… | plain | Get or Get all is pressed. |
| Setting | Setting {name}… | plain | Set is pressed for one parameter. |
| SettingAtomically | Setting {count} parameters atomically… | plain | Set marked atomically is pressed. |
| Set | {name} set | plain | The node accepts the single value. |
| SetAll | {count} parameters set | plain | The node accepts the atomic set. |
| Rejected | {name} rejected: {reason} | amber | The node refuses the single value with its own reason. |
| AtomicRejected | Atomic update rejected: {reason}. No value changed | amber | The node refuses the atomic set. Every row of the request reads `unchanged`. |
| TimedOut | {operation} timed out. Values unknown | amber | The worker or the supervisor reports the request as timed out. |
| Failed | {operation} failed: {reason} | coral | The worker reports a failure or the supervisor rejects the request. |

The `{operation}` placeholder is the operation word: `List`, `Get`, `Set` or
`Atomic set`. The protocol request names are `list_parameters`,
`get_parameters`, `set_parameters` and `set_parameters_atomically`. The worker
declares them in its hello, and the supervisor requires them, so a worker that
lacks them fails the existing handshake check with the existing diagnostic.

One request is in flight per selected node. A second request while one is
pending is refused with `A parameter operation is already pending`. The backend
correlates each completion with the request id and the selected node. A
completion for another node, an older request or a disconnected context is
discarded. A timeout follows the existing protocol rule: the request is
reported as timed out with the unknown-state detail, and the rows of that
request return to `not read` until the next Get, because the node's state is
unknown.

The observer runs parameter and lifecycle requests beside its other work
(#304). A node that does not answer delays only its own requests, each for at
most 8 s from its arrival; a graph, a sample and another node's request do
not wait for it. The requests to one node run in their arrival order.
`scripts/check-parameters.py` checks this with a peer whose parameter
services never answer.

Each row carries one result word: `not read` before any Get and after a
timeout, `read` after a Get, `unchanged` after a rejected atomic set, `set`
after an accepted set, and `rejected: {reason}` after a refused single set or
a refused parse. A rejected atomic set keeps the last read value of every row.
A refused parse marks only that row. Each result names the endpoint that
answered: the node, the parameter service and the worker's observation stamp,
as `{node}, {service}, observed at {ns} ns`. Arrays are shown as a bounded
preview of 32 elements and strings as 1024 characters, followed by
`… {omitted} more omitted`.

The inspector holds one single-line text field for the value. It is the first
text field in the workbench and is built on the GPUI input handler; the
arguments field of the Program picker reuses it (#89). It follows
macOS text conventions: Left, Right, Shift-Left, Shift-Right, Home, End,
Backspace, Delete, Cmd-A, Cmd-C, Cmd-V and Cmd-X. Return sets the selected
parameter. While the field is focused, Cmd-O, Cmd-B, Cmd-R and Cmd-. take no
robot action. Tab leaves the field. The field edits the parameter whose row was
selected last. Its text is parsed as the parameter's declared type. A `{type}:`
prefix such as `integer: 3` sends another type on purpose, so the node's own
type error can be observed. A text that does not parse as the chosen type is
refused under the value field with `{name}: value is not a {type}` and nothing is
sent. `Mark for atomic set` keeps the field text for the selected row, and
`Set marked atomically` sends every marked value in one request. The
accessibility node of the field has the id `parameter-value`.

## Managed lifecycle of a selected node

The inspector of a selected node has a lifecycle section under the node name
and the process status line (#81). The section shows whether the node is
managed, its current lifecycle state, the transitions it offers now, the
requested result and the observed result as separate fields, and the endpoint
that answered. Each transition is one explicit action. Refresh lifecycle reads
the state and the transitions again without a transition. The selected node is
the one selection of the Graph view: `lifecycle.node` is the same node as
`parameters.node`, and both sections are driven by it.

Lifecycle state is shown apart from process status and neither is derived from
the other. The process status line reads `external or unknown ownership` for
every node that the live launch run's description does not expect. The graph
reports node names and namespaces only, and the supervisor's owned-process
inventory holds process identities and no node names, so the only evidence
that ties a discovered node to the owned run is an expected full node name of
the live launch run (#132); the workbench never claims any other node as its
own. The owned-run display string is
shown in the command row only. A lifecycle transition on an external node is
an explicit operation with the ownership words kept next to the actions. Stop
owned run and Reset send no lifecycle request to any node.

The state machine is `LifecycleState` in `crates/rosm-workbench/src/state.rs`,
with the transition table in `Lifecycle::apply` and the strings in
`LifecycleState::display`. The table returns the follow-up operation the
backend sends next for the same node. The status region has the id
`lifecycle-status`. A test reads this section and checks every row against the
code.

| State | Display string | Tone | Entered when |
| --- | --- | --- | --- |
| NoSelection | Select a node to inspect its lifecycle | muted | No node is selected, the observer disconnects or the context is invalidated. |
| Discovering | Discovering lifecycle… | plain | A node is selected or Refresh lifecycle is pressed, until the state and the transitions are read. |
| NotManaged | Not a managed node | muted | The node offers no lifecycle services. No state is made up. |
| Ready | {state} | plain | The state and the transitions are read. The word is the node's own label. |
| Transitioning | {transition} requested | plain | A transition action is pressed and the change request is in flight. |
| Observing | {transition} {accepted or rejected}. reading state… | plain | The node answered the change and the read-back is in flight. |
| Accepted | {transition} accepted. observed {state} | plain | The node accepted and the read-back answered. The observed word stays even when it is not the goal state. |
| Rejected | {transition} rejected. observed {state} | amber | The node rejected and the read-back answered. It stays until the next transition request or Refresh lifecycle. |
| Unreachable | {transition} {accepted or rejected}. node unreachable: {reason} | amber | The read-back finds no node. A node that exited is never shown as a successful shutdown. |
| TimedOut | {transition} timed out. State unknown | amber | The change or the read-back does not answer in time. A timeout is never a success. |
| Failed | {operation} failed: {reason} | coral | The worker reports a failure, the supervisor rejects the request, or a read during discovery finds no node or times out. |

The `{state}` placeholder is the node's own label. The upstream primary states
are `unconfigured`, `inactive`, `active` and `finalized`. The upstream
transition states are `configuring`, `cleaningup`, `shuttingdown`,
`activating`, `deactivating` and `errorprocessing`. The workbench shows the
label the node reports and never maps it to another word. Finalized is an
observation: it is shown only when the node reports it. The `{transition}`
placeholder is the transition label the node offered, such as `configure`. The
`{operation}` placeholder is the operation word: `Get state`,
`Get available transitions` or `Change state`. The protocol request names are
`get_lifecycle_state`, `get_available_transitions` and
`change_lifecycle_state`. The worker declares them in its hello, and the
supervisor requires them, so a worker that lacks them fails the existing
handshake check with the existing diagnostic.

The three fields are current state, requested and observed. The current state
is the label the node reported last, or unknown after a timeout or an
unreachable read-back. The requested field reads `{transition} requested`,
`{transition} accepted`, `{transition} rejected` or `{transition} timed out`,
with the goal state the node reported when it offered the transition next to
it, so a callback that failed after acceptance is readable as the gap between
the goal and the observed word. The observed field reads `reading state…`
until the read-back answers, then `{state}`, `node unreachable: {reason}` or
`State unknown`. The two fields are separate values and are never merged into
one word. Each result names the endpoint that answered: the node, the
lifecycle service and the worker's observation stamp, as
`{node}, {service}, observed at {ns} ns`.

Selecting a node sends list parameters and get state. The backend checks both
tables on a copy, sends both requests, and only then applies the selection. A
request the client cannot send changes nothing: both sections keep the previous
selection and the diagnostic shows the send error. A managed answer to get
state is followed by get available transitions, and the section is Ready once
both answered. A
transition request is one change state operation. After the change answers,
the backend sends a get state request for the same node and shows its result
in the observed field, then reads the transitions again because the offered
set depends on the state. One request is in flight per selected node. A second
request while one is pending is refused with
`A lifecycle operation is already pending`. The backend correlates each
completion with the request id and the selected node. A completion for another
node, an older request or a disconnected context is discarded. Disconnect and
invalidation clear the node selection and every lifecycle field.

The worker answers each operation through the node's standard lifecycle
services with upstream rclpy service clients. A node is managed when its
`get_state` and `change_state` services are present in the graph. The worker
reports `not managed` as a successful result with that word, not as a failure.
A node absent from the graph is reported unreachable with the reason. A
service that does not answer by the deadline is reported as timed out with the
unknown-state detail.

## Run records

A run record is the retained evidence of one run: the folder under the runs
directory with its generations, logs, journals and the bags it recorded
([ADR 0003](../adr/0003-run-record-retention.md)). The runs directory is the
explicit `evidence_root`, or `.rosm/runs` under the open workspace. No record is
deleted automatically, by count, by age or by size. The view lists the newest
`LISTED_RECORDS` (100) records; when the loader read more, one line under the
Runs heading says `{count} older records not listed`, and those folders stay
on disk until they are deleted by hand. The code lives in
`crates/rosm-workbench/src/run_record.rs` (#80). The view builds its strings
through that module and a test reads this section, so the strings below are a
contract.

### Record kinds

Every record folder is named `{kind}-{unix_ns}-{sequence}` and its
`workbench-run.json` index carries the `kind`. The Runs view row is the same
for every kind but `console` and `launch`, whose rows name the kind.

The status of a finished record comes from `finished_status`, the same words
for every kind and for the owned status line (#111):

| Status | Shown when |
| --- | --- |
| stopped | The owner asked for the stop: Stop owned run, or Close session for a console. |
| exited {code} | The run ended by itself with that exit code. |
| ended by signal {number} | A signal the owner did not send ended the run. |
| exited; status unknown | The run ended and no exit code was recorded. |

| Kind | Started by | Folder holds |
| --- | --- | --- |
| build | Build workspace | the colcon build (`build/`, `install/`, `colcon-log/`), the logs and `built-context.json` after a zero exit. |
| run | Start program | the program's logs and ROS logs, and `nodes.jsonl` (`PROGRAM_NODES_FILE`): one JSON string per line, the fully qualified name of each node the program's own process created, which the window reads to own those nodes; its arguments are redacted in the public command. |
| simulation | Open simulation… | the coordinator's evidence, `coordinator/processes/{name}-g{generation}/` with each helper's `stdout.log`, `stderr.log` and `exit.json` (#201, [reset.md](reset.md)), and the bags it recorded. Opened, live or historical, it lists one row per helper first, `{name}-g{generation}, exit {code}` or `{name}-g{generation}, no exit recorded`, through `process_exits` like a launch record, then the tail of `coordinator/harmonic/worker.stderr` and of each helper's `stdout.log` and `stderr.log`, each named by its path under the record; it has no program log pair, so no missing-log line (#182). |
| launch | Start program on a launch file (#131, see [Launch run](#launch-run)) | the merged `stdout.log`, `processes/{name}/` with each process's `stdout.log`, `stderr.log` and `exit.json`, the run's `exit.json`, and the description in `supervisor/launch.json`; its arguments are redacted in the public command. |
| console | the Terminal tab's new session | `console.log` and `console.index.jsonl` (see [Console session](#console-session)). |
| install | `Command::Install` (#121, #140): `pixi install` on the `pixi.toml` beside the selected `runtime.json`, with no ROS context | the merged `stdout.log` with the pixi output after the `[pixi] ` prefix, `processes/pixi/` with its `stdout.log`, `stderr.log` and `exit.json`, the run's `exit.json`, `command.json` with the pixi executable and the manifest folder as its working directory, and the index with the exit status, the manifest path in its `manifest` field and an identity whose context reads `no context`. |

An install is an owned operation like a build: the owned-run table enters
Installing, Stop ends it, and a second Build, Install or Start is refused with
`An owned operation is already active`. The live index reads `installing`,
which a reopen marks `interrupted or outcome unknown` like `building`.
`rosm_workspace::start_install` hands the install to the supervisor as a
one-process run that the supervisor starts itself, as it starts the processes
of a launch run (ADR 0005). The run has no ROS context: it needs no prepared
workspace, no runtime prefix and no prefix Python, so the first install of a
workspace environment works before its prefix exists (#140). It needs only
the manifest beside the selection and pixi. The run has the manifest's folder
as working directory and the window's inherited names (`HOME`, `USER`, the
locale and the temporary directory) as its environment, with pixi's own folder
first on `PATH`. The pixi executable comes from the startup file's `pixi`, or
else it is the first `pixi` on the `PATH` of the person's login shell
(`console::login_path`: `SHELL` run as an interactive login shell, the way the
console session resolves it, so a profile that adds `~/.pixi/bin` counts; a
shell that has not printed within `console::LOGIN_SHELL_TIMEOUT`, five seconds,
is killed and counts as no pixi, so a blocking profile never stalls the
backend thread). The
record's compression, delete and ordering rules are the build record's. After
an install with exit 0 whose lock digest changed
(`PreparedWorkspace::lock_changed`), the workspace is prepared again and the
graph is disconnected with the runtime-changed banner.

| Text | Shown when |
| --- | --- |
| pixi not found on the path | Install is requested and no `pixi` file is on the login path, or the startup's `pixi` is not a file. Nothing is started. |
| No pixi.toml beside the selected runtime | Install is requested and the folder of the selected `runtime.json` holds no `pixi.toml`. |
| Install evidence: {path} | Log line: the install started; the path is the record folder. |
| Runtime changed; connect graph explicitly | A new runtime is selected, or an install with exit 0 rewrote the selected lock. The graph is connected again on purpose. |

### Stored size

The backend computes the stored size of each record when it loads the history
and again after a delete or a compression. It walks the record folder on the
backend thread without following symbolic links and sums the regular file
sizes. The number of bytes is stored on the record as `size_bytes`. The Runs
view row reads `{id}, {status}, {size}`. A record of kind `console`, the
record of a console session (#101), reads
`{id}, console, {status}, {size}`, so a recorded shell is told from a
run at a glance; `run_row` in `crates/rosm-workbench/src/run_record.rs` is the
one place both rows are built. The size is formatted in units
of 1024 as `{n} bytes`, `{n.n} KB`, `{n.n} MB` or `{n.n} GB` with one decimal.
A folder that cannot be walked gives no size and the row ends with
`size unknown`. A read error is never shown as zero bytes.

### Arguments of a selected record

Under `Historical {id}` the Runs view shows the arguments the selected
record ran with (#90). `public_arguments` in
`crates/rosm-workbench/src/run_record.rs` reads the vector from the record's
command metadata: the `args` of a run record's `command` after the program
prefix (`rosm_workspace::PROGRAM_ARGUMENTS_START`), each one as the record
keeps it, so an argument the record redacted stays `<redacted>`. A record of
another kind, or one without command metadata, such as a run interrupted
before it finished, has no arguments. `arguments_line` builds the line with
`join_arguments` in `crates/rosm-workbench/src/state.rs`, the one quoter the
arguments field prefill uses too, so the view and the tests read one source
and the two call sites cannot drift.

| Text | Shown when |
| --- | --- |
| Arguments: {argv} | The line under the header of the selected historical record. `{argv}` is the public vector joined by one space. An argument that holds whitespace, a quote or a backslash, and an empty argument, is single-quoted with a single quote inside written as `'\''`, so the line splits back into the same vector when it is copied into the arguments field. Anything else, `<redacted>` included, is written as it is. |
| No arguments | The line when the vector is empty: the run had no arguments, the record is not a run, or the record has no command metadata. The same words as the placeholder of the arguments field. |

### Delete run record

| Text | Shown when |
| --- | --- |
| Delete run record… | The button under the selected historical record in the Runs view. It is enabled only when the selected record is historical and its compression mark is not `started`. |
| Delete this run record? | The title of the native confirmation dialog, at warning level. |
| Run record {id} | The first line of the dialog body. |
| Stored size: {size} | The second line of the dialog body. |
| Bags inside this record are deleted: {names} | The third line. The names are the file names of the bag references whose path is inside the record folder, or `none`. |
| Bags referenced outside this record stay in place: {names} | The fourth line. Every other bag reference, or `none`. |
| Cancel | The first dialog button. It leaves the record untouched. |
| Delete run record | The second dialog button. It sends the delete command. |
| A live run cannot be deleted | The refusal when the id belongs to the active owned operation or the active simulation. A record restored as `interrupted or outcome unknown` is historical and can be deleted. |
| A build record in use by the live run cannot be deleted | The refusal when the id belongs to the build record whose install overlay the live owned program imports from. The button is disabled for that record while the program runs, and the delete is available again once the program finishes. |
| Run record is still being compressed | The refusal while the record's compression pass is running. The delete is available again once the size updates. |
| Run record {id} is not a folder directly inside the runs directory | The refusal when the id is not the name of a directory that is a direct child of the runs directory. |
| Delete run record failed: {error} | The original error shown under the selected record after a refused or failed delete. |

The dialog is a native AppKit sheet. AppKit publishes it in the accessibility
tree as an `AXSheet` of the window, with the title and the body as static text
and both buttons pressable, so a screen reader reads and answers it (#107).

The bag references come from the record's `bags` field: the `bag` and
`historical_bag.path` of `current` and `last_observed`, and the `bag` of each
entry in `previous`. The delete command resolves the id to a direct child of the
runs directory whose name equals the id and which is a directory, not a link,
and refuses anything else. It removes that folder recursively. A symbolic link
inside the folder is removed as a link and never followed. No path outside the
folder is touched. After the delete the backend clears the historical selection
when it pointed at the deleted record, drops the retained build overlay when it
lived in the deleted folder, and reloads the history.

### Compression

When a record becomes historical the backend compresses it once, on a
background thread: when an owned operation finishes, when a simulation stops,
and once at reopen for a record first seen historical without a complete mark.
Compression never runs for a live record. A history reload skips the live
record and keeps its row as published, so a delete of another record while a
run is live never marks the live record historical and never compresses it. The
record carries a compression mark
in `compression.json` inside its folder, mirrored on the record as
`compression`, with the states `started`, `complete` and `partial` with a
reason. The mark is written before the first file is rewritten and updated at
the end. A record with a `complete` or `partial` mark is never compressed
again. A record with a `started` mark at reopen is resumed: files already
compressed are skipped and files still plain are compressed. A folder with
nothing to rewrite takes its `complete` mark at load without a thread.

| Files | Treatment |
| --- | --- |
| Every `.log` and `.jsonl` file: `stdout.log`, `stderr.log`, `events.jsonl`, the `supervisor.jsonl`, `guardian.jsonl` and `reaper.jsonl` journals, `reset.jsonl` and `worker.stdout.jsonl`, and the `console.log` and `console.index.jsonl` of a console record. Every file under a `colcon-log` or `ros-logs` folder. | zstd. Each file is written next to the original with the `.zst` suffix, synced, and only then is the original removed. |
| `*.mcap` inside the record folder | MCAP native chunk compression with zstd, the compression the MCAP format defines. Schemas, channels, messages, timestamps, metadata and attachment records and the summary section are preserved. The `metadata.yaml` next to the bag is untouched. The bag is streamed one chunk at a time and never loaded whole. The rewrite goes to a temporary `.rewrite` file in the same folder, is synced and reopened once, and only then replaces the original. A file whose chunks are all compressed already is left alone. |
| `*.db3` SQLite3 bags, `workbench-run.json`, `exit.json`, `cleanup.json`, `context.json`, `command.json`, `operation.json`, `launch.json`, `built-context.json`, the `build` and `install` folders, and every symbolic link | Not touched. The install folder is the overlay Start uses. |
| A file that does not parse | Left as recorded. The mark says `partial` with the file name and the reason. |

A bag referenced from outside the record folder is never rewritten, because
only files inside the folder are visited. Every reader of a log or journal in
the workbench accepts the plain file and the `.zst` file and picks whichever
exists: `run_record::read_text` and `run_record::read_tail` are that reader,
and the historical run output under the selected record is the last 64 KiB of
each log read through it. For a console record the preview is the last 64 KiB
of `console.log` read through the same reader and passed through
`strip_escapes` in `crates/rosm-workbench/src/console.rs`, under the heading
`console.log (escape sequences stripped):`; a console record has no command
metadata, so its arguments line reads `No arguments`. The size shown in the
Runs view updates when a record's compression finishes.

The compression uses two vetted crates and no custom container or format:
`zstd` 0.14.3, the binding to the reference zstd library, and `mcap` 0.26.0,
the Foxglove MCAP reader and writer, with its `zstd` feature and without
`lz4`. `ros2 bag info` and `ros2 bag play` open every compressed bag. The
native test `ros2_bag_info_and_play_open_a_compressed_mcap_bag` in
`crates/rosm-workbench/tests/native_bags.rs` checks that with the pinned
runtime and is ignored without `ROSM_NATIVE_PREFIX`.

## Peer views and the Supported capabilities modal

The center tab row holds five peer views in this order: Packages, Graph, Scene,
Runs and Recordings. `View::ALL` in `crates/rosm-workbench/src/state.rs` is that
list. The default view is Packages and a historical run opens Runs.

Capabilities is not a peer view. The Help menu item "Supported capabilities…"
(Cmd-Shift-C) opens the one in-window modal (#145) over a 60% `deep` scrim: a
panel with the title, the environment name (mono, muted) and a Capability,
Status, Notes table, then Close. The modal is at most 860 px wide (92% of the
window) and 80% of the window height, and it scrolls. The table is fixed per
build and lives in one list, `CAPABILITIES` in the state module, as rows of
capability name, status word and notes. The status word is `supported`,
`partial` or `viewer planned` (amber) or `deferred` (muted). The modal renders
that list and a pure test reads the same list, so the content cannot drift. The
modal has no control that acts on the workspace, and the scrim takes every click.

`ModalState` in the state module records which modal is open and the control
that had focus when it opened. Opening the modal moves keyboard focus to Close.
Close and Escape close it and return focus to that control, or to the window
when the modal opened from the menu bar. The accessibility bridge has a dialog
role (an `AXGroup` with the `AXDialog` subrole) labelled by the title. While the
modal is open only its nodes, whose ids start with `modal`, reach AppKit and the
Tab cycle, so VoiceOver and Tab cannot move behind it.
`capabilities_modal_nodes` in the accessibility module lists those nodes, and
the window paints one node per entry. Since the Terminal tab (#99), the row
"Services and actions in the UI" reads
"Available through the Terminal tab with rosm2. No typed caller in this increment."
because `rosm2 service call` and `rosm2 action send_goal` run in the console
session, and a typed caller in the window is the next decision on the map.

## Graph diagram

The Graph view draws the wiring between nodes and topics (#167, spec #164).
`WorkbenchState::diagram` in `crates/rosm-workbench/src/views.rs` builds it
from discovery, the one selection, the scope and the zoom factor, and the
window draws only what it returns. Each node and each topic is one box.
Each publisher gives one edge from its node to the topic, and each subscriber
gives one edge from the topic to its node. Edge direction comes only from
these endpoints, never from the position of a box. Boxes are placed in
longest-path layers from left to right. An edge that closes a cycle is a
return path along a lower row, from right to left.

*Around the selection* (the default) draws the selected node, or the
publishers and subscribers of the selected topic, then their topics and the
other endpoints of those topics. It never draws `/rosout` and
`/parameter_events`, except when one of them is the selected topic.
*All topics* draws the whole domain and stops at 60 boxes. The header names
the topics that are not drawn and has `Show all topics`. A node box shows the
ownership tag with `run <n>, <state>` for an owned node, and
`publishes <n>, subscribes <n>` for the other nodes. A node box shows
`no topics drawn` when the diagram draws none of its topics. A topic box
shows the short type, then the measured rate, `retained`, `on event, quiet`
or `rate not measured`. When no node receives the topic, the box also shows
`no subscriber`. Each graph request names the topics drawn around the
selection, and the observer keeps a rate-only raw subscription for each, at
most 12 (`workers/rate_set.py`). It replaces the set when the drawn set
changes and reports the rates with the graph (#170). The subscription is best
effort, except for an Image whose publishers are all reliable: a best-effort
reader got no 640x480 frame at all, so the camera had no drawn rate (#299).
A topic whose QoS changes is subscribed again. The topic box and the
sidebar row show the selected topic's sample rate. A sample comes only with a
message, so with the Inspector's stale rule (#290) a picture 1 s old drops the
sample's rate there, and only this drawn rate, measured against the time of
each graph request, can show (#297, `WorkbenchState::topic_word`). A stopped
camera then reads `rate not measured`, not its last rate. A stopped topic of
another type keeps its sample's rate, because only an Image sample has an age.
Only the selected topic keeps the decoded preview. `scripts/check-drawn-rates.py` checks this against
the real observer with a LaserScan that has infinite ranges (#104).
The selected box has the amber outline, and its edges are
amber. The boxes at the other ends of those edges stay at full opacity.
Every other box fades to 35% and every other edge to 30%. The selected box
reports itself as selected to VoiceOver.

## Packages view and entry points

The Packages view is the package table and one explanatory paragraph,
nothing else (#165). Each row lists the package with its entry points (#82),
and the package's readability notes sit under its name as lines of the row
(`PackageRow::notes`). An entry point is a declared way to start a
program. Discovery in the `rosm-workspace` crate reads three sources as text or
data and never imports or runs `setup.py`, a launch file or any other project
code:

| Kind | Source | Name | Path |
| --- | --- | --- | --- |
| console script | The `console_scripts` list in the `entry_points` literal of `setup.py`, and the `console_scripts` key of `[options.entry_points]` in `setup.cfg`. | The declared entry name, as passed to `ros2 run`. | The installed executable `install/lib/{package}/{name}` when the current successful build produced one, otherwise the declared module file inside the package source. |
| launch file | Files in the package's `launch` directory whose name ends in `.launch.py`, `.launch.xml` or `.launch.yaml`. | The file name, as passed to `ros2 launch`. | The launch file. |
| executable | Regular files with the execute bit under `install/lib/{package}` in the install space of the current successful build. | The file name. | The installed file. |

The list is sorted by kind in the order above, then by name. A console script
that the build also installed is listed once, as a console script with the
installed path. Executables are listed only while a build is ready: Build
returns the list to the source until the build ends, and a successful build
runs discovery again and republishes the packages. `rosm-workspace inspect`
prints the same `entry_points` and `notes` fields for each package, without a
build.

Each row is the shared labelled control with the text `{name}, {kind}`, such
as `talker, console script`. `entry_point_row` in
`crates/rosm-workbench/src/state.rs` builds the row strings and
`launch_argument_row` builds the argument lines, so the view and the tests read
one source. The row sends the select command. It is enabled when the entry
point is selectable and the workbench is not busy
(`WorkbenchState::can_select_entry_point`). Selecting sets the program, keeps
the entry point as `selected_entry_point`, and shows the text
`Selected program` under the row. The selection survives a build: the program
path follows the new resolution, so a console script moves to its installed
executable. The launch bar's Program picker opens a popover: "Choose a Python
file…" opens the native file picker for any file inside the workspace, and a file chosen that way clears the entry point
selection. Start runs a selected Python file as a Python program and a
selected launch file as a launch run (see [Launch run](#launch-run)).

| Text | Shown when |
| --- | --- |
| No entry points declared | The package declares no entry point. An empty list is not a discovery failure. |
| Module file not found: {module path} | A console script's module file does not exist and no build installed it. The row is listed and disabled. |
| Entry points not readable without running setup.py | The `entry_points` value in `setup.py` is not a plain literal. The package lists no console scripts from it. This is a package note under the rows. |
| Arguments not readable without running the launch file | A Python launch file has no `DeclareLaunchArgument` call whose name, default and description are string literals. This is a note under the row. |
| {name}, default {value}, {description} | A declared launch argument with a default, under the selected launch file. The description part is omitted when none is declared. |
| {name}, required, {description} | A declared launch argument without a default. |
| Missing dependency {key}, {RoboStack name}, manifest {path} | A blocking dependency (`depend`, `build_depend`, `build_export_depend` or a buildtool tag) that no selected prefix provides, under the sidebar's Environment row (#120, #165). The RoboStack name is `ros-jazzy-` plus the key with underscores as dashes when the key is a ROS package name; a system key such as `python3-pytest` shows the key alone. The manifest part reads `no manifest` when no `pixi.toml` sits beside the selected runtime file. |
| Warning: exec, test or doc dependency {key} is not in the environment | An `exec_depend`, `test_depend` or `doc_depend` that no selected prefix provides. The Build does not need it and is not refused, as with colcon (#308). A key that is also under a blocking tag is a blocking line. |
| dependency {key} required by {package} is unavailable in the selected environment; provision it explicitly before building; manifest {path} | The diagnostic when a package has a missing blocking dependency: the Build refusal with the same manifest part as the row, `no manifest` included. |

The dependency tag rule and the RoboStack name rule are the pure functions
`dependency_keys` and `robostack_name` in the `rosm-workspace` crate; the
[workspaces document](workspaces.md) describes the tag rule. The refusal and
the row share `manifest_label`, and `missing_dependency_rows` in
`crates/rosm-workbench/src/state.rs` builds the row lines from the published
`missing_dependencies` and `manifest_path` of the state, so the view and the
tests read one source. `WorkbenchState::environment_row` carries every line,
warnings included, and counts them in the row's issues (#165). The lines are
static-text nodes under the sidebar's Environment row, so VoiceOver reads
them after the row.

### Workspace environment header

Above the package list the view shows the runtime line, `{prefix}, {lock}`:
the prefix path and lock file name of the selected `runtime.json`, so a
workspace environment (one whose prefix and lock sit in the workspace's own
`.pixi` folder) is told from the pinned runtime by its path (#122). When a
`pixi.toml` sits beside the selection file, the header also holds the
`Install packages` button, which sends `Command::Install` (see
[Record kinds](#record-kinds)); without a manifest there is no button. The
button is enabled when `pixi` is found, by the startup file's `pixi` or on the
login path, and disabled otherwise with the reason after the separator, so the
one button node reads `Install packages, pixi not found on the path`. A live
build, run or install leaves the button enabled and the click is refused with
`An owned operation is already active`, the one rule for owned operations.
The backend publishes `WorkbenchState::environment` when the runtime is
selected and after an install; `WorkbenchState::runtime_line` and
`WorkbenchState::install_button` build the strings, so the view and the tests
read one source. The runtime line is a static-text node and the button is the
shared labelled control with the id `install-packages` and the button role,
published disabled with its reason in the label, so VoiceOver reads the
button, its state and why.

| Text | Shown when |
| --- | --- |
| {prefix}, {lock} | A runtime is selected: its prefix path and lock file name. |
| {prefix}, Not installed yet | The selected prefix does not exist yet. `Install packages` stays enabled; after a successful install the window prepares the workspace by itself, so the Packages view fills and Build is available (#141). |
| Not installed yet; press "Install packages" in the sidebar | The banner while the selected prefix does not exist and a `pixi.toml` sits beside the selection, in place of the preparation's raw `No such file or directory` (#274). |
| Not installed yet; install the selected runtime prefix, then select the runtime again | The same banner without a `pixi.toml` beside the selection. |
| Install packages | A `pixi.toml` sits beside the selected `runtime.json` and `pixi` is found. The click runs the install. |
| Install packages, pixi not found on the path | A `pixi.toml` sits beside the selected `runtime.json` and no `pixi` is found. The button is disabled. |

Launch arguments are read statically: XML `arg` elements without a `value`,
YAML `arg:` blocks with `name`, `default` and `description` keys, and Python
`DeclareLaunchArgument` calls with literal parts. Start checks the
`name:=value` pairs of the arguments field against them (see
[Launch run](#launch-run)).

### Arguments field

Under the selected program, in the launch bar's Program picker popover
(#165), sits one single-line arguments field (#89). Closing the popover is a
write moment like focus leaving the field. It
is shown for every entry point kind and for a file chosen with the picker, so
no kind is special. The user types the arguments as in a shell. The text is
split with POSIX shell quoting rules and no expansion: whitespace separates
words, single quotes keep everything literal, double quotes keep spaces and
let a backslash escape a double quote or a backslash, and a backslash outside
quotes escapes the next character. `$HOME`, `~`, `*` and `$(...)` stay as
typed. An empty field means no arguments. `split_arguments` in
`crates/rosm-workbench/src/state.rs` is the one splitter, `ProgramArguments`
holds the text with its vector or its error, and `argument_row` builds the
rows, so the view and the tests read one source. The text is sent to the
backend on each change and the vector is what Start passes to the program,
where the startup JSON list was passed before. A startup JSON `arguments`
list prefills the field once at open, joined with shell quoting
(`join_arguments`, each argument through `quote_argument`, the one quoter
the Runs view arguments line uses too), so a round trip through the splitter
gives the same vector; after that the field is the source of truth. An
argument that holds whitespace, a quote or a backslash, and an empty
argument, is single-quoted; anything else, `$HOME` and `*` included, is
written as it is, because the splitter expands nothing. Typing while a run is
active changes nothing in the running process: the text applies to the next
Start only. The vector is redacted in the record's durable command metadata
by the existing rule, which is unchanged.

With a simulation open, an empty field is filled once per selection with
`--ros-args -p use_sim_time:=true` when the selected entry point is a script
or a console script, on selection or on open, whichever is later, and never
for a launch file (#194, spec #181). After that fill the field is the source
of truth for that selection: the student edits or clears it and the window
does not refill it until a different entry point is selected with the field
empty. `WorkbenchState::prefill_sim_time` in
`crates/rosm-workbench/src/state.rs` is the one rule, called by the backend
on selection and on open, and it records the entry point it decided for in
`sim_time_filled_for`, filled or left with its remembered text, so clearing
the field afterwards never fills it; the window takes each fill into the
field once and sends it to the backend as any other change of the text,
without a write to the settings store, as it takes the startup JSON prefill,
and the field's accessibility node announces the new value as it does for
any other change of the text.

The text is remembered per workspace and per program (#91) in the
application settings file of the [Layout](#layout) section, outside the
workspace, under the workspace key in an `arguments` map from program
identity to text. The identity is `entry_point:{package}:{name}` for an
entry point and `file:{path}` for a file chosen with the picker, with the
path relative to the workspace root; `WorkbenchState::program_identity` in
`crates/rosm-workbench/src/state.rs` derives it from the published state,
and `read_arguments` and `write_arguments` in
`crates/rosm-workbench/src/settings.rs` are the one read and the one write.
The window reads the text when a workspace opens and when the selected
program changes, and the field shows it; two programs in one workspace keep
separate text, and an absent entry reads as empty text. A keystroke never
writes the file: each change marks the text pending (`PendingArguments` in
the settings module) and the window writes the latest pending text once, at
a write moment: when the field loses focus, when Start is pressed (the
button or Cmd-R), when the program selection changes, and when the workspace
or the window closes (Cmd-W, the close button of the title bar, or an
application quit). A pending text that does not parse is not written, so an
unbalanced quote, or an IME composition in progress, is never remembered,
and an empty text removes the entry. The startup JSON prefill is taken by
the first program selected and is not written on its own; the first edit
after it is. A read or write fault shows the inline settings diagnostic of
the Layout section; after a read fault the field starts empty, and in both
cases it stays usable for the session and Start is not blocked.

| Text | Shown when |
| --- | --- |
| Arguments for {program} | The label of the field and of its accessibility node. `{program}` is the entry point name, or the file name of a program chosen with the picker. The node has the text field role and the id `program-arguments`. |
| No arguments | The placeholder while the field is empty. |
| {index}: {argument} | One static text row per argument of the split vector, under the field, with the one-based index and the argument as the program receives it. |
| Arguments: unbalanced quote | The refusal under the field while the text ends inside a quote. Start program is disabled (`WorkbenchState::can_start`), Cmd-R is gated by the same guard and does nothing, and a Start sent anyway is refused with the same words. |
| --ros-args -p use_sim_time:=true | The text of the empty field once per selection while a simulation is open and the selected entry point is a script or a console script, not a launch file (`WorkbenchState::prefill_sim_time`). The student may edit or clear it; the same selection is not refilled. |

The field is the same control as the parameter value field: the GPUI input
handler, the macOS text conventions and Tab to leave. Return does nothing in
it. While it has keyboard focus, Cmd-O, Cmd-B, Cmd-R and Cmd-. take no
effect. The field stays enabled while a run is active.

The select command is refused with `No entry point {name} in package
{package}` for an unknown name, with `No package {package} in this workspace`
for an unknown package, with the row's reason for an unselectable entry point,
with `Choose a program inside this workspace or its build's install space` when
the resolved path is not a file inside either (an explicit evidence root puts
the install space outside the workspace, #221), and with
`Stop the owned run before changing program` while an owned operation is
active. The file command keeps its
`Choose a program inside this workspace` refusal.

### Start program with a simulation open

With a simulation open (#192, spec #181), Start program starts the entry point
selected in Packages beside it, through the owned-run path a program takes
without a simulation, with two substitutions: the ROS context is the
simulation coordinator's observed connection (its domain and discovery range,
read from the `ros_selection` of the coordinator's scene connection), and the
overlay list is the workspace's, the build's `install` overlay first on
`AMENT_PREFIX_PATH`. The program keeps its own run record and Runs row beside
the simulation's; its output is the Program source and the coordinator's the
Simulation source; the Graph marks the nodes its process reports as owned by
its run. The window sequences the start as: start the owned run, then send the
coordinator's `start`, which starts recording and resumes the world. The
control is enabled under the coordinator's conditions
(`can_start_beside_simulation`: world running or paused, programs stopped as
the coordinator's last completion reports, no owned run, no historical run
selected; the recording may be live, so Start program runs again after Stop
owned run without a Reset, #193) when the program is built and the arguments
text has no error (`WorkbenchState::start_program`). A Start sent anyway
while an owned run is live, or while the coordinator's programs are not
stopped, is refused with `An owned operation is already active`, and before
the coordinator's first completion with `The simulation's ROS context is not
observed yet`. A coordinator `start` that cannot be sent once the program
launched stops the program through the owned stop path, and the banner reads
`Simulation start failed, the program is stopped: {reason}`.

The lifecycle beside the simulation (#193): Stop owned run stops the program
alone, on the owned-run stop schedule; when the program's record is written
the window sends the coordinator the `program_stopped` control, and the world
keeps running with its recording, Stop owned run is hidden and Close
simulation closes the simulation (#259). Pause and Resume leave the program alone. Reset
world… with the program live stops the program first and sends the
coordinator's `reset` once the program's record is written (`pending_reset`
in the backend, armed once the program's stop is sent), so the order is the
program, the recording, the generation, the world; the world is then paused
with programs stopped and Start program is enabled again. A `reset` the
coordinator cannot take then reads as a failed reset with its reason, and the
program's run still finishes as stopped. Build works beside the open simulation while no program is live
and is refused with `An owned operation is already active` while one is, so
the overlay the program imports is never rebuilt under it. Close simulation
shows while the simulation is open and no program, build or install runs.

The button reads `Start program` only. In the rows below, the text after the
comma is the disabled reason: the button shows it on hover and VoiceOver
reads it as the button's value (#353).

| Text | Shown when |
| --- | --- |
| Start program, Select a program in Packages | The disabled Start control while a simulation is open and no entry point is selected (`WorkbenchState::start_disabled_reason`). The reason follows the label, as the Install packages button reads when pixi is missing. |
| Start program, A launch file cannot run beside a simulation in this increment | The disabled Start control while a simulation is open and the selected entry point is a launch file. A Start sent anyway is refused with the same words after the comma. |
| Start program, building | The disabled Start control while the build runs, with or without a simulation (#249). |
| Start program, build failed | The disabled Start control after the newest build failed. A build the supervisor stopped, such as one whose worker missed its handshake deadline, names the supervisor's reason in the Build output (#249). |
| Start program, not built yet | The disabled Start control before a build of this window succeeded and no record of a successful build exists. |
| Start program, built before this window opened, build again | The disabled Start control while the build label reads `built {n} s ago` from a record of an earlier window: that build is not loaded, so the label and the reason agree (#260). |
| Start program, preparing the next run | The disabled Start control just after a run ends, while this window's build is loaded and the next run's command is resolved (#260). |
| Start program, wait for the world operation to finish | The disabled Start control beside a simulation while a pause, resume, reset or start is in flight. A Start sent anyway is refused with `Start program refused: ` and the same words (#259). |
| Start program, the world is not running or paused | The same, while the world is starting, failed or invalidated (#259). |
| Start program, the last program is still stopping | The same, until the coordinator reports the last program stopped (#259). |
| Start program, a past run is shown | The same, while a historical record is shown (#259). |
| Build, preparing the workspace | The disabled Build control while the backend prepares the selected workspace, at launch and after a runtime or workspace change (#259). |
| Starting program… | The banner from a Start program beside a simulation until the run starts or is refused (#259). |

## Launch run

A launch file selected as the program, from its entry point row or with
"Select program…", starts a launch run when Start is pressed (#131,
[ADR 0005](../adr/0005-launch-run-executor.md)). The file is a launch file by
its name: `.launch.py`, `.launch.xml` or `.launch.yaml` (`is_launch_file` in
the `rosm-workspace` crate). The arguments field takes `name:=value` pairs, as
`ros2 launch` takes them; `launch_argument_pairs` in
`crates/rosm-workbench/src/state.rs` splits each word at the first `:=` and
checks the pairs against the launch arguments read statically for the
selected entry point before anything runs: a name the file does not declare
and a declared argument with no default and no value are refused. When no
argument was read statically, such as a Python file whose
`DeclareLaunchArgument` calls are not literal or a file chosen with the
picker, the description reader checks the names. Then
`BuiltWorkspace::launch_file` reads the launch description, through the
description worker for a Python file and the native reader for XML and YAML,
under the context environment, and hands it to the supervisor, which starts
every process itself. A reader refusal, such as `UNSUPPORTED_ACTION` for an
action the first increment does not execute, is the diagnostic with the
reader's sentence, and no record is left behind.

The record kind is `launch` and the folder is named `launch-{unix_ns}-{sequence}`.
The owned-run states are the program's: `Starting program…`,
`Owned program active`, the stop phases, and the finished state with the kind
`launch`. The status is `stopped` after Stop, and otherwise `exited` with the
code of the process that ended the run, as for the other kinds. Reset and the
build record in use treat a launch run like a single program. The Program tab
shows the merged stream, each line prefixed with the process name, and its node
column names that process. A
historical launch record opens with one row per process, from
`processes/{name}/exit.json`, in name order (`process_exits` in
`crates/rosm-workbench/src/run_record.rs`), then the merged output.

While a launch run is live, the workbench state holds each process with the
full node name its description expects, as `launch_nodes`, and clears it when
the run ends (#132). `node_ownership` and `runtime_named_processes` in
`crates/rosm-workbench/src/state.rs` build the Graph view's ownership texts
from it, so a finished run attributes nothing.

| Text | Shown when |
| --- | --- |
| Launch arguments take name:=value: {argument} | Start on a launch file with a word of the arguments field that holds no `:=`. Nothing is started. |
| Launch argument {name} is not declared; declared: {declared} | Start on a launch file with a pair whose name is not among the statically read arguments; the declared names are listed. |
| Launch argument {name} is required | Start on a launch file with no value for a declared argument without a default. |
| {id}, launch, {status}, {size} | The Runs view row of a launch record. |
| launch exited {code} | The owned-run state when a launch run ends by itself; a stopped or signalled launch run reads like the other `{kind}` rows of the owned-run table. |
| [{process}] {line} | One line of the merged stream in the Program tab. |
| {name}, exit {code} | A process of a historical launch record; a signalled process has the negative signal number. |
| {name}, no exit recorded | A process of a historical launch record with no readable exit file. |
| owned by the launch run, {process} | The Graph view row and inspector of a node whose full name the live launch run's description expects from that process. |
| external or unknown ownership | The Graph view row and inspector of every other node, and of every node when no launch run is live. |
| owned by the simulation, helper {name} | The Graph view row and inspector of a node a helper of the open simulation declares as its `node` (#182). |
| owned by ROSM-2, bridge | The Graph view row and inspector of the typed bridge's own node, `/rosm_bridge_` and characters 4 to 16 of the context id (#182). |
| {process}, node name decided at runtime | The inspector of an unattributed node, once per process of the live launch run, or helper of the open simulation, with no expected node name. |

## Field errors

A refused submit of a text field is shown at that field (#139). The field is
outlined in the coral tone and a one-line message is under it. The banner
does not repeat it; the run output still records it as `Error: {message}`. The
rule covers the inspector parameter value field and the Start arguments
field. The Terminal tab is not included: its input goes to the shell.
`field_errors` in the workbench state holds the message of each field. The
first edit of the field clears it, and the next refused submit shows it
again. An error that belongs to no field, such as a refused Start or a reader
refusal, stays in the banner.

`WorkbenchState::field_error_node` builds the message node: a static text
node whose id is the field's id followed by `-error`, `parameter-value-error`
or `program-arguments-error`, with the message as its label. The arguments
field shows its unbalanced-quote error in the same node while the text has
one.

| Text | Field | Shown when |
| --- | --- | --- |
| {name}: value is not a {type} | Parameter value | Set or Set marked atomically with a text that does not parse as the chosen type. Nothing is sent. |
| Launch arguments take name:=value: {argument} | Arguments | Start on a launch file with a word that holds no `:=`. |
| Launch argument {name} is not declared; declared: {declared} | Arguments | Start on a launch file with an undeclared name. |
| Launch argument {name} is required | Arguments | Start on a launch file with no value for a required argument. |

## Layout

The inspector and the run output are collapsible (#85). Every region is
always available with one keystroke. It is not always mounted. Cmd-Option-I
toggles the inspector and Cmd-Option-O toggles the run output. Both are bound
actions that match the exact modifier set, so Cmd-Option-O never opens a
workspace. The View menu holds the same two toggles. Each item reads
"Hide Inspector" or "Show Inspector" and "Hide Run Output" or "Show Run Output"
for the current state. The menus are set again after each toggle, so the labels
follow the state.

Each region has a toggle button whose label carries the state. The inspector
header holds the button "Hide Inspector". A collapsed inspector is not painted
at all, so the tab row ends with the button "Show Inspector". The run output
header holds the button "Hide run output" or "Show run output". A collapsed run
output keeps its one-line header with the title, the tabs, the run selector, the
Filter and the button, and drops the log list. The fault banner does not collapse.
It is one amber line at the free end of the first pane's view strip, so the
layout does not move when it shows (#353). It shows the first sentence
(`first_sentence`) of the first diagnostic, with "Details", which shows the
full text of each diagnostic at the top of the inspector, and "Open journal"
when the text names a supervisor journal (`journal_path`).
`inline_diagnostics` in `crates/rosm-workbench/src/layout.rs` gives its lines
as amber static text nodes whose label is the full text (#107): the published
diagnostic has the id `banner`, the bridge fault the id `bridge-banner` and
the settings diagnostic the id `settings-banner`, so a screen reader reads the
banner. The bridge fault line (#258, `WorkbenchState::bridge_fault`) comes
from the bridge status while it is `faulted`, not from the published
diagnostic that each later operation replaces, so it stays until a stop, a
reset or a new open replaces the status. A new fault is also written once to
the Workbench log under `bridge`. At the top of the Simulation tab of the
bottom pane (#353), one
muted line per bulk bridge mapping (#215, `WorkbenchState::bridge_bulk_lines`,
ids `bridge-bulk-0`, `bridge-bulk-1`, …) states the mapping's ring, drops and
leases from the bridge status, such as
`/scan: 3 buffers × 4.0 KiB, 4 dropped, 0 leased`, with `, 2 of 32 full rings`
on a reliable mapping and `, faulted` on the mapping the bridge status's
`fault_mapping` names; the
fault itself stays in the `bridge-banner` line as `Typed bridge fault: …`.
The accessibility tree is reconciled from painted nodes, so a collapsed region
leaves the tree and the Tab order without new bookkeeping. The toggle buttons
are ordinary accessibility buttons.

The left sidebar collapses too (#351): Cmd-0 and the View menu item "Hide
Sidebar" or "Show Sidebar" toggle it, and a collapsed sidebar leaves no gap.
Three splitters resize the regions: the right edge of the sidebar (180 to
480 px), the left edge of the inspector (240 to 560 px) and the top edge of
the bottom pane (120 px to 60 % of the window height). Each one is a 4 px hit
area with a resize cursor. A press on a splitter never reaches the view under
it, so a drag across the Scene never moves the camera. A double-click sets the
drawn size again.

The split view is optional (#351). The default is one pane. Cmd-\ and the View
menu item "Split Right" open a second pane to the right of the first, with its
own view strip; it opens on Graph when the first pane shows Scene and on Scene
in all other cases. Cmd-\ again, "Close Split" or the strip's "Close split"
button go back to one pane. Cmd-\ and the menu keep the view of the pane that
has focus (the pane of the last click); the button keeps the first pane. One
view shows in one pane only: selecting the other pane's view swaps the two
views, also when the backend selects the view of the first pane (Graph for a
new workspace, Scene for a new simulation). A splitter between the panes keeps
each at least 320 px wide, and a double-click sets 50/50. The inspector follows
the pane that has focus, and the scene renders while either pane shows Scene.

`Layout` keeps each size, each collapsed state, the second pane's view and the
ratio for each workspace. The first pane's view is the published view, which
the backend sets when a workspace or a simulation opens.

The Scene viewport fills the center view under its tab strip, so it takes the
freed width and height, and the banner and bridge status rows above the tabs
make it shorter instead of pushing its actions off screen (#252).
`scene_viewport_size` in `crates/rosm-workbench/src/layout.rs` gives its size
with no banner row, from the window size, the short threshold and the layout.
`region_sizes`
in the same module gives the painted sizes the window renders with (#144): the
header 40, the launch bar 44, the sidebar 248, the inspector 312 (0 collapsed),
the view tab strip 36 and the bottom pane 200, or its 120 minimum below a window
height of 800, or its 34 tab strip collapsed. The center takes the rest, so
the active center view ends at the bottom pane's top edge. The sizes are the
geometry tokens of `tokens.rs`.

The header shows ROSM-2, the workspace name and path, the environment label,
the run status sentence (`WorkbenchState::header_run_status`, the one
`owned-run-status` node: `Owned run 3, generation 2, running` or `No owned run
active`), the graph summary (`graph_summary`: `domain 24, 2 external nodes`)
and `Open in editor`, which hands `editor_target` (the selected program file,
else the workspace root) to the configured editor command.

The collapsed state is remembered per workspace in the application settings
file `~/Library/Application Support/ROSM-2/settings.json`. It is a versioned
JSON file with a `version` field and a `workspaces` map from each canonical
absolute workspace root to its layout fields, since #91 an optional
`arguments` map (see [Arguments field](#arguments-field)), and since #98 an
optional `selection` entry (see [Selection entry](#selection-entry)), and
since #335 an optional `evaluations` map from each launch file path to its
digest when the user chose to evaluate it; a file without the map reads as
empty text, a file without the entry reads as no selection, a file without
`evaluations` asks again, and the version stays `1`.
`crates/rosm-workbench/src/settings.rs` holds the store with one read and
one write per workspace and value, and each write keeps the other values of
the root. The file is written after each toggle while a workspace is open. It
is read when a workspace opens, and the layout is applied before the first
paint of that workspace. Without an open workspace a toggle applies to the
session and is not written. The file is never written inside the workspace.
A read error or a write error becomes the inline diagnostic with the
original error text. The window holds that diagnostic itself and shows it
under the published diagnostic, because every published state revision
replaces the state whole; it stays until the next successful settings read
or write. After a read error both regions stay shown. After a write error
the toggle still applies to the session.

### Selection entry

The window writes the path of its current runtime selection to the settings
file under the workspace key as `"selection"`, beside the layout fields and the
`arguments` map, so the command line in an external terminal follows the
window (#98, see [Selection lookup](#selection-lookup)). The path is the one
the published state carries as `selection_path`: the file the user picked, as
given to `SelectRuntime`. The entry exists only while a window shows that
workspace with a selected runtime. `SelectionEntry` in
`crates/rosm-workbench/src/settings.rs` is the one tracker that decides the
writes from the published workspace root and selection path, and
`read_selection` and `write_selection` are the one read and the one write:

- A selected runtime with an open workspace writes the entry once.
- A changed selection replaces it.
- A changed workspace removes the entry of the workspace being left, then writes
  the entry of the new one.
- The window closing (Cmd-W, the close button, an application quit) removes it.
- A workspace without a selection, or a selection without a workspace, writes
  nothing.

Removing an absent entry is not an error. A write fault becomes the inline
settings diagnostic `Cannot write application settings: <error>`, the same one
the layout and the arguments writes use, and the selection stays applied to the
session. The window never writes the entry from a keystroke; it is written when
the published state changes.

## Run output journal

The run output is a journal of log lines (#153). `LogLine` in
`crates/rosm-workbench/src/state.rs` holds the run id and generation of the
live owned run, if any, the stamp, the output source, the node or component,
the severity and the verbatim text. The stamp is the simulation time
(`12.300 s`) while a simulation is open and `wall hh:mm:ss` otherwise. The
window keeps the newest `JOURNAL_CAPACITY` (10,000) lines and counts the
dropped ones.

| Source word | Tab | Written by |
| --- | --- | --- |
| stdout | Program | the owned program's stdout, severity `out` |
| stderr | Program | the owned program's stderr, severity from a leading ROS level (`[INFO]`, `[WARN]`, `[ERROR]`), `ERROR` otherwise |
| rosout | /rosout | the observer's `/rosout` subscription: node is the logger name, severity the ROS level (`DEBUG` reads `INFO`, `FATAL` reads `ERROR`); lines from `rosm_observer_` nodes are left out, and past 100 a second the observer skips lines and an `observer` `WARN` line in Workbench counts them |
| simulation | Simulation | the simulator backend's stderr, read from its capture file `coordinator/harmonic/worker.stderr` in the simulation record (#155); node `backend`, severity `ERROR` for `[Err]`, `WARN` for `[Wrn]`, `INFO` otherwise; run id is the simulation record's, generation the coordinator's once it is ready. Until a line arrives the tab shows `No simulation output yet`. Each helper's `stdout.log` and `stderr.log` under `coordinator/processes/{name}-g{generation}/` are read the same way (#201); node is the helper's label, severity `ERROR` for a leading `[ERROR]`, `WARN` for `[WARN]`, `INFO` otherwise |
| workbench | Workbench | ROSM-2's own lines: `build` and `install` output (stdout `INFO`, stderr `WARN`), evidence paths, `run`, `console`, `simulation` and `workbench` errors, `observer` skipped `/rosout` counts |

The observer sends each `/rosout` message as a `log` frame with the message's
own stamp, node, severity and text (`workers/rosout_log.py`, the `RosLog`
protocol event); the window stamps the line on arrival like every other line.
Text past 4,000 characters is cut so a frame stays under 64 KiB. The observer
node keeps `enable_rosout=False`, so it publishes nothing to `/rosout`.

The node column of a program line is the program name, or the process name of
a launch line. `journal` filters the selected run's lines by tab and by a Filter
text that matches the severity word, the node or the text, ignoring case. The
run selector lists `Run {n}, generation {g}, current` (or `No owned run active`)
and each earlier owned run as `Run {n}, generation {g}, historical`, with the
note `runs 1 and 2 historical`. Selecting an earlier run reads the last 4 MiB of
its record's `stdout.log` and `stderr.log` through the run record reader; those
lines have no stamp, since the record holds no times.

## Console session

The run-output region has five tabs, `Program`, `/rosout`, `Simulation`,
`Workbench` and `Terminal`, in its header beside the collapse toggle (#100, #153,
[ADR 0004](../adr/0004-console-session-is-a-view.md)). `OutputTab` in
`crates/rosm-workbench/src/layout.rs` holds them with the ids
`output-tab-program`, `output-tab-rosout`, `output-tab-simulation`,
`output-tab-workbench` and `output-tab-terminal`. The selected tab is held
by the window for the session. The region keeps its collapse toggle: collapsed,
the header with the tab row stays and the body of the selected tab is dropped.

The Terminal tab opens a console session: the user's login shell with the
selected runtime context exported on top, in the workspace root, with `rosm2`
on the path. It is a view of the window with its own run record. It is not an
owned run: Stop owned run and Reset never touch it, `is_busy` ignores it, and
its state is the `console` field of the published state next to `owned`. The
pure code is `crates/rosm-workbench/src/console.rs` and the `ConsoleSession`
table in `state.rs`; a test reads this section, so the strings below are a
contract.

### How a session starts

The window creates the pseudo-terminal pair (`Pty::open`) and keeps the primary.
`Command::OpenConsole { replica }` names the replica path. The backend needs a
prepared workspace, or it refuses with
`Open a workspace and select a runtime before opening a console session`.
A second open while a session is starting,
live or closing is refused with `A console session is already open`. The backend
creates the record folder `console-{unix ns}-{seq}` under the runs directory and
starts the supervisor chain through `PreparedWorkspace::start_console`: the
launch role is `console_session`, the worker is `workers/console_session.py`,
and the shell command rides in `ROSM_CONSOLE_COMMAND` the way an owned program's
does. The worker opens the replica, becomes a session leader with the replica as
its controlling terminal, and runs the shell on it; it writes `program.json` with
the shell's pid and `exit.json` with its exit status. It does not forward
signals: the guardian signals the shell and its commands directly.

`shell_command` in `console.rs` builds the command: the login shell from `SHELL`
(or `/bin/zsh`) with `-l`, the workspace root as working directory, and this
environment in this order: the inherited names `HOME`, `USER`, `LOGNAME`,
`SHELL`, `LANG`, `LC_ALL`, `LC_CTYPE`, `TMPDIR` and `TZ` from the window's own
environment; the selected context on top of them (the same list owned programs
get, so `PATH`, `AMENT_PREFIX_PATH`, `DYLD_LIBRARY_PATH` and the ROS names come
from the selection, never from the window); `TERM` as `xterm-256color`,
`COLORTERM` and `TERM_PROGRAM`; the directory of the `rosm2` command line first
on `PATH` when it is a sibling of the window binary; `ROSM2_SELECTION` with the
selection path so `rosm2` finds it; and `ROS_LOG_DIR` under the record folder.
The ownership marker is added by the guardian and is visible in the shell.

A login zsh reads `/etc/zprofile`, which on macOS runs `path_helper` and moves
the context behind `/usr/local/bin` and `/opt/homebrew/bin`; a user profile may
prepend more. So when the shell is zsh, `shell_command` points `ZDOTDIR` at the
startup shim `zdotdir` beside the records (under the runs directory), puts the
context path in `ROSM2_CONTEXT_PATH` and the user's own `ZDOTDIR`, when they had
one, in `ROSM2_USER_ZDOTDIR`. The shim is the four startup files `.zshenv`,
`.zprofile`, `.zshrc` and `.zlogin` (`zsh_shim`, written fresh by
`write_zsh_shim` before every session): each sources the user's file of the
same name with the user's `ZDOTDIR` in place, and `.zlogin`, the last file zsh
reads, puts the context path back in front of whatever the profile left,
removes the duplicates, restores the user's `ZDOTDIR` and drops the two
variables. The shell therefore keeps the user's prompt, aliases and profile
directories, with the selected prefix and `rosm2` first. Another shell gets no
shim: it runs as a login shell with the context exported before its profile,
so a profile that prepends to `PATH` shadows the context.

### States

| State | Display string | Tone | Entered when |
| --- | --- | --- | --- |
| Absent | No console session | muted | Startup, before any open. |
| Starting | Starting console session… | plain | Open is requested and accepted. |
| Live | Console session active | plain | The started session is observed. |
| Closing, graceful | Closing console session… | plain | Close session is pressed while starting or live. |
| Closing, terminate | Closing console session… terminate sent | amber | The supervisor reports the terminate phase after the 5 s grace. |
| Closing, kill | Closing console session… kill sent | amber | The supervisor reports the kill phase after the 5 s terminate wait. |
| Exited, status zero | Shell exited with status {code} | muted | The shell ends with exit 0. |
| Exited, other status | Shell exited with status {code} | amber | The shell ends with a nonzero exit. |
| Exited, by signal | Shell ended by signal {number} | amber | The shell ends by a signal (a negative status from the launcher). |
| Exited, unknown | Shell exited; status unknown | amber | The chain ends without an exit record. |
| Failed, cleanup requested | Console session failed; cleanup requested | coral | The launcher evidence cannot be read and cleanup is requested. |
| Failed, unresolved after kill | Console session failed; processes unresolved after kill | coral | The supervisor reports processes still present two seconds after SIGKILL. |

A close without a starting, live or closing session is refused with
`No console session to close`. The status line under the grid shows the display
string in its tone; while the session is starting or live it is followed by the
`Close session` button, and once it has exited or failed by the `New session`
button, which opens a new session on a new pseudo-terminal. The grid of the
ended session stays visible until the new one replaces it.

### Close

`Command::CloseConsole` sends the stop control to the supervisor. For the
`console_session` role the graceful step of the cleanup chain in
`crates/rosm-runtime/src/supervision.rs` (`graceful_signals`) sends SIGHUP,
then SIGINT, once to every owned survivor: the launcher, the shell and the
shell's commands; the terminate step after five seconds and the kill step five
seconds later are the same for every role (#129). The shell ends as a terminal
hangup ends it, and the worker records its status. Closing the window while a session is starting, live or closing
asks first with the native prompt
`Close the window with a live console session?`, the detail
`The shell receives a hangup and the session closes with the usual escalation. Its record stays.`
and the buttons `Cancel` and `Close window`; Cmd-W and the title bar button both ask. Closing the window
drops the session's owner pipe, which is the same hangup-first chain.

### Grid, keys and focus

The grid is the `alacritty_terminal` state machine over the primary, read on a
thread of the window that signals a channel after each chunk; the window awaits
that channel on a task of the background executor and repaints, so no timer
polls the terminal. The element paints the `Snapshot` with the DESIGN.md
terminal tokens of the token module and the terminal typography role: the
bundled Source Code Pro, registered at startup (`tokens::FONTS`),
at 12 units on a line height of 1.5, ligatures off, bold at weight 500 and
never a bright color, a block cursor in `terminal-cursor`, selected cells on
the `terminal-selection` fill, and scrolls the history by wheel and trackpad. The shell is resized with the region
and the window through `Session::resize`, which resizes the grid and the
terminal window size the shell sees.

Keys are encoded by `encode_key` in `console.rs` from the xterm control
sequences reference: printable text as its bytes, Return as CR, Backspace as
DEL, Delete as `CSI 3 ~`, Tab, Escape, the cursor keys as `CSI A` to `CSI D`
or `SS3 A` to `SS3 D` in application cursor mode, Home and End as `CSI H` and
`CSI F`, Page Up and Page Down as `CSI 5 ~` and `CSI 6 ~`, Ctrl with a letter
as the C0 control, Ctrl-Space as NUL, the punctuation controls, and Alt as an
ESC prefix. A key without a sequence is left to the window. Clicking the grid
gives it keyboard focus; while it is focused the raw command shortcuts Cmd-O,
Cmd-B, Cmd-R and Cmd-. are taken and dropped, and the bound actions with
Option keep working. Ctrl-C reaches the shell as the interrupt character.

### Selection, copy and paste

Selection follows the alacritty selection model (#102). A mouse drag in the
grid selects the cells between the press and the pointer, each end on the half
of its cell the pointer is in; a double click selects the word under the
pointer, bounded by the terminal's word separators, and a drag after it extends
by words. A press without a drag selects nothing. The selection lives in the
terminal state (`Screen` in `console.rs`), so it follows the history when the
shell scrolls; the snapshot marks the cells `selected` and the element paints
the `terminal-selection` fill behind them, their colors kept. The snapshot carries the
selected text as plain text (`selected_text`): a line that wrapped reads as one
line, and a line end as a newline. While a selection exists the status line and
the accessibility status child read `{n} characters selected` instead of the
session state. A key sent to the shell clears the selection.

Cmd-C copies the selected text to the clipboard as plain text and does nothing
without a selection. Cmd-V sends the clipboard text to the shell through
`paste_bytes`: while the shell has bracketed paste on (DECSET 2004) the text
goes between `CSI 200 ~` and `CSI 201 ~` with every escape character dropped,
so pasted text cannot end its own frame; otherwise each line end is sent as a
carriage return, as if typed. Cmd-C and Cmd-V are taken by the terminal while
it has focus, like the raw command shortcuts.

### Accessibility

The terminal region publishes a group node with the id `terminal` and the label
`Terminal`, a static-text child with the id `console-status` whose value is the
display string, or `{n} characters selected` while a selection exists, and the
`Close session` or `New session` button. The grid text is not read by the
bridge in this increment.

### Record

Each console session is a run record of kind `console` under the runs
directory (#101, ADR 0004). Its folder holds the supervisor evidence, the
context (`context.json`, `operation.json`, the redacted `launch.json`), the
launcher's `program.json` and `exit.json`, `workbench-run.json`, and the
output of the session:

| File | Content |
| --- | --- |
| `console.log` | The raw bytes the window read from the terminal primary, in order: every escape sequence, prompt redraw and the echo of typed input. It replays with `cat`. |
| `console.index.jsonl` | One JSON line per read of the primary with `sequence` (the read number from 0), `offset` and `length` (the bytes in `console.log`) and `monotonic_ns` (the `CLOCK_MONOTONIC` time of the window's host at which the read completed, not a claim about when the shell emitted the bytes), the shape of the worker stream index. An empty read is not an entry. |

The window's reader thread stamps each read and sends it on the channel
`take_output` on `Session` gives once; the backend takes that channel with
`Command::OpenConsole`, creates the `Recorder` in the record folder when the
chain starts, and drains the channel into the two files on every poll. A write
failure is logged once as `Console record write failed: {error}` and the
session goes on unrecorded. When the chain ends the backend drains what the
reader sent so far, syncs both files and writes the final record: the kind, the
status from `finished_status` (`stopped` after a Close, `exited {code}` when
the shell exits by itself, `ended by signal {number}` for a signal the owner did
not send), the identity, the `context_record`, and the `output` and `index`
paths. The record carries no command metadata: the shell command line is not
on it and `public_arguments` is empty for it. The live record is never deleted
(`A live run cannot be deleted`) and never compressed; the finished record joins
the history, is compressed once like every record (the `.log` and `.jsonl`
rule covers both files), and can be deleted once its compression mark is
complete. The Runs view lists it as `{id}, console, {status}, {size}`
and previews a historical record as the plain text of `console.log`, read
through the record reader and passed through `strip_escapes`, which runs the
bytes through the `vte` parser the grid uses: escape sequences are dropped,
line feeds and tabs are kept, every other control (the carriage return and the
bell included) is dropped, and a byte that is not UTF-8 is replaced.

The record is the privacy trade-off of ADR 0004: a secret typed into the shell
lands in the record when the shell echoes it (a password typed to a program
that turns echo off does not). The Terminal tab says so in its empty state,
shown before any session and after a refused open:

| Text | Shown when |
| --- | --- |
| No console session. A session is recorded as a run record of kind console: everything the terminal shows is kept, so a secret typed into the shell may land in the record. | The body of the Terminal tab while the window has no terminal: before the first session, and after an open was refused. |

### Diagnostics and log lines

The strings of a session start and of its record are the constants of
`console.rs` below; `console_message` fills the one placeholder, `{error}` or
`{path}`, of a template. A diagnostic is shown in the diagnostic block of the
window; a log line is appended to the window log.

| Text | Kind | Shown when |
| --- | --- | --- |
| Cannot open a pseudo-terminal: {error} | diagnostic | `Pty::open` fails before anything is sent to the backend. |
| Cannot start the terminal: {error} | diagnostic | The terminal state machine or its reader thread cannot start on the opened pseudo-terminal. |
| Cannot write the zsh startup shim: {error} | diagnostic | `write_zsh_shim` cannot write the shim beside the records; the open is refused. |
| Cannot create the console record: {error} | diagnostic | The `Recorder` cannot create `console.log` and `console.index.jsonl` in the record folder; the open is refused after the chain started. |
| Console evidence: {path} | log line | The open was accepted: the path is the record folder. |
| Console record write failed: {error} | log line | A write to the record fails; logged once, and the session goes on unrecorded. |
| Console record not synced: {error} | log line | The final sync of the two files fails when the chain ends; the record is still written. |

## Topic preview

Selecting a topic in the Graph view requests one bounded message preview
(#138, decision #112). The observer takes the preview subscription's QoS
from the publishers it already collects for the topic: KEEP_LAST depth 1,
TRANSIENT_LOCAL durability when every publisher offers it and VOLATILE
otherwise, so a volatile publisher never meets an incompatible subscription.
A transient local preview is RELIABLE when every publisher is, because Fast
DDS replays a kept message only to a reliable reader; every other preview is
BEST_EFFORT, which matches both reliable and best-effort publishers. A topic
whose publishers all keep their last message, such as `/tf_static` or
`/robot_description`, shows that message as soon as it is selected. The
observer keeps no per-topic cache, and the preview does not promise every
sensor value. `scripts/check-preview-durability.py` (the ignored
`native_preview_durability_contract` test, with `ROSM_NATIVE_PREFIX` and, for
a workspace environment, `ROSM_NATIVE_LOCK`) runs the real observer against
fixture publishers that published before the request: transient local gives
the kept message at once, volatile gives none, and mixed publishers fall back
to volatile and read the live one. Samples retain the preview QoS they took, source timestamps,
verified publisher identity and actual decoded message values. A
`sensor_msgs/msg/LaserScan` sample's `ranges` row is a summary rather than a
count of values (#216): `360 ranges, 340 infinite, 0.12 m to 3.50 m finite`,
the infinite rays counted from the `.inf` and `-.inf` the observer spells them
with (#104), or `none finite` for a scan that hits nothing.

While the selected topic has no sample, the inspector shows the waiting line.
A request that reaches the observer's deadline without a message is sent
again, so the line stays true until a message arrives or the selection
changes. A refused request (a type or hash conflict, a lost context) is shown
in the banner and the waiting line goes. `WorkbenchState::preview_waiting`
and `WorkbenchState::preview_delivery` build the strings, so the view and the
tests read one source.

On Jazzy every `/rosout` publisher is RELIABLE and TRANSIENT_LOCAL with a
lifespan of 10 seconds (checked on the turtlesim example's environment on
2026-10-21). Its preview is therefore a kept one: it shows the last log line
at once when that line is younger than 10 seconds, and an idle system, such as
turtlesim after its start-up lines, shows the waiting line until the next log
line.

A `sensor_msgs/msg/Image` topic is previewed as a picture (#227, spec #206).
Its sample request names the window's preview ring: the scene frame ring
([scene.md](scene.md)), three slots of 1920 × 1080 × 4 bytes that the window
creates, maps read-only and unlinks after the first frame, with the lease rule
of the bridge bulk ring ([bridge.md](bridge.md) "Bulk transport"). The
observer (`workers/preview_ring.py`) writes the frame's bytes into a free slot,
which is leased from that moment, and completes the sample with the frame's
descriptor under `image` (`index`, `lease`, `sequence`, `shape` `[height,
width]`, `encoding`, `length`, `stride`, `stamp`, `frame`, `dropped`) and the
message without its `data`; the bytes never enter the JSON channel. A frame
that finds every slot leased is dropped and counted in `dropped`, and the
request waits for the next one. The window checks the descriptor against the
ring, copies the slot and sends `release` with the index and lease for every
frame, also one for a topic no longer selected; an unknown or duplicate
release is refused by name. The observer writes at most one frame each
200 ms, so a 20 Hz camera is drawn at about 5 frames per second. An Image
preview is RELIABLE whenever every publisher is, whatever the durability: a
640 × 480 frame fragments over loopback, and a best-effort reader received 43
of 282 (#223). The Inspector draws `rgb8`, `bgr8` and `mono8` (#230) as BGRA,
each row read at the frame's `step` with its padding skipped (`state::bgra`;
8-bit channels have no byte order, so `is_bigendian` does not apply), scaled
to its width with the aspect ratio kept, and the caption `640 × 480 · rgb8 ·
5.0 Hz measured` under it (`Inspector::picture`). Another encoding, such as
`mono16`, `32FC1` or a Bayer pattern, has no picture, the line
`not previewed: 32FC1` (`Inspector::not_previewed`) and the caption. A frame
larger than a slot is refused by the observer as `image_too_large`: the banner
names it, the Inspector status reads "Frame larger than the preview buffer,
not drawn" and no picture is shown. When the publisher stops, the last picture
stays and, once it is older than a second (`PICTURE_STALE_AFTER`), its caption
ends `· frame 4 s old` in place of the rate, the status reads "No new frame for
4 s" (amber) in place of "live sample", and the Rate row ends ", before the
frames stopped" (#290), so a frozen picture never reads as live. The picture's
accessibility node `inspector-picture` reads `Camera picture of
/camera/image_raw, 640 × 480, rgb8, frame 0 s old`
(`Inspector::picture_description`). Selecting another topic ends the subscription at once; selecting a
node ends it a second after the last request, as for every live preview. The
native proof is the ignored
`a_selected_rgb8_camera_shows_its_live_picture_in_the_inspector_and_leaks_no_lease`
in `crates/rosm-workbench/tests/example_environment.rs` (`ROSM_EXAMPLE_PREFIX`
only): after 100 selection changes the picture still updates, which a leaked
lease per change would stop within three changes. The ignored
`a_stopped_camera_keeps_its_last_picture_marked_with_a_rising_age` stops the
fixture camera (`--stop-after`) and reads the age mark and a rising age.

| Text | Shown when |
| --- | --- |
| Waiting for the next message on {topic} | A topic is selected, no sample of it is held and no refusal of its sample is in the banner. |
| not previewed: {encoding} | An Image topic's frame has an encoding other than `rgb8`, `bgr8` or `mono8`; the size and rate caption is under it. |
| {width} × {height} · {encoding} · frame {n} s old | The selected Image topic's last picture is older than a second. |
| No new frame for {n} s | The status of that topic, with the Rate row's `, before the frames stopped`. |
| Frame larger than the preview buffer, not drawn | The banner holds this topic's `image_too_large` sample refusal. |
| Preview delivery: {reliability}, {durability}, latest sample, original publisher QoS shown above | Under a sample: the QoS the preview subscription took. |

## Native scene

Build the separate [native scene adapter](scene.md) and select its path with
`scene_native`. Open an explicit [simulation configuration](reset.md) in Scene; its
coordinator supplies the actual world, transport partition and current identity.
The coordinator reads the ROS side from the selected runtime and the Harmonic
native binary from `harmonic_native`, so Open simulation is refused with
"Select a runtime before opening a simulation" when no runtime is selected and
with "Select harmonic_native in startup configuration to open a simulation" when
the startup names none. The simulation's ROS context can differ from the
no-simulation workspace context and must be selected from the coordinator's own
observed connection metadata.

The scene worker renders authoritative native entities and transforms into three
fixed shared-memory slots. The GUI receives one latest immutable copied frame; a
producer lease never escapes into the UI. Reset, connection loss and producer death
clear stale pixels. Camera commands run independently from simulation and sensor
cameras. Camera input that arrives faster than the scene worker reads it is
merged, not dropped: orbit and pan steps add, zoom amounts add, and a resize
replaces the one before it (#259). Once the scene worker is gone, the first camera command logs
`Scene disconnected; camera commands are dropped` in the Workbench tab and later
ones are dropped silently (#182). The Scene view's frame chip reads `{presented}/{produced} fps` for the last
second in mono, amber below 90 %; its tooltip and VoiceOver value keep the
sentence `Frames from the visualization worker; presented {p} of {n} this second`
(#352). The worker's diagnostics (#183) show as a separate amber chip
`{n} not rendered`; a click lists them, as `scene.md` names them, in the
inspector. The run record stores the last list as `scene_diagnostics`, also
after the simulation stopped. The camera toolbar has Orbit and Pan, the left
button's drag modes (Orbit by default), then Top-down, Follow, Select robot and
Reset camera. Middle-drag and Shift-drag always pan, scroll or +/− zooms, arrow
keys orbit, Shift+arrow keys pan, and right-click picks the presented frame.
The scene thread turns each orbit step into an absolute `look` (yaw and pitch),
and the worker keeps the pitch between 5 and 89 degrees and the orbit target on
or above the ground, so the camera never goes below the ground plane. The axis
gizmo draws X red, Y green and Z blue from that direction; a click on an axis
end looks along it from its positive side, and the centre is Top-down. A hint
names the gestures until the first camera move in the workspace, and `Layout`
keeps that it was seen. The worker draws a 1 m grid on the ground. Entity
controls focus the application camera.
Select robot focuses the selected entity, or else the first model the
simulation configuration's `models` spawns, or else the first model with two
or more links, so a ground plane or a circuit is never taken for the robot; with
neither it reads `Select robot, none selected` and is disabled (#260). The
Scene action links sit on an opaque `deep` backing, so they keep their
contrast on a light world.
Follow moves the camera with the selected entity, or that robot, each frame,
keeping its offset and orientation; orbit and zoom still work. It reads
`Stop following` while on; that, Reset camera, or the entity's removal stops
it (#248).

Open simulation… also takes a launch file (`.launch.py`, `.launch.xml` or
`.launch.yaml`, #326, spec #320 Q2). A form "Open simulation from {file}"
lists each argument the file declares, with its default, its choices and its
description, and a button per choice. The field takes `name:=value` pairs; an
argument it does not name keeps its default, and a value outside the choices
is refused under the field. Open simulation converts the file in memory with
the converter of `rosm2 sim from-launch`, with the last Build
(`<workspace>/.rosm/install`) as the first overlay. When the text reader
stops, a dialog "The text reader cannot read this launch file" shows its
sentence and the button "Run the launch file to read it", which evaluates
the file as `--evaluate` does. The window remembers that choice for the file
until its digest changes, in the settings file, so the choice holds after a
restart (#335). The run record keeps
`simulation.sim.yaml`, the robot descriptions beside it and
`conversion-report.txt`; the report also goes to the Workbench tab. Nothing
is written into the workspace.

Open simulation… leaves the world paused with no program and no recording
started (#178, #193); Start program starts the program selected in Packages
and then sends the coordinator's `start`, which starts the recording and
resumes the world. Stop owned run stops that program and leaves the world
running. Pause and Resume report observed native completion and leave the
program alone. Reset requires a confirmation in
the in-window modal that lists the external nodes on the graph as it opened (#147),
stops the window's program, then the recording, retains historical output and bags,
advances the run
generation and leaves the world paused. External ROS nodes continue to exist and can
still influence the shared domain. Starting the program after reset is an
explicit action.

The optional typed bridge is switched on by the simulation configuration's
`bridge` field, which holds the mapping set in the [versioned bridge
format](bridge.md) inline (#191); the startup names only the binary,
`bridge_native`. A configuration with `bridge` is refused at open with
"The configuration declares a bridge; set bridge_native in the startup configuration"
when the startup names no binary, and with "Bridge mappings refused: {reason}"
when the bridge crate refuses the set, with its own reason. A configuration
without `bridge` opens with no bridge. The bridge uses the coordinator's actual
ROS prefix, lock, domain, cwd and current run generation, independently of the
workspace's no-simulation selection. The bridge is started on the first
completion after Open simulation…, with the world paused. Reset requires each bridge guardian's
atomic cleanup receipt proving two empty owned-process scans, even if the
supervisor exits or is killed; failed cleanup prevents the reset request. Reset leaves the bridge
stopped until the next successful Start or Resume completion, whose identity and
run generation the new session takes (#220); a Start or Resume completion also
retries a bridge whose start failed, while Pause and scene reconnection start
none. Faults and their evidence paths remain visible, and Stop or
controller destruction stops all its bridge, scene, observer and simulation
leases; Stop preserves the independent observer of an ordinary workspace run. External nodes are never acquired through discovery.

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

## Command line

The `rosm2` binary from the `rosm2` crate is the command line (#97, ADR 0004). It
depends on the runtime and workspace crates and not on GPUI. Its native verbs are
`open`, `sim`, `version` and `help`; every other first word is a passthrough verb that goes
to `ros2` unchanged. The verb document [rosm2-cli.md](rosm2-cli.md) lists every ros2
verb group with its `rosm2` form and planned native form, and a drift test reads it
(#99). `rosm2 help`, `rosm2 --help`, `rosm2 -h` and `rosm2` alone print:

```
rosm2 [--selection <path>] [--dry-run] [--daemon] <verb> [arguments...]
Native verbs:
  open [workspace]    Open the window binary rosm2-app, on that workspace when one is given.
  sim from-launch <package> <launch file> [name:=value ...] -o <file.sim.yaml> [--record <topic> ...] [--evaluate]
                      Convert a launch file into a simulation configuration version 3 without running it, and print what it converted, dropped, skipped and refused. With --evaluate, run the workspace's Python launch file to read it; Gazebo, the bridge, the spawn and robot_state_publisher do not start.
  version             Print the version, the selection and its source, and the selected context ID.
  help                Print this text.
Every other verb passes through to ros2 unchanged, under the selected runtime context, with the daemon off by default.
Options before the verb:
  --selection <path>  The runtime selection JSON. Otherwise the ROSM2_SELECTION environment variable, then the selection entry the window wrote to the application settings for the workspace that contains the current directory.
  --dry-run           Print the executable, arguments, working directory and environment as JSON instead of executing.
  --daemon            Keep the ros2 daemon: do not append --no-daemon to the verbs that accept it.
```

Options are read only before the verb; from the verb on, every word belongs to it,
so `rosm2 topic list --dry-run` hands `--dry-run` to ros2. An option without its path
prints `--selection needs a path`, an unknown option prints `unknown option <option>;
options come before the verb and are --selection <path>, --dry-run and --daemon`, and
both exit 2.

### open

`rosm2 open [workspace]` starts the window binary `rosm2-app` and returns at
once; `rosm2 open` alone starts it as it starts today, with no argument when
no native worker sits beside the window, and
`rosm2 open <workspace>` starts it on that workspace. The workspace path is
joined to the current directory and canonicalized before anything is started,
so the window gets an absolute path; a path that does not resolve prints
`Workspace <path> cannot be opened: <error>` and exits 1, and more than one
word prints `rosm2 open takes at most one workspace path` and exits 2.

The window binary is found in three places, in this order, and the first one
that is a file wins:

1. The sibling `rosm2-app` of the running `rosm2` executable.
2. The path in the `ROSM2_APP` environment variable. An empty value counts as
   absent.
3. The bundle executable `ROSM-2.app/Contents/MacOS/rosm2-app` under
   `~/Applications`, then under `/Applications`.

When none holds the binary, the command line prints the first line below, then
every place it checked, one per line after two spaces with `(ROSM2_APP)` after
the variable's path, and exits 1:

```
No window binary rosm2-app was found. Build it beside rosm2, set ROSM2_APP to its path, or install the application bundle. Checked:
```

With a workspace, with `--selection <path>` given before the verb, or with a
native worker beside the window, the
command line writes a startup JSON for the window under the temporary
directory, named `rosm2-open-<pid>-<nanoseconds>.json`, with the `workspace`
and the `selection` keys that were given, with `scene_native`,
`harmonic_native` and `bridge_native` for each of the files `scene-native`,
`harmonic-native` and `bridge-native` that exists beside the window binary
(where `scripts/build-natives.py` puts them, #236; a missing file leaves its
key out), and nothing else, and passes that path
as the window's one argument. The window reads the file once at start and
removes a startup file whose name starts with `rosm2-open-` (`read_startup` in
`backend.rs`), so no file is left under the temporary directory per open; a
startup file of any other name is kept. The selection is the explicit argument only: the
environment variable and the settings entry are not looked up for `open`,
because the window chooses its own selection. The window is started in its own
process group with no standard input, output or error, so a shell that captures
the output of `rosm2 open` is not held open by it, and the window outlives the
terminal. When it cannot be started the command line prints
`<executable> could not start: <error>` and exits 1.

`--dry-run open [workspace]` prints one JSON object with `executable`, `source`
(`sibling`, `ROSM2_APP` or `bundle`) and `startup`, and starts nothing. The
integration tests in `crates/rosm2/tests/binary.rs` run a copy of `rosm2` beside
a script named `rosm2-app` that records its argument.

### Selection lookup

The selection is found in three places, in this order, and the first one wins:

1. The `--selection <path>` argument.
2. The `ROSM2_SELECTION` environment variable, which a window-owned console session
   exports (#100). An empty value counts as absent.
3. The `"selection"` entry the window writes under the workspace key of
   `~/Library/Application Support/ROSM-2/settings.json` (#98), beside the layout and
   arguments entries. The file is version 1. The command line canonicalizes the
   current directory and takes the entry of the nearest ancestor that is a workspace
   key. No `HOME`, no file or no entry is no selection; a file of another version or
   shape is an error, but it is read only when the first two places are empty, so a
   broken file never stops an explicit selection.

When none of the three holds a selection, the command line prints this and exits 1:

```
No runtime selection was found. Pass --selection <path>, set ROSM2_SELECTION, or select a runtime in the window for the workspace that contains the current directory.
```

The selection file is read and validated by the runtime crate's `context::resolve`,
the same call the window makes, so a failure shows the same words the window shows,
such as `invalid ROS domain/discovery selection` or `selected Python dependency
unavailable`, after a fixed prefix, and exits 1:

```
Runtime selection <path> is not valid: <error>
```

The selection file is used as written. The window overrides its `cwd` with the
workspace root before resolving; the command line does not.

### version

`rosm2 version` prints three lines, `rosm2 <version>`, `selection <path> (<source>)`
and `context <context ID>`, where the source is `argument`, `ROSM2_SELECTION` or
`settings`. The version line is printed before the selection is looked up, so a bug
report carries it even when the selection is missing or invalid.

### Passthrough

A passthrough verb runs `<runtime prefix>/bin/python` with `-I -B -c` and the
prologue below, so no environment variable and no working directory reaches
`sys.path`, the rule [ros-contexts.md](ros-contexts.md) states for owned programs. The
`lib/python3.12/site-packages` directory of every overlay in the selection, in
selection order, then that of the runtime prefix, follow the prologue as arguments
before `--`; the prologue puts them first in `sys.path`, the way
`workers/workspace_program.py` does for owned programs, names the program `ros2` and
calls the ros2 entry point. The words after `--` are the verb and its arguments,
unchanged.

```
import sys; i = sys.argv.index('--'); sys.path[:0] = sys.argv[1:i]; sys.argv = ['ros2'] + sys.argv[i + 1:]; from ros2cli.cli import main; sys.exit(main())
```

The environment is exactly the resolved context environment owned programs get, plus
`ROS_LOG_DIR` set to `.rosm/command-line/ros-logs` under the selection's `cwd`, which
is also the working directory. The command line creates the log directory and then
replaces itself with the interpreter; when that fails it prints
`ros2 could not start: <executable>: <error>` and exits 1. It writes no run record
in this release.

The daemon is off by default: `--no-daemon` is appended to the verbs whose parser
accepts it, unless `--daemon` was given before the verb or the words already hold
`--no-daemon`. The list is read from ros2cli 0.32.11 in the pinned prefix and holds
every verb that calls `ros2cli.node.strategy.add_arguments`:

- component list, component load, component standalone, component unload
- lifecycle get, lifecycle list, lifecycle nodes, lifecycle set
- node info, node list
- param delete, param describe, param dump, param get, param list, param load, param set
- service info, service list
- topic echo, topic find, topic info, topic list, topic type

The other verbs reject the flag and pass unchanged; some of them (`action list`,
`service find`, `service type`) spawn a daemon that ros2cli gives no flag against.

`--dry-run` prints the executable, arguments, working directory and environment as
one JSON object of the same shape as the window's command preview, and writes
nothing. The integration test in `crates/rosm2/tests/binary.rs` compares that
environment with `context::resolve` of the same selection plus the log directory.
The ignored test `native_topic_list_exits_0` runs `rosm2 topic list` against
`ROSM_NATIVE_PREFIX`.

## Scope

Workspace builds currently support `ament_cmake` and `ament_python` with already
provisioned dependencies and direct Python entrypoints. Entry points are
discovered and selectable; a selected launch file still starts as a Python
program. Parameters of a selected node are read and set through the node's
parameter services. Its managed lifecycle is discovered and transitioned through
the node's lifecycle services. Full launch, service/action, lifecycle transition
events, parameter events, general recording/replay and asset/sensor breadth
remain later roadmap work. The Supported capabilities modal (Help menu) lists these boundaries. Independent Ubuntu LAN,
scientific fidelity, all release gates and binary-distribution signing remain
separate qualifications.
