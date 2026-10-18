# Native development workbench

The source-built `rosm` application uses GPUI on macOS and the same
[workspace provider](workspaces.md) as `rosm-workspace`. It opens original source
in place and invokes an external editor. The current tested subset is an engineering
workbench; it does not establish the complete ROS or simulation release contract.

Build the workbench and supervisor together using the pinned toolchain:

```sh
cargo build --locked -p rosm-runtime -p rosm-workbench
./target/debug/rosm /absolute/startup.json
```

Omit the optional startup file to select a workspace, runtime and program through
native file dialogs. Opening a workspace reads manifests; Build explicitly runs its
build system. Start program requires a successful build and creates a new owned run.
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
  "scene_native": "/absolute/scene-native"
}
```

The runtime selection uses the [native observation format](ros-contexts.md).
The supervisor executable defaults to the workbench's sibling binary; evidence
defaults to `.rosm/runs` inside the opened workspace. No hosted CI or Developer ID
credential is required for this development workflow.

Graph and message previews come from a native observer. Select a topic to obtain a
bounded typed sample, including the actual value and source timestamp. Refresh
requests a new graph snapshot. Missing support, no matching producer, malformed
configuration and disconnected workers stay visible. Graph discovery never creates
process-stop authority. Connection identity includes the selected environment,
domain and generation; obsolete observations cannot replace a current connection.

Runs and Recordings inspect retained executions. An unfinished record reopened from
disk is marked interrupted or unknown, never recovered as a live owned process.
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
