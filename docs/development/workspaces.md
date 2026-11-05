# Local workspace preparation, builds and Python runs

`rosm-workspace` and the native workbench share the `rosm-workspace` Rust service.
Opening a directory reads `package.xml` metadata without executing setup or launch
programs. The tree reports discovered package names, versions, build types and
requirements; it skips `COLCON_IGNORE`, hidden directories and conventional output
directories. Each package also reports its entry points and readability notes:
`console_scripts` read as text from `setup.py` and `setup.cfg`, launch files from
the package's `launch` directory with their statically read arguments, and, when a
caller passes the install space of a successful build to `Workspace::with_install`,
the executables installed under `install/lib/{package}`. A `setup.py` whose
`entry_points` is not a plain literal gets the note "Entry points not readable
without running setup.py". The [workbench document](workbench.md#packages-view-and-entry-points)
holds the kinds, the resolution rules and the displayed strings. Directory symlinks are not traversed. Duplicate names and malformed
manifests fail visibly. Package source remains in place and is edited externally.

Select the existing native Python 3.12/Jazzy/Fast DDS prefix and its exact lock using
the [observation selection format](ros-contexts.md). Preparation uses the same
content identity and validation as the observer. Its working directory is replaced
with the selected workspace and no owned run is invented. `ament_cmake` and
`ament_python` metadata are accepted. Requirements must be either another discovered
workspace package or an installed ament package in the selected prefixes. Missing
requirements and other build types fail explicitly; no automatic rosdep/package
installation or shell activation occurs. Conditional dependency expressions are
currently treated conservatively as requirements, without evaluating project code.

The dependency tag rule (#120) decides which `package.xml` keys a Build needs.
`dependency_keys` in `crates/rosm-workspace/src/lib.rs` reads every dependency
tag of a manifest and returns two sorted sets: the blocking keys from
`depend`, `build_depend`, `build_export_depend` and the buildtool tags,
published as `dependencies`, and the warning keys, published as
`warning_dependencies`, from `exec_depend`, `test_depend` or `doc_depend`.
colcon does not need an `exec_depend` key to build, so a missing one does not
refuse the Build (#308). A key under both kinds of tag blocks. A missing
blocking key refuses the preparation with
`dependency {key} required by {package} is unavailable in the selected
environment; provision it explicitly before building; manifest {path}`, where the
manifest is the `pixi.toml` beside the selected `runtime.json` (`manifest_path`)
or the words `no manifest` when none exists. A missing warning key never stops the
build; `Workspace::missing_dependencies` reports both sets per package so the
workbench can show them on the package row. The RoboStack name rule
`robostack_name` proposes the conda package for a ROS key: `ros-jazzy-` plus the
key with underscores replaced by dashes when the key is a ROS package name
(lowercase letters, digits and underscores); a system key such as
`python3-pytest` has no proposed name. `rosm-workspace preview` and `build` pass
the manifest beside their selection file.

```sh
cargo build --locked -p rosm-runtime -p rosm-workspace
# Read only: no setup.py, CMake or launch execution.
target/debug/rosm-workspace inspect /absolute/ordinary-workspace
# Preview needs the intended fresh output path, but creates no build artifacts.
target/debug/rosm-workspace preview /absolute/ordinary-workspace /absolute/selection.json /absolute/new-build
# Explicitly execute the previewed colcon build with the selected interpreter.
target/debug/rosm-workspace build /absolute/ordinary-workspace /absolute/selection.json /absolute/new-build
# Run original Python source with literal argv and the newly built merged overlay.
target/debug/rosm-workspace run /absolute/ordinary-workspace /absolute/selection.json /absolute/new-build /absolute/new-run /absolute/ordinary-workspace/src/package/program.py argument
```

Each build writes independent `build/`, merged `install/` and `colcon-log/` folders
inside its new evidence directory. It does not reuse stale outputs. The public
command preview exposes exact argv, cwd and selected non-secret environment.
The worker uses argv arrays, never shell interpolation. Explicit building executes
the project's own build configuration; merely opening or previewing does not.
Installed native build tools and the macOS SDK remain prerequisites.

A workspace becomes ready only after a zero build exit and successful supervisor
cleanup. The generated overlay is resolved and content hashed anew. Retained builds
can be reopened only for the matching workspace and unchanged environment.
`built-context.json` identifies that environment. A subsequent build failure never
writes this ready record, even if some packages installed before the failure.

A Python run gets its own run ID/generation and the corresponding context identity.
It uses isolated Python, explicitly selected overlay paths, the source file's parent
for ordinary sibling imports, selected domain/discovery and private ROS logs. This
is a direct Python entrypoint workflow: a selected console script or launch file
is started as a Python file. ROS launch description semantics remain separate
follow-up capability work.

Type `stop` followed by Return to request shutdown in the CLI. The native workbench
uses the same operation handle. Both use the existing supervisor/guardian/reaper
ownership system; dropping the GUI handle or killing the CLI closes the owner pipe.
The adapter forwards graceful SIGINT to its immediate child; the shared supervisor
still audits and escalates cleanup of all owned descendants. Discovered external
nodes never gain process-stop authority. Explicit successful stop is represented
separately from a program's natural zero/nonzero exit and from cleanup failure.

Original program stdout/stderr, selected commands, context, child exit and supervisor
process evidence remain in each new private (0700) directory. Durable command metadata
uses the shared diagnostic redaction policy; arbitrary user arguments are redacted
including opaque values. Exact execution arguments travel only through the private
supervisor pipe and selected worker environment, without a raw command file. Original
program output may itself contain application-emitted secrets; review it before sharing. Output polling reads bounded 64 KiB
chunks per stream and drains retained output before reporting completion. Preview
limits do not truncate the retained files. Retained files currently grow with program
output; no disk quota or log rotation is claimed by this increment.

## Install operation

A workspace environment (see the [glossary](../../GLOSSARY.md)) is solved by
`pixi install` on the `pixi.toml` beside the runtime selection (#121).
`rosm_workspace::start_install` hands it to the supervisor as a one-process
run that the supervisor starts itself, with no worker and no prefix Python
between them (ADR 0005, #140). The run has no ROS context: its identity's
context reads `no context`, so no prepared workspace and no runtime prefix are
needed and the first install works before the prefix exists. The executable is the
`pixi` the caller resolved from the login path, the arguments are
`install` and `--manifest-path` with the manifest path, the working directory is the manifest's
folder, and the environment is the caller's inherited names alone, never the
selected context. The record is of kind `install`: the folder holds
the merged `stdout.log` with the pixi output after the `[pixi] ` prefix,
`processes/pixi/` with its `stdout.log`, `stderr.log` and `exit.json`, `command.json` with the
executable, the arguments and the working directory, and the workbench's
`workbench-run.json` index with the exit status, that command and the manifest
path in its `manifest` field (the public command redacts an argument that
holds the home path, so the index names the manifest on its own). The record follows the build record's
compression, delete and ordering rules. A test reads this section and checks
the names above against the code.

After an install with exit 0, `PreparedWorkspace::lock_changed` resolves the
selection again and compares the lock digest with the one preparation saw. A
changed lock, or a selection that no longer resolves, is reported true, and the
workbench disconnects with "Runtime changed; connect graph explicitly" and
prepares again. An unchanged lock keeps the connection.

## Launch description

A launch description (see the [glossary](../../GLOSSARY.md)) is the flat form of a
launch file that the supervisor executes in a launch run (#126, ADR 0005).
`read_launch_file` in `crates/rosm-workspace/src/launch.rs` reads a `.launch.xml` or
`.launch.yaml` file natively into a `LaunchDescription`; a Python launch file is read
by the description worker into the same type (#128). The reader takes the given
`name:=value` pairs and the context environment, resolves the frontend
substitutions `$(var …)`, `$(env …)`, `$(find-pkg-share …)` and `$(dirname)`,
evaluates `if` and `unless`, reads includes in place and starts nothing. Like
`ros2 launch`, it keeps an included file's directory as `$(dirname)` after the
include.
An `include` of a `.launch.py` file is refused as the unsupported action
`include of <file>`; the native reader does not evaluate Python.

It executes the elements `arg`, `set_env`, `include`, `node` and `executable`, and
an `executable` or `node` attribute `on_exit="shutdown"`. A `node` gets the
`--ros-args` that `launch_ros` adds: `-r __node:=`, `-r __ns:=`, `-p name:=value`
for each parameter value, `--params-file` for each parameter file and `-r from:=to`
for each remapping. Parameter values become `-p` rules, so reading writes no
temporary file. The attributes `output` and `emulate_tty` are read and ignored.

The description worker, `workers/launch_description.py`, reads a `.launch.py` file.
`read_python_launch_file` runs it the way the program worker runs a program: under the
workspace environment's Python, through `workers/workspace_program.py` and the
selected context file, with only the context environment. It imports `launch` and
`launch_ros`, evaluates `generate_launch_description()` with the given `name:=value`
pairs, and resolves every substitution and condition with a launch context. It
executes `DeclareLaunchArgument`, `SetEnvironmentVariable`, `IncludeLaunchDescription`,
`OpaqueFunction`, `Node`, `ExecuteProcess`, and `RegisterEventHandler` with an
`OnProcessExit` whose actions are `Shutdown`. It never calls the launch service and
never starts a process. It refuses any other action by its class name, such as
`TimerAction`, and the attributes `shell`, `env` and `respawn` of a process. An
include that fails to evaluate is refused with the file and the Python error.
Like `ros2 launch`, it keeps an included file's directory as `ThisLaunchFileDir`
after the include.

The drift test, `the_python_xml_and_yaml_readers_produce_the_same_description` in
`crates/rosm-workspace/tests/launch_description.rs`, gives fixture triples of the
same launch (`<name>.launch.py`, `.launch.xml` and `.launch.yaml` under
`tests/fixtures/launch/`) to the worker and to the native readers and compares the
descriptions. To cover more of launch, add a triple and a row to its `TRIPLES` table.
The worker's own tests, `scripts/test_launch_description.py`, run under the system
`python3` with the stub `launch` package in `tests/fixtures/launch/stub-prefix/`; with
`ROSM_NATIVE_PREFIX` set to a workspace environment, the ignored test runs them
against the real library.

The JSON form is the contract of both readers. It travels in the supervisor's
private launch specification, one frame of at most 64 KiB, so it is compact:
empty fields are left out and a parameter file stays a path. Its fields:

| Field | Content |
| --- | --- |
| `arguments` | The arguments the top-level file declares: `name`, `default` as written, `description`. |
| `environment` | The `set_env` additions, in order, as `[name, value]` pairs. |
| `processes` | The processes in start order: `name` (the output prefix, such as `talker-2`), `argv`, `cwd`, `environment` (the `set_env` additions before the process, then its own `env`), `node` (the expected full node name) and `on_exit` (`shutdown`). |
| `event_handlers` | Handlers for the exit of any process, such as `{"on_exit": "shutdown"}`. A handler for one process is that process's `on_exit`. |

The readers refuse with these texts. A test reads this section and checks
them against the code.

| Text | Shown when |
| --- | --- |
| launch action {name} is not executed by this increment: {file} | An element other than the five above, such as `timer` or `group`, or a Python action other than the seven above, such as `TimerAction`. |
| launch attribute {name} of {action} is not executed by this increment: {file} | An attribute or nested element the reader does not execute, such as `respawn`. |
| launch substitution {name} is not executed by this increment: {file} | A substitution other than the four above, such as `$(eval …)`. |
| launch argument {name} has no value: {file} | A `$(var name)` with no declaration and no given value, or a required `arg` with no value. |
| launch argument {name} is not declared; the declared arguments are {declared}: {file} | A given `name:=value` whose name the top-level file does not declare. |
| package {name} not found in AMENT_PREFIX_PATH: {file} | A `$(find-pkg-share …)` or a `node` `pkg` that no prefix holds. |
| executable {name} not found in package {package}: {file} | A `node` `exec` that is not an executable file under `lib/{package}`. |
| launch file not readable: {reason}: {file} | The file does not parse, a condition is not true, false, 1 or 0, or another value is invalid. For a Python file, the reason is the Python error and the file is the one that failed. |

## Verification

```sh
cargo test --locked -p rosm-workspace
ROSM_NATIVE_PREFIX=/absolute/already-provisioned/native-prefix \
  cargo test --locked -p rosm-workspace --test native_workspace -- --ignored --nocapture
```

Build `rosm-supervisor` alongside the workspace binary before running the native
check. The ordinary tests check the public metadata/CLI boundary and visible missing
dependencies. The ignored native test fails if its prefix is absent. It creates a
fresh two-package workspace, retains an intentional failed build, builds a generated
custom interface and dependent Python program, exchanges real typed messages with
an independently started local peer, and verifies graceful stop, owner death, literal
arguments and external-peer survival. Raw attempts remain under
`target/workspace-evidence/`. A native pass is scoped to the selected development
Mac and does not establish independent LAN, signing, release gates, every build type
or complete Python/package/CLI compatibility.

Worker helper paths are resolved at runtime, independently of the checkout used to
compile Rust. `ROSM_REPOSITORY=/absolute/checkout` selects the complete `workers`,
`scripts` and `runtime-inputs` asset tree; invalid or relative selections fail without
falling back to another checkout. With no explicit selection, helpers are discovered
only relative to the executable, including a bundle `Resources` layout. Library callers
can use `Workspace::prepare_with_repository` to pin a root per prepared workspace;
that root remains attached to retained-build reopening and private helper launches.
Move the complete workers tree, including `overlay_integrity.py`, with the build.
This source-build behavior does not qualify signed packaging or the G1 release gate.
