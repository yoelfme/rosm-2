# Launch files as owned runs

Research date: 2026-10-20. Research input for [Launch files as owned runs](https://github.com/yoelfme/rosm-2/issues/114). It does not make the decision. No workbench code was changed. No cargo build or test was run. Two GUI programs were run under `env -i` on this machine for a few seconds each and stopped afterwards.

"Documented" means the cited source was read. "Measured" means the result came from a command run on this machine. "Inference" means a consequence proposed from the evidence. "Unverified" means an experiment is still required.

## Finding

`ros2 launch` is one Python process that spawns every `Node` and `ExecuteProcess` with a plain `subprocess.Popen` in its own process group, hands each child the launch process's own `os.environ`, and on `Shutdown` sends each child SIGINT, then SIGTERM after 5 s and SIGKILL after 10 s. ROSM-2's supervisor already owns a launcher's whole descendant tree by marker and ancestry and escalates SIGINT at 0 s, SIGTERM at 5 s and SIGKILL at 7 s. The two schedules nest: ROSM-2 signals the launch process once, the launch process fans SIGINT out, and only a tree that survives 5 s sees a second SIGTERM. **Inference:** wrapping `ros2 launch -n` as the owned program works with today's supervisor and today's record layout, and the first version is one new command builder, not a new supervisor.

**Measured:** `turtlesim_node` opens its Qt window under `env -i` with only the ROS variables the context sets. `gz sim -g` runs without `HOME` but cannot create `~/.gz/sim/8`, logs no file and starts with no default GUI config; with `HOME` pointed at a scratch folder it writes `gui.config` there. So the GUI allowlist is one variable, `HOME`, and it can point inside the run record.

Effort: wrap, 2 to 3 days; allowlist, 0.5 day; per-process logs in the record, 1 to 2 days; a native launch re-implementation, 15 to 25 days and not recommended.

## Sources and version discipline

- Installed launch 3.4.11, launch_ros 0.26.12, ros2launch 0.26.12 in the pinned prefix `.worktrees/native-feasibility/experiments/native-feasibility/.pixi/envs/default/lib/python3.12/site-packages` (`dist-info/METADATA`). Line numbers below are from these files. The lab environment `/Users/yoel/ros2-fsm-demo/.pixi/envs/default` holds launch 3.4.12 and ros2launch 0.26.13. Upstream heads at research time: ros2/launch `jazzy` [`41d58e3`](https://github.com/ros2/launch/tree/41d58e36823026aa81955133c3b27d8baa596899), ros2/launch_ros `jazzy` [`97b7584`](https://github.com/ros2/launch_ros/tree/97b758478d8bf343a1e83ab419210d790da53d80). **Unverified:** byte identity between the installed files and those heads.
- Gazebo Sim 8.10.0 in the lab environment (`lib/ruby/gz/cmdsim8.rb` line 34 `LIBRARY_VERSION = '8.10.0'`). Upstream gazebosim/gz-sim `gz-sim8` head [`3984434`](https://github.com/gazebosim/gz-sim/tree/3984434a2e9de3e7e771dfa59616b802d017e404): `src/gui/Gui.cc`, `src/cmd/cmdsim.rb.in`; gazebosim/gz-common `gz-common5` `include/gz/common/Util.hh`.
- Qt 5.15.15 in `/Users/yoel/ros2-turtlesim/.pixi/envs/default`; Qt documentation [QStandardPaths](https://doc.qt.io/qt-5/qstandardpaths.html).
- ROSM-2 at [`20d8393`](https://github.com/yoelfme/rosm-2/tree/20d8393): [`crates/rosm-runtime/src/supervision.rs`](../../crates/rosm-runtime/src/supervision.rs), [`crates/rosm-runtime/src/owned_processes.rs`](../../crates/rosm-runtime/src/owned_processes.rs), [`crates/rosm-runtime/src/context.rs`](../../crates/rosm-runtime/src/context.rs), [`crates/rosm-workspace/src/lib.rs`](../../crates/rosm-workspace/src/lib.rs), [`workers/workspace_operation.py`](../../workers/workspace_operation.py), [`crates/rosm-workbench/src/backend.rs`](../../crates/rosm-workbench/src/backend.rs), [`docs/development/workbench.md`](../development/workbench.md).
- Lab launch file `/Users/yoel/ros2-fsm-demo/ws/src/fsm_demo/launch/sim.launch.py` and the lab environment's `share/ros_gz_sim/launch/gz_sim.launch.py`.

## Question 1: what `ros2 launch` does to the process tree

**Documented, entry.** `ros2launch/command/launch.py` line 77 declares `-n, --noninteractive` with `default=not sys.stdin.isatty()`. `ros2launch/api/api.py` lines 162 to 165 build `launch.LaunchService(argv, noninteractive, debug)`, line 185 returns `launch_service.run()`, and that integer is the exit code of `ros2 launch`.

**Documented, spawn.** `launch/actions/execute_local.py` lines 569 to 578 call `async_execute_process(cmd=, cwd=, env=, shell=, emulate_tty=, stderr_to_stdout=False)`. That lands in `osrf_pycommon/process_utils/execute_process_nopty.py` lines 134 to 137: `Popen(cmd, stdin=PIPE, stdout=PIPE, stderr=PIPE, cwd=cwd, env=env, shell=shell, close_fds=False)`. No `start_new_session`, no `preexec_fn`, no `process_group`. Every child stays in the launch process's session and process group. The pty variant (`execute_process_pty.py` lines 38 to 50) only swaps the pipes for `pty.openpty()`.

**Documented, environment.** `launch/descriptions/executable.py` lines 194 to 205: when an action has no `env`, the child gets `dict(context.environment)`, plus `additional_env`. `launch/launch_context.py` line 207 returns `os.environ`, and `SetEnvironmentVariable` mutates that same `os.environ` (lines 168 to 189 push and pop copies). So children inherit the launch process's environment at spawn time, which under the supervisor is the cleared context environment plus whatever the launch file sets.

**Documented, `--ros-args`.** `launch_ros/actions/node.py` lines 206 to 212 append `--ros-args` and `-r <node name>`; lines 492 to 494 fill `__node:=<name>` and `__ns:=<namespace>`; lines 431 to 436 and 462 add `-p name:=value` or `--params-file <path>`. The command is `<prefix>/lib/<pkg>/<exe> <arguments> --ros-args -r __node:=x ...`.

**Documented, names.** `executable.py` lines 186 to 189 give each process `f'{name}-{counter}'` from a global counter. `execute_local.py` line 91 prefixes every output line with `'[{this.process_description.final_name}] {line}'`, hence `[robot_state_publisher-1]`.

**Documented, shutdown.** `launch/launch_service.py` lines 191 to 218 install handlers: SIGINT calls `_shutdown(reason='ctrl-c (SIGINT)', due_to_sigint=True)`; SIGTERM and SIGQUIT log "using {signame} can result in orphaned processes" and cancel the run task without signalling any child (lines 204 to 211). `_shutdown` emits one `Shutdown` event (lines 392 to 414). Each `ExecuteLocal` answers it in `__on_shutdown`, line 444 to 449: `send_sigint = not due_to_sigint or context.noninteractive`. So an interactive Ctrl-C sends no SIGINT, because launch assumes the terminal already delivered it to the foreground group; a non-interactive launch sends SIGINT to each child itself. `_shutdown_process` (lines 267 to 298) also arms two `TimerAction`s per process (lines 451 to 499): SIGTERM after `sigterm_timeout` (default 5 s, lines 85 to 88) and SIGKILL after `sigterm_timeout + sigkill_timeout` (default 10 s). Signals go to the one pid through `transport.send_signal` or `kill()` (lines 342 to 346).

**Documented, exit code.** `run_async` (lines 275 to 362) returns 1 only on an asyncio exception, a cancelled task, or an exception raised inside launch. A child that dies non-zero produces the log line `process has died [pid N, exit code M, cmd '...']` and a `ProcessExited` event (lines 592 to 601); the launch process still exits 0. **Inference:** `exit.json` for a wrapped launch carries the launch process's code, not any child's.

**Documented, `on_exit_shutdown`.** `gz_sim.launch.py` lines 133 to 146 set `on_exit=Shutdown()` on the `gazebo` `ExecuteProcess` when the argument is not `'false'`. `launch/actions/shutdown_action.py` lines 33 to 37 make that action emit a `Shutdown` event, so when Gazebo exits for any reason, every other process gets the schedule above. The lab passes `'on_exit_shutdown': 'true'` (`sim.launch.py` line 79). `gz_sim.launch.py` line 126 runs `'ruby ' + <gz> + ' sim'` with `shell=True` (line 142), so the tree under the launch process is `sh -c` → `ruby` → the server library loaded in that ruby process (`cmdsim8.rb` lines 593 to 594 call `runServer` in process for `-s`; the fork with `Process.setpgid(0, 0)` at lines 535 to 559 runs only in the both-at-once branch).

## Question 2: the supervisor's tree against that tree

**Documented, spawn.** `supervision.rs` lines 635 to 654: the guardian spawns the launcher with `env_clear()`, `envs(&spec.environment)`, the private marker `ROSM_OWNERSHIP_TOKEN`, piped stdio, and a `pre_exec` that restores default SIGINT and SIGTERM. The launcher is `python -I -B workers/workspace_operation.py <evidence>` (`lib.rs` lines 677 to 695). That worker spawns the selected command with `stdin=subprocess.DEVNULL` (`workspace_operation.py` lines 26 to 27), forwards SIGINT once to the child (lines 31 to 36), and writes `exit.json` with the child's return code (lines 40 to 42).

**Documented, ownership.** `owned_processes.rs` lines 1 to 2: "Run ownership survives setsid/reparenting. Only matching inherited markers or observed ancestry establish ownership". `inventory` (lines 86 to 129) owns a process when its pid and birth are known, or it carries the marker, and then repeats "parent is owned and parent birth matches" to a fixed point (lines 109 to 119). Neither process group nor session matters, so launch's shared group and Gazebo's fork are both covered.

**Documented, escalation.** `cleanup` (`supervision.rs` lines 327 to 480): the graceful step sends SIGINT to the launcher only (`graceful_signals` lines 319 to 325, `ownership.launcher` at line 369), through `dispatch` (lines 284 to 298), which signals one pid by audit token, never a group. Then `term_at = start + 5 s` (line 380) sends SIGTERM to every surviving owned process (lines 450 to 470), `kill_at = term + 2 s` sends SIGKILL to every survivor (lines 414 to 449), and two seconds after that the run is `UNRESOLVED_AFTER_KILL` (lines 21 to 23, 420 to 426). `supervise_input` gives the whole stop 9 s (lines 940 to 942).

**Inference, the merged timeline for `ros2 launch` as the owned command.**

| t | ROSM-2 | launch |
|---|---|---|
| 0 | SIGINT to the worker; worker forwards SIGINT to `ros2 launch`. | stdin is `DEVNULL`, so `noninteractive` defaulted to true and `send_sigint` is true: SIGINT to each child; per-process SIGTERM timers at 5 s, SIGKILL at 10 s. |
| 0 to 5 s | Waits. | Children exit; launch exits 0 once idle; worker writes `exit.json`. Normal case ends here. |
| 5 s | SIGTERM to every survivor, including `ros2 launch`. | `_on_sigterm` cancels the loop, logs "can result in orphaned processes", returns 1. Its own SIGTERM timers fire at about the same instant for children still alive. |
| 7 s | SIGKILL to every survivor. | Dead already. Its 10 s SIGKILL never runs. |
| 9 s | Unresolved. | |

Answer: the wrap works. ROSM-2 double-signals only in the slow path, and only with SIGTERM at 5 s, where the second TERM lands on a process already handling the first. There are two things to do on purpose. Pass `-n` explicitly instead of relying on `isatty()`, so the SIGINT fan-out does not depend on how stdin was wired. Accept that ROSM-2 is harsher than launch, 7 s to SIGKILL instead of 10 s; a Gazebo server unloading a large world has 5 s of grace, not 10. **Unverified:** how rclcpp's installed handler treats a second SIGTERM, and whether 5 s is enough for the lab's `obstacles` world.

## Question 3: environment for a C++ executable and a GUI

**Documented.** `context.rs` lines 203 to 229 set exactly: `PATH` (`<runtime_prefix>/bin:/usr/bin:/bin`), `AMENT_PREFIX_PATH`, `DYLD_LIBRARY_PATH`, `ROS_DISTRO`, `ROS_VERSION`, `ROS_DOMAIN_ID`, `RMW_IMPLEMENTATION`, `ROS_AUTOMATIC_DISCOVERY_RANGE`, `ROS_STATIC_PEERS`, `SKIP_DEFAULT_XML`, `PYTHONUNBUFFERED`, `RCUTILS_LOGGING_USE_STDOUT`, `RCUTILS_LOGGING_BUFFERED_STREAM`. `lib.rs` lines 659 to 662 and `workspace_operation.py` line 21 add `ROS_LOG_DIR=<evidence>/ros-logs`. No `HOME`, `TMPDIR`, `USER`, `XDG_*`, `GZ_*`, `QT_*`.

**Measured, Qt.** `turtlesim_node` from the turtlesim prefix ran under `env -i PATH AMENT_PREFIX_PATH ROS_LOG_DIR ROS_DOMAIN_ID RMW_IMPLEMENTATION ROS_AUTOMATIC_DISCOVERY_RANGE`. It logged "Starting turtlesim", System Events listed a window named `TurtleSim`, it was alive after 6 s, and it stopped on SIGINT. `strings` on `libQt5Core.5.15.15.dylib` names `HOME`, `TMPDIR`, `XDG_CONFIG_HOME`, `QT_PLUGIN_PATH`; `libQt5Gui` names `QT_QPA_PLATFORM`, `QT_QPA_PLATFORM_PLUGIN_PATH`, `QT_QPA_FONTDIR`, `QT_AUTO_SCREEN_SCALE_FACTOR`. The prefix ships `bin/qt.conf` with `Prefix = <prefix>`, which is why the cocoa platform plugin loads without `QT_PLUGIN_PATH`. The QStandardPaths page says `HomeLocation` "On Unix systems, this is equal to the HOME environment variable" and gives `~/Library/Preferences` and `~/Library/Application Support/<APPNAME>` for macOS; it says nothing about an unset `HOME`. Turtlesim writes none of those at start, so it does not care.

**Measured, Gazebo GUI.** `gz sim -g` from the lab environment under `env -i PATH AMENT_PREFIX_PATH ROS_LOG_DIR ROS_DOMAIN_ID`: stderr repeated `Missing HOME environment variable.No log file will be generated.` and printed `[Err] [Gui.cc:90] Failed to create the default config folder [/.gz/sim/8]`; the process was alive after 12 s and stopped on SIGINT. With `HOME=<scratch>` added it printed no error and created `<HOME>/.gz/auto_default.log` and `<HOME>/.gz/sim/8/gui.config`. **Documented:** upstream `Gui.cc` `defaultGuiConfigFile` builds the path from `common::env(GZ_HOMEDIR)` joined with `.gz/sim/<major>/gui.config`, returns `""` on that error, and `createGui` carries on with the empty default path; gz-common `Util.hh` defines `GZ_HOMEDIR` as `"HOME"` except on Windows. **Unverified:** whether a window was on screen in the no-`HOME` run; System Events refused assistive access for that query.

**Documented, Gazebo variables.** `bin/gz` lines 50 to 51 default `GZ_CONFIG_PATH` to `<prefix>/share/gz/`, so it is not needed from the prefix. `strings` on the libraries: `libgz-sim8` reads `GZ_SIM_RESOURCE_PATH`, `GZ_SIM_SYSTEM_PLUGIN_PATH`, `GZ_SIM_SERVER_CONFIG_PATH`, `GZ_SIM_RENDER_ENGINE_PATH`; `libgz-sim8-gui` reads `QT_QPA_PLATFORM`, `QT_AUTO_SCREEN_SCALE_FACTOR`, `XDG_SESSION_TYPE`; `libgz-rendering8-ogre2` reads `OGRE2_RESOURCE_PATH` and `GZ_RENDERING_RESOURCE_PATH`; `libgz-common5` reads `GZ_LOG_PATH`, `GZ_FILE_PATH`, `GZ_PLUGIN_PATH`. None of these was needed for `-g` to run from the prefix. `gz_sim.launch.py` lines 90 to 103 compose `GZ_SIM_SYSTEM_PLUGIN_PATH` from `LD_LIBRARY_PATH` (a Linux name, empty here) and `GZ_SIM_RESOURCE_PATH` from the ament index.

**Answer.** A compiled rclcpp executable needs nothing beyond the context plus `ROS_LOG_DIR`. A Qt window needs nothing more on macOS. The Gazebo GUI runs without `HOME` but is degraded; the allowlist that satisfies it is one variable, `HOME`, and **Inference:** it should point at a folder inside the run record (for example `<evidence>/home`), not at the user's home, so a run's `gui.config` and `auto_default.log` are evidence and the cleared-environment rule holds. `TMPDIR` is optional: Qt and macOS fall back when it is unset, as the turtlesim run shows.

## Question 4: per-process exit codes and logs in one record

**Documented, what launch writes.** `launch/logging/__init__.py` lines 55 to 61: the base is `ROS_LOG_DIR`, else `ROS_HOME/log`, else `~/.ros/log`. Lines 72 to 82 create `<base>/<YYYY-MM-DD-HH-MM-SS-ffffff>-<hostname>-<pid>/` and line 99 repoints `latest`. `launch.log` sits there (lines 303 to 311). Per-process files `<name>-<n>-stdout.log` exist only for `output='own_log'` or `'full'` (lines 379 to 389, 487 to 491). The `Node` default is `output='log'` (`execute_local.py` line 90): stdout to `launch.log`, stderr to the screen (lines 370 to 373). `OVERRIDE_LAUNCH_PROCESS_OUTPUT` (line 196) overrides every action's `output` from the environment. Exit codes appear only as the lines `process has finished cleanly [pid N]` and `process has died [pid N, exit code M, cmd '...']` (lines 593 to 598).

**Documented, the record today.** The worker opens `<evidence>/stdout.log` and `stderr.log` (`workspace_operation.py` line 20), writes `program.json` with the child pid (line 28) and `exit.json` (lines 40 to 42). The backend record at `backend.rs` line 1478 carries `kind`, `status` (`stopped` or `exited <code>`), `evidence`, `identity`, `command`, `stdout`, `stderr`; `load_history` scans every `workbench-run.json` under the runs directory (line 2295); `workbench.md` lines 343 to 352 fix the runs directory and the no-deletion rule.

**Inference.** With no code change, a wrapped launch already leaves: `stdout.log` holding every `[name-N]` line, `stderr.log`, `ros-logs/<stamp>/launch.log` because `ROS_LOG_DIR` is set, the rcl node logs next to it, and `exit.json` with the launch process's code. Per-process codes need a reader of `launch.log` for the two `process has ...` lines, or a `ProcessExited` listener; the cheapest listener is a tiny launch extension or a `--launch-prefix`-free wrapper that imports `launch_a_launch_file` and registers `OnProcessExit` to append `{name, pid, returncode}` to `<evidence>/processes.jsonl`. Setting `OVERRIDE_LAUNCH_PROCESS_OUTPUT=full` in the command environment gives one `<name>-N-stdout.log` and `-stderr.log` per process under `ros-logs/<stamp>/` without touching the launch file.

## Question 5: the macOS fact and the lab's variables

**Documented.** Installed `lib/ruby/gz/cmdsim8.rb` lines 520 to 527: when neither `-s` nor `-g` is given and the plugin ends with `.dylib`, it prints "On macOS `gz sim` currently only works with either the -s argument or the -g argument, you cannot run both server and gui in one terminal. See https://github.com/gazebosim/gz-sim/issues/44 for more info." and `exit(-1)`. Upstream the same block is in `src/cmd/cmdsim.rb.in` at the `gz-sim8` head, reported at lines 520 to 527; **unverified:** the exact upstream line numbers were counted by the fetch, not by `grep -n`.

**Documented.** `sim.launch.py` lines 118 to 130 set `TURTLEBOT3_MODEL=burger` and `GZ_SIM_RESOURCE_PATH=<turtlebot3_gazebo share>/models` with `SetEnvironmentVariable`, before Gazebo starts; lines 76 to 79 pass `gz_args='-s -r <world>'` on darwin and rely on a human to run `gz sim -g` elsewhere. **Inference:** the launch file cannot own the GUI on macOS without a second `ExecuteProcess`; whether that process belongs in the launch file (`gz sim -g` as a sibling action with `on_exit=Shutdown()`) or in ROSM-2 (a second owned program that joins the same record) is the design choice behind the issue's last open question. Owning it from the launch file keeps one tree, one Stop and one `exit.json`; it costs a `sys.platform` branch in every lab launch file.

## Question 6: effort

Estimates are for one developer who knows this repository, with tests and documentation.

- **(a) Wrap `ros2 launch` as the owned program: 2 to 3 days.** A `launch_command` next to `python_command` (`lib.rs` lines 504 to 545) that builds `<prefix>/bin/python -I -B -c "<prologue>; from ros2cli.cli import main; main()" launch -n <file> <args>` with the overlay `sys.path` prologue from the rosm2-cli report, the same `ROS_LOG_DIR`, and `kind: "launch"`. Start chooses it when the entry point kind is `LaunchFile` (`entry_points.rs` line 23). Stop is unchanged. One test against the real prefix under `ROSM_NATIVE_PREFIX`, as `ros_contexts` does.
- **(b) GUI environment allowlist: 0.5 day.** `HOME=<evidence>/home` added in `start_with` for every kind, or only for `launch`; one line in `ros-contexts.md` stating the rule and why the folder is inside the record.
- **(c) Per-process logs and exit codes in the record: 1 to 2 days.** `OVERRIDE_LAUNCH_PROCESS_OUTPUT=full` in the environment, an `OnProcessExit` hook that appends `processes.jsonl`, and the Runs view row that reads it. Half of this is the view.
- **(d) Native re-implementation of launch: 15 to 25 days, for comparison only.** Python launch files are arbitrary code (`OpaqueFunction`, `IncludeLaunchDescription`, substitutions, event handlers, lifecycle and composable nodes); a Rust port would have to run Python anyway to evaluate them. It buys nothing that (a) plus (c) does not, except not having `ros2 launch` in the tree.

## What this report could not verify

- Byte identity of the installed launch files with the `jazzy` heads cited.
- A window on screen for `gz sim -g` without `HOME`; only that the process ran and what it logged.
- rclcpp's response to a second SIGTERM, and whether 5 s of grace is enough for the lab's Gazebo world.
- The whole lab launch under the supervisor; the lab's packages are not in the pinned prefix (#113), so only `turtlesim_node` and `gz sim -g` were run, and from their own prefixes.
- Upstream `cmdsim.rb.in` line numbers.
- Graph view attribution: nodes started by launch carry `__node:=` names from the launch file and the run's `ROS_DOMAIN_ID`; whether the Graph view can map them back to the record was not examined.

## Recommendation and its boundary

This is a recommendation for a human decision.

**Recommendation:** one owned run for the launch file, wrapping `ros2 launch -n` as the owned program under the existing supervisor, with `HOME` inside the record as the only GUI addition and `OVERRIDE_LAUNCH_PROCESS_OUTPUT=full` plus a `processes.jsonl` for per-process evidence. Let the launch file own the macOS server-and-GUI split with a second `ExecuteProcess`, so Stop stays one tree.

**Boundary.** This assumes the lab's packages reach the workspace through #113 and that the Graph view question is answered separately. If the project later wants a record per process, (c) already names each process, so the split can happen in the view without a second supervisor.

## Decisions exposed by this investigation

- Does `HOME` inside the record satisfy the cleared-environment rule in `ros-contexts.md`, or does the rule gain an explicit GUI allowlist?
- Is 7 s to SIGKILL acceptable for simulation trees, or does a `launch` kind get a longer grace?
- Who owns `gz sim -g` on macOS: the launch file or ROSM-2?
- Is `processes.jsonl` part of the record contract in `workbench.md`?

These choices remain open. This report supports answering them. It does not assume the answers.
