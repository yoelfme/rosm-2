# Bounded reset through real native workers

`rosm-supervisor reset-run <configuration.json> <runtime.json> <harmonic-native> <new-evidence-directory>`
implements issue 32's CLI/core foundation. It launches the existing native ROS
observer, upstream native `ros2 bag record` with SQLite3, and a separate native
Harmonic worker. It now also accepts a declared custom SDF
world and scene-only execution. Omitting the world preserves the original falling
body fixture. This is native coordinator evidence, not full SDFormat import, a
GUI acceptance pass, viewport restoration, or complete C15/G7 qualification.

The ROS recorder requires the **new** additive closure in
`runtime-inputs/ros-recorder/`, including its own context identity and lock. The
original ROS and Harmonic locks remain unchanged. Build the native adapter as in
[harmonic.md](harmonic.md), then `cargo build --locked --workspace`.

## Selected input and commands

The coordinator takes four arguments: the **simulation configuration** (v2,
#189), the **runtime selection** the window has selected (the `runtime.json` of
[ros-contexts.md](ros-contexts.md)), the Harmonic native binary named by the
window's startup (`harmonic_native`, like `scene_native` and `bridge_native`),
and a new evidence directory. The ROS prefix, lock, overlays, domain and
discovery range come from the runtime selection; the window refuses Open
simulation with "Select a runtime before opening a simulation" when none is
selected. A path in the configuration that is not absolute resolves against the
configuration file's folder, so a worked example's configuration works as cloned.

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `version` | number | yes | Must be `2`; `2.0` reads as 2. A missing or other value is refused: "simulation configuration version 2 is required; the field version is missing". |
| `world` | path | yes | The SDF file of the world, relative to this file's folder or absolute. The SDF must contain exactly one world, whose name uses ASCII letters, digits or underscores. |
| `world_name` | string | no | Asserts the declared name of that world. |
| `initial_state` | array | no | Explicit pose assertions, each with `name`, `position: [x,y,z]` and normalized `orientation: [x,y,z,w]`; see below. |
| `scope_topics` | array of topic names | yes, non-empty | The topics whose external publishers `reset` reports before mutating; an empty list is refused: "simulation configuration lists no scope_topics". A topic in either list that does not start with `/` is refused naming it: "simulation configuration topic {topic} must start with /". |
| `record_topics` | array of topic names | yes, may be empty | The topics `ros2 bag record` records in the runtime's environment; empty means no recording. Each topic must start with `/` (the refusal above): the names follow `--topics` on the recorder's command line. |
| `harmonic_prefix` | path | no | The Harmonic (gz-sim) prefix, relative or absolute. Default: the runtime selection's `runtime_prefix`, one environment for ROS and Harmonic (#187). |
| `models` | array | no | Models the coordinator spawns after the world is observed and before `ready` (#200), each with `name` (ASCII letters, digits and underscores), `source` (an SDF path relative to this file's folder or absolute, or a `model://` URI resolved through `GZ_SIM_RESOURCE_PATH`) and `pose` with `position: [x,y,z]` and `orientation: [x,y,z,w]`; see "Spawned models" below. Refused naming the model: "models[{index}] has no name", "models[{index}] has no source", "models[{index}] pose must contain seven finite values", "model name must contain only ASCII letters, digits and underscores", "model {name} lacks a source". |
| `helpers` | array | no | Processes the simulation lease owns beside the world (#201), each `{"name", "argv", "node"}`: `argv` runs from this file's folder under the context a program beside the simulation gets ([ros-contexts.md](ros-contexts.md)); `node` is the optional full node name the helper takes. Refused naming the helper: "helpers[{index}] has no name", "helper {name} must contain only ASCII letters, digits and underscores" (the name is the `processes/{name}-g{generation}` folder), "helper {name} has no argv", "helper {name} is declared twice", "helper {name} node {node} is not a ROS node name". The evidence copy `selection.json` carries each helper's `argv` through the launch metadata's argument redaction: a credential-named argument and its value read `<redacted>`. |
| `resource_paths` | array of paths | no | Folders appended to the server's `GZ_SIM_RESOURCE_PATH` after the defaults of the table in [ros-contexts.md](ros-contexts.md), relative to this file's folder or absolute; a folder that does not exist is refused: "resource path {path} does not exist". |
| `bridge` | object | no | The typed bridge's mapping set in the [versioned bridge format](bridge.md), inline (#191). Its presence switches the bridge on for this simulation; the window validates it with the bridge crate at open and requires the startup's `bridge_native`. The coordinator carries it into `selection.json` as written. |

A v1 file is refused naming the first field that changed: `ros_prefix`, `domain`
and `context_generation` read "simulation configuration version 2 is required;
the field {name} moved to the runtime selection"; `run_id`, `program` and
`harmonic_native` read "... the field {name} was removed". The run id is the
configuration's file name without its extension, a hyphen and the coordinator's
process ID, so two copies of one example have two run IDs (#303); the
generation belongs to the coordinator. Any other field is refused as "simulation configuration has an
unknown field {name}"; a missing required field as "simulation configuration:
missing field `{name}`". The program beside the simulation is no longer a field
(#192 starts it from the Packages view).

Requirements on the runtime environment: a configuration with `record_topics`
needs the package `ros-jazzy-rosbag2` installed in the runtime prefix (its
`rosbag2_py` module is imported by `ros2 bag record`); without it the open is
refused as "simulation configuration {file} records topics, and the runtime
{prefix} lacks the package ros-jazzy-rosbag2". The prefix must match the lock
the runtime selection names (`scripts/check-recorder-inputs.py --prefix --lock`),
and the Harmonic prefix must pass the worker's payload check, a comparison of
the seven gz package versions with the Harmonic lock since #190 ([harmonic.md](harmonic.md)).

A simulation holds its ROS domain for its life: a second simulation on the
same domain on this host, for example an unchanged copy of the same example, is
refused as "ROS domain {domain} is in use by another open simulation; set
another domain in the runtime selection {file}" (#303). The domain stays the
explicit selection; the coordinator does not choose another one. The lock is
`rosm-domain-{domain}.lock` in the user's temporary folder, released when the
coordinator exits.

The evidence folder holds the resolved selection as `selection.json`: every
path absolute, with the runtime selection under `runtime` (prefix, lock,
overlays, domain, discovery, cwd, context generation), the resolved
`harmonic_prefix` and the `harmonic_native` binary. `context-selection.json`
is the observer's selection: the runtime selection with its lock and overlays,
and no owned run. `scripts/check-reset.py` writes a concrete sample
configuration and runtime selection. Reading the world's metadata does not
execute plugins. Explicit start runs the selected world's actual plugins and
local dependencies; unavailable native assets/plugins fail through the original
diagnostics.

By default, reset assertions derive each top-level model's six-value Euler pose in
the world frame. Relative frames, includes, non-default angle units or quaternion
pose syntax require explicit `initial_state` assertions, each with `name`,
`position: [x,y,z]` and normalized `orientation: [x,y,z,w]`. Explicit assertions must
cover every directly declared top-level model. The coordinator does not invent
expanded include transforms or claim full SDFormat frame resolution. All declared
assertions are checked against actual native pose observations after reset.

Spawned models (#200, spec #182): the world must load the UserCommands system
(`gz::sim::systems::UserCommands`), which serves `/world/<name>/create`;
otherwise the open is refused: "world {name} does not load the UserCommands
system, which spawn needs". After the first observe and the pause, the
coordinator spawns each declared model in order through the Harmonic worker's
`spawn` operation, one `EntityFactory` request with `sdf_filename`, `name` and
`pose` and no renaming, while the world is paused (#198: the entity lands
without a step). The worker confirms each model in the observed poses at the
requested pose within 1e-3 and 10 seconds. A model that does not land completes
`spawn` as a failure that keeps the worker alive, "model {name}: {reason}", and
the open is refused with that text before `ready`. UserCommands answers a
spawn it cannot resolve with true and logs the error, so the worker reads the
server's output and appends the error lines it logged since the request:
"model ghost: not in the scene state after 10 s; server: Error finding file
[model://no_such_model]. Unable to read file: [model://no_such_model]". Spawned models are recorded
under `models` in `selection.json` and `world.json`; they are not part of
`initial_state`, because reset-all drops them; `reset` respawns them ("Reset
with spawned models"). The fixture records `std_msgs/msg/String`; the inspection helper reads
all original serialized records and decodes that selected fixture type. No mock
recorder or ROS API substitutes are used.

Wait for `ready` and use its complete identity in standard `request` frames with
strictly increasing decimal request IDs, an object `arguments`, and
`timeout_ms` between 1 and 60,000. Operations are `observe`, `reset`, `start`, `pause`, and `resume`. Pause/resume
accept empty arguments and complete only after the native service reply and
independent observed clock/statistics confirm the requested state. Pause leaves
the window's program and the recording running; it controls world time.
`stop` closes the recorder cleanly and then the simulation and
observation leases. The control `{"type": "program_stopped"}` is the window's
notice that its program beside the simulation ended (#193); it has no
completion and sets `programs_stopped` in every later detail. Startup and all operations are bounded. An acknowledgement
means receipt; only a successful completion confirms state. A running simulation
clock and actual finalized bag are observed independently of worker heartbeat.

`reset` first queries publishers on the selected scope topics. Observed sharing
requires `arguments: {"confirm_external": true}`. Without it, completion reports
`confirmation_required` and no reset mutations occur. Discovery does not grant
process ownership; even publishers with familiar node names remain external or
unknown. The response exposes the scope and explains that continuing DDS packets
can influence a later program. Separate domain/namespace selection provides
isolation; a run generation does not filter arbitrary external DDS traffic.

### Version 3 (YAML)

A file whose name ends in `.sim.yaml` is version 3 (#321, spec #320). Any
other file is JSON and is version 2. Version 3 has the fields of the table
above, with the same rules, and two new optional fields (below). The
extension and the `version` field must agree. A `.sim.yaml` file with another
version is refused:
"a .sim.yaml simulation configuration is version 3; this file is version {version}, and version 2 is a JSON file".
A JSON file with version 3 is refused:
"simulation configuration version 3 is YAML; name the file {name}.sim.yaml". The window and the coordinator use the same reader,
`rosm_runtime::reset::read_value`. The run ID of `lab.sim.yaml` starts with
`lab.sim`.

The reader is serde-saphyr `=2.1.0`. All serde-saphyr calls are in
`crates/rosm-runtime/src/simulation_v3.rs`. The reader options are
`strict_booleans`, `reject_unsupported_tags`, `reject_tagged_field_names`,
duplicate keys refused (`DuplicateKeyPolicy::Error`) and merge keys refused
(`MergeKeyPolicy::Error`). The types use no `flatten`, no `untagged` and no
untyped value. The `bridge` block is typed with the bridge format types, which
are in `rosm_runtime::bridge_format` and which `rosm_bridge` exports again.
Version 2.1.1 of serde-saphyr changes what empty input gives, so the reader
refuses an empty file itself. Each refusal starts with the line and the column:
"simulation configuration: line {line} column {column}: {cause}". These causes
are refused, each with a test:

- an unknown field, a wrong type and a duplicate key;
- a merge key (`<<`) and a tag that is not a YAML core tag, for example
  `!!python/object` or `!custom`;
- a tab used for indentation;
- `.inf` or `.nan` in a pose: "{value} is not a finite number";
- an empty file or a file with only comments: "the simulation configuration is
  empty".

Some values read differently from a YAML 1.1 reader such as PyYAML or ROS.
Version 3 has no boolean field.

- A string field keeps the text: `yes`, `on`, `0755`, `1e3` and `.inf` stay
  strings.
- An integer field refuses `yes`, `on`, `0755`, `1e3` and `.inf`.
- A float field reads `0755` as 755 (PyYAML reads 493) and `1e3` as 1000
  (PyYAML reads a string). It refuses `yes`, `on` and `.inf`.
- An enum field refuses all five.
- A quoted number fills a number field: `depth: "16"` reads as 16. The schema
  refuses it, so the editor marks it.

New optional fields (spec #320 Q11 and Q17):

- A bridge mapping can omit `frame_id`. Then the bridge copies the frame of
  the Gazebo message header at run time (#322). A frame that the user writes
  wins. A `pose` mapping still needs a `frame_id`, because a `Pose_V` entry
  has no frame to copy. The kinds are in
  [bridge.md, Declared mappings](bridge.md#declared-mappings).
- A helper can have `after: {helper: <name>, on: exit}` or
  `after: {model: <name>, on: spawned}` (#325). See "Helper start order" below.

The writer uses the default options. Its output is the same for the same
value, and it quotes each string that a YAML 1.1 reader reads as another type.
The first line of the output points to the schema:
`# yaml-language-server: $schema=https://raw.githubusercontent.com/yoelfme/rosm-2/main/schema/simulation-v3.schema.json`.
The repository is private, so an editor outside it cannot load this URL yet.
The golden file `crates/rosm-runtime/tests/golden/simple_circuit.sim.yaml` is
the writer output for `examples/e2e-pilot/simple_circuit.json` with version 3.
A test compares it byte for byte and reads it back. An ignored test reads it
with PyYAML: `ROSM_PYYAML_PYTHON=~/ros2-fsm-demo/.pixi/envs/default/bin/python
cargo test -p rosm-runtime --test simulation_v3 -- --ignored pyyaml`.

The schema is `schema/simulation-v3.schema.json`, JSON Schema draft-07, which
yaml-language-server reads. schemars generates it from the v3 types, and a test
compares the file with the generated schema. The repository keeps no editor
settings. To link the schema to `*.sim.yaml` in VS Code with the YAML
extension, add this to the workspace settings:
`"yaml.schemas": {"./schema/simulation-v3.schema.json": "*.sim.yaml"}`.

## Order and state

The coordinator owns no program (#192): the program beside the simulation is
the window's owned run, started from the Packages view through the workspace's
owned-run path under the coordinator's observed ROS context, and stopped by the
window on the owned-run stop schedule ([workbench.md](workbench.md), "Start
program with a simulation open"). Open starts nothing (#178, #193): the native
server runs on load, so the coordinator pauses the world before `ready`, and
`observe` then reports the world paused, programs stopped and no recording.
`start` starts the generation's recording, once, and resumes the world; the
window sends it after its program has started, and
`programs_stopped` reads `false` from then until the window's `program_stopped`
notice or a `reset`. A `start` after the notice, with the recorder live, keeps
that recorder and resumes the world: one bag per generation spans every
program run beside it, so Stop owned run then Start program needs no `reset`.
A `reset` right after `start` first waits up to 30 s for the recorder to open
its bag (#301): a stop before that interrupts the recorder's imports and no bag
exists to finalize. If the bag does not come in time, the completion is the
non-fatal failure "Reset refused: the recorder did not open its bag in 30 s.
Nothing changed; try Reset again."; nothing is stopped and the lease stays. The
wait does not include the first message: a finalized empty bag stays valid.
The window stops its
program before it sends `reset`, so the `stopping_programs` stage of `reset`
marks programs stopped and the order stays the program, the recording, the
generation, the world.

The coordinator verifies the native recorder's graceful exit and finalized,
inspectable bag. The recorder's wrapper reports only the exit in
`recorder-g<N>.exit.json`. The coordinator inspects the bag after that stop
completes, outside the stop grace: the read grows with the bag (18 s for a
1.9 GB camera bag, #250), so only the owner's stop bounds it. The inspection
compares upstream metadata's count with every record actually read, retaining
original bag files and SHA-256 values, and its fields (`inspection_exit_code`,
`bag`) land in `history-g<N>.json`. It decodes only each topic's last record; the `recorder` of a
reset completion leaves those decoded records (`last`) to `history-g<N>.json`, because one decoded image outgrows a 64 KiB frame. A finalized empty bag is valid; missing or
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

Recorder prerequisites are strict: an explicitly requested stop, exit zero,
and successful native metadata/readback inspection. A `start` while the
recorder is live starts no second recorder ("Order and state").

After that stop, it invalidates prior live run data and pending commands,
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

Successful reset leaves the dependent recording stopped and the world paused;
the window stops its own program first (#193). A subsequent explicit `start`
creates a distinct `bag-g<generation>` and a new recorder process before resume. Earlier bags/logs
remain historical. Unrelated contexts, recordings and external processes keep
running. Rejection, deadline, lost worker, or failed stop ends in failed/unknown
state with invalidation and owned cleanup; there is no automatic retry/restart.
`reset` runs with no request deadline: its `timeout_ms` is accepted and
ignored, because each stage is bounded on its own (the helper and recorder
stops on the program's schedule, each worker call with its deadline) and their
sum outlasts the largest `timeout_ms` the protocol accepts.

### Helper start order

A helper with `after` (#325, spec #320 Q17) starts in the order of the launch
file that it comes from, for example a chain of ros2_control controller
spawners:

- `after: {model: <name>, on: spawned}`: the coordinator spawns every model
  before it starts the helpers, but the world stays paused until Start. This
  helper starts on the first Start of the generation, that is the first
  `start` or `resume` that the coordinator sees running (#339). A
  ros2_control spawner then never times out while a person waits before
  Start. A later pause and Start does not start it again. The journal gets
  `helper {name}-g{generation} started after {cause}`, where the cause is
  `model <model> spawned and the first Start`.
- `after: {helper: <name>, on: exit}`: the helper starts when its predecessor
  exits with code 0. The journal gets the same diagnostic, with the cause
  `helper <name>-g<generation> exited`.
- A predecessor that exits with another code stops the chain. No later helper
  of the chain starts, and each one gets the diagnostic
  `helper {name}-g{generation} did not start: {cause}`, where the cause is
  `helper <name>-g<generation> exited with code <code>` or
  `helper <name>-g<generation> did not start`. The simulation keeps running.
- A stop or a reset starts no waiting helper, also a helper that waits for
  the first Start. The next generation starts the chain again: a reset leaves
  the world paused, so its helpers after a spawned model wait for the first
  Start after that reset, as at open (#339).

The reader refuses an `after` that it cannot keep, and names the helper:
"helper {name} after helper {other}: no helper of that name is declared before it",
"helper {name} after model {model}: no model of that name is declared",
"helper {name} after must name one helper or one model",
"helper {name} after helper {other} must wait for on: exit" and
"helper {name} after model {model} must wait for on: spawned".

The `helpers` of the configuration (#201) are processes without a handshake.
They start with the world, after its first observation and before `ready`
(a helper after a spawned model waits for the first Start, see above),
each under `processes/{name}-g{generation}/` in the evidence directory with
`stdout.log`, `stderr.log` and `exit.json` (`{"returncode": n}`, the negative
signal number for a signalled one), the layout the window reads for a launch
run. A helper's exit is evidence, not a lease failure: the coordinator emits
the diagnostic `helper {name}-g{generation} exited with code {code}` and the
simulation keeps running. Pause leaves the helpers running. Reset stops them at
`stopping_programs` with the program, on the program's schedule (the interrupt
now, the terminate at 5 seconds, the kill at 10 seconds, each sent to the
helper's own process group, so a `ros2 run` wrapper's node receives it too),
and starts them again
under the next generation's label before the world is left paused. Stop and
close stop them the same way. `robot_state_publisher` in Jazzy (3.3.4) still
takes the URDF path as its positional argument, so `["ros2", "run",
"robot_state_publisher", "robot_state_publisher", "turtlebot3_burger.urdf"]`
with the file beside the configuration publishes `/robot_description` and
`/tf_static` in the simulation's context. A helper gets the file as written:
the pinned Burger URDF is a xacro whose link names carry a literal
`${namespace}`, so expand it (with an empty namespace) before naming it in
the configuration, as the lab fixtures do in the tests (#225; shipping the
expanded file with the worked example is #186).

### Reset with spawned models

Reset-all in gz-sim 8.10 drops every spawned entity and restores the declared
world models to their load poses, but it leaves the dropped entity's rendering
sensor in the scene: a direct respawn then logs `Visual: [burger] already
exists` and `Failed to create sensor ... Parent not found`, the new lidar is not
created and `/scan` keeps publishing from the stale sensor (#198). The
implemented path therefore removes before it resets: after `stopping_programs`
and the recorder stop, still under the generation that spawned them, the
coordinator removes each declared model through the worker's `remove`
operation (one `gz.msgs.Entity` by name and type `MODEL` to
`/world/<name>/remove`, confirmed once a pose sample after the reply no longer
names the model), then `reset_world` leaves the world paused at zero, then the
same `spawn` step as at open respawns the models while paused (so simulation
time stays zero), then the helpers start. The completion carries each model's
check under `models`, beside the world's `initial_state_checks`. A model that
fails to leave or to land completes `reset` as a failure whose detail names it,
`model {name}: {reason}`, and the lease stays: after a failed remove the world
keeps its state under the old generation, but the program, the helpers and the
recorder are already stopped and are not started again until the next
successful `reset`; after a failed respawn the world is paused at zero without
that model and without helpers; the next `reset` retries both (removing an
absent model is confirmed at once). The alternative, a pose check
only, was not taken: reset-all does not keep the entities, so there is nothing
to check, and a respawn without the remove would pass a pose check with a dead
lidar.

## Scene connection and retained history

Ready dependencies identify the selected world, partition, prefix, control adapter
and world hash. `observe`, `start`, `pause`, `resume` and successful `reset` expose
`scene_connection` with `partition`, `world`, `harmonic_prefix`, `harmonic_native`,
`world_path`, `world_sha256`, `initial_state`, authoritative `ros_selection`, and
the exact current `identity`. `ros_selection` is the native observer's resolved
selection, the runtime selection with its lock, overlays, domain, cwd and context
generation; it has no owned run. Bridge and graph consumers must use this environment rather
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
finalized bag counts/readback and generation identity. A scene-only
run never creates a fake bag or recorder role. Reset is permitted with no
recording, while the same external-influence confirmation remains enforced.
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
controls, using the same buffered reader so no queued bytes are lost. The recorder
adapter receives execution configuration only through that private launch path;
its complete JSON argument is explicitly redacted from durable metadata. The
caller's original selection remains caller-owned. Native recorder output is
captured unchanged; the adapter does not echo argv.

Original stdout/stderr, capture indexes, guardian/reaper journals, process
identities, bag metadata and original decoded payloads are retained. Root event
and injection timestamps use host `CLOCK_MONOTONIC`. Native/helper monotonic clock
origins remain distinct and are never compared as a total ordering.

## Reproduce native checks

```sh
export ROSM_RECORDER_PREFIX=/absolute/recorder/.pixi/envs/default
export ROSM_HARMONIC_PREFIX=/absolute/harmonic/.pixi/envs/default
export ROSM_HARMONIC_NATIVE="$PWD/target/harmonic-native/harmonic-native"
export ROSM_REPOSITORY="$PWD"  # from a worktree with a shared target dir, else the coordinator reads the checkout beside the binary
cargo test --locked --test reset_contract -- --ignored --nocapture
```

The native test requires these explicit prerequisites and is ignored in portable
Cargo checks. `a_gpu_lidar_world_reaches_ready_with_the_declared_server_environment`
in the same file takes the same variables, plus `ROSM_SUPERVISOR` to run a copy
of the binary instead of the shared target's; it proves the sensors system's
`ogre2` renderer loads under the environment of the table in
`docs/development/ros-contexts.md` (#199).
`a_spawned_box_is_in_the_scene_state_at_its_declared_pose_before_ready` (#200)
takes the same variables and spawns a box into
`crates/rosm-runtime/tests/fixtures/bridge-usercommands.sdf`, the bridge test
world plus the UserCommands system, then refuses an unknown `model://` URI;
`a_reset_respawns_the_declared_models_at_their_declared_pose_at_time_zero`
(#202) resets that run and reads the box back at its pose with simulation time
zero; `the_burger_spawned_from_the_example_environment_advertises_scan` takes
`ROSM_EXAMPLE_PREFIX`, `ROSM_SUPERVISOR` and a `ROSM_HARMONIC_NATIVE` relocated
to that prefix, spawns `model://turtlebot3_burger` into the lab's empty world
and reads `/scan` with that environment's `gz topic -l` under the run's
partition. An unavailable native environment is not a pass. Per-case evidence
is retained under fresh directories; `scripts/check-reset.py --help` lists cases.

The example-environment proof (#195, spec #181) opens a v2 configuration
through the window backend against the fsm-demo example's one pixi
environment as both the ROS prefix and the Harmonic prefix, builds a
one-package rclpy workspace beside it, starts its console script with the
pre-filled arguments and reads the first `/clock` stamp and `use_sim_time`
from the program's output. It records nothing, because that environment has
no rosbag2. The natives are copies whose `LC_RPATH` was rewritten to that
prefix's `lib` (`install_name_tool -rpath`, then an ad-hoc `codesign`; the
#187 record and the rpath rule in `docs/development/harmonic.md`), and the
supervisor is the one the workspace build left beside the test binary:

```sh
cargo build --locked --workspace
ROSM_EXAMPLE_PREFIX=/absolute/ros2-fsm-demo/.pixi/envs/default \
ROSM_HARMONIC_NATIVE=/absolute/harmonic-native ROSM_BRIDGE_NATIVE=/absolute/bridge-native \
ROSM_SCENE_NATIVE=/absolute/scene-native \
  cargo test --locked -p rosm-workbench --test example_environment -- --ignored --nocapture
```

Its evidence stays under `target/example-environment-evidence/test-*`.
`robot_state_publisher_runs_as_a_helper_and_publishes_in_the_simulation_context`
in `reset_contract.rs` (#201) takes `ROSM_EXAMPLE_PREFIX`, the relocated
`ROSM_HARMONIC_NATIVE` and optionally `ROSM_SUPERVISOR`, runs
robot_state_publisher with the Burger URDF as a helper of a world from that
environment, and reads both `/robot_description` and `/tf_static` publishers
from the coordinator's scope; its evidence is `target/reset-evidence/helper-*`.
`the_lab_world_with_the_burger_and_its_helper_is_ready_before_and_after_a_reset`
(#203) takes the same variables, opens the lab's `obstacles.sdf` fixture with
`model://turtlebot3_burger` at the lab's spawn point and that helper, reads
`/scan` in Gazebo and both helper publishers before and after a `reset`, and
keeps its evidence under `target/reset-evidence/lab-burger-*`.
The
coordinator waits up to 60 seconds for the observer's ready, because the
context resolution hashes every conda record of the selected prefix before the
worker starts (13 seconds for the example's 606 records in a debug build) and
the worker's own handshake budget is 12 seconds; every other worker keeps the
15-second ready budget. The first `observe` of the world waits up to 60 seconds,
the protocol's largest request budget, because the first Gazebo server start
after a fresh install loads its libraries from a cold disk and took more than
30 seconds (#274); every later `observe` keeps 30 seconds.
The matrix uses ROS domains 84/85 and unique Gazebo partitions, requiring those
ROS domains to be reserved for this test. It includes original stop escalation,
service rejection/timeout, native world loss, owner/coordinator SIGKILL,
confirmation, continuing external influence, unrelated contexts/recordings and
stale commands. The lab program is an external peer of the check since #189.
The program beside the simulation is the window's owned run since #192, so its
exit outcomes, stop escalation and credential redaction are the owned-run checks
of `crates/rosm-workbench/tests/workbench_lifecycle.rs` (the Start program
beside an open simulation test drives a scripted coordinator and supervisor);
`scripts/check-program-lifecycle.py` and its ignored test are gone with the
coordinator's program role. The portable adapter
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
