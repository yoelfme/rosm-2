# A rosm2 command line that delegates to ros2

Research date: 2026-10-20. Resolves the delegation research input in [Terminal tab in the window and a rosm2 command line that delegates to ros2](https://github.com/yoelfme/rosm-2/issues/92). It does not make the decision. No workbench code was changed. No package was installed. The pinned prefix's `ros2` was run on domain 173 with controlled environments. The daemon it spawned was stopped afterwards.

"Documented" means the cited source was read. "Measured" means the result came from a command run on this machine. "Inference" means a consequence proposed from the evidence. "Unverified" means an experiment is still required.

## Finding

The `ros2` command line does not need an activated shell. It needs one Python interpreter whose `site-packages` holds the `ros2*` packages, `AMENT_PREFIX_PATH` for every package lookup, and a log directory. The window's resolved context already supplies `AMENT_PREFIX_PATH`, `ROS_DOMAIN_ID`, `RMW_IMPLEMENTATION`, `ROS_AUTOMATIC_DISCOVERY_RANGE`, `ROS_STATIC_PEERS` and `ROS_LOG_DIR`. **Measured:** `ros2 service list --no-daemon` and `ros2 topic list` exit 0 under that exact environment without `HOME`. So `ros2` runs under the cleared environment. Two things are missing for a complete delegation. The context has no `PYTHONPATH`, so overlay Python packages are invisible to `ros2` unless the wrapper inserts them the way `workspace_program.py` does. And the `ros2` daemon inherits the environment of whoever spawns it and lives for two hours on a port keyed by domain only. A wrapper must pass `--no-daemon` or own the daemon's lifetime.

Option (a), a Rust binary that resolves the selection and execs the prefix's `ros2`, reuses `rosm_runtime::context::resolve` and the launcher pattern that already exists in `crates/rosm-runtime/src/bin/rosm.rs`. Option (b) adds `rosm2`-native verbs over `rosm-workspace`. Its `start` and `stop` verbs need a control channel to the window that does not exist today. The name clash is real. Three binaries already compete for the family: the window is `rosm2`, the development launcher is `rosm`, and the distribution contract promises "an included `rosm` CLI".

Effort: option (a) is 2 to 3 days. Option (b) is 6 to 9 days, plus a decision on who owns a run started from the command line.

## Sources and version discipline

- ros2cli, branch `jazzy`, head commit [`a71e5b3c982384aa8081202f8b21a189f0eb7ce7`](https://github.com/ros2/ros2cli/tree/a71e5b3c982384aa8081202f8b21a189f0eb7ce7) (2026-10-18). Package version 0.32.13. All file links below point at this commit.
- The pinned prefix at `.worktrees/native-feasibility/experiments/native-feasibility/.pixi/envs/default` holds ros2cli, ros2service and ros2run 0.32.11 and rclpy 7.1.11 (`dist-info/METADATA` and `rclpy-7.1.11-py3.12.egg-info`). **Measured:** the nine ros2cli, ros2pkg and ros2run files cited below are byte-identical between the prefix and the jazzy head. Line numbers therefore apply to both.
- rcl, branch `jazzy`, head commit [`18d96c9c2b98e616324ae9a2c7701dd0b0886ff0`](https://github.com/ros2/rcl/tree/18d96c9c2b98e616324ae9a2c7701dd0b0886ff0): `discovery_options.c`, `localhost.c`, `domain_id.c`. The docs.ros.org discovery tutorial could not be fetched, so the source is cited instead.
- ROSM-2 at commit [`8fb8949`](https://github.com/yoelfme/rosm-2/tree/8fb89492f3fb6278f5372bd8f2d503e59c58878e): [`crates/rosm-runtime/src/context.rs`](../../crates/rosm-runtime/src/context.rs), [`crates/rosm-runtime/src/bin/rosm.rs`](../../crates/rosm-runtime/src/bin/rosm.rs), [`crates/rosm-workspace/src/lib.rs`](../../crates/rosm-workspace/src/lib.rs), [`crates/rosm-workspace/src/main.rs`](../../crates/rosm-workspace/src/main.rs), [`crates/rosm-workbench/src/backend.rs`](../../crates/rosm-workbench/src/backend.rs), [`crates/rosm-workbench/src/settings.rs`](../../crates/rosm-workbench/src/settings.rs), [`crates/rosm-workbench/src/main.rs`](../../crates/rosm-workbench/src/main.rs), [`crates/rosm-workbench/Cargo.toml`](../../crates/rosm-workbench/Cargo.toml), [`workers/workspace_program.py`](../../workers/workspace_program.py), [`docs/development/ros-contexts.md`](../development/ros-contexts.md), [`docs/development/ros-relocation.md`](../development/ros-relocation.md), [`docs/product/distribution.md`](../product/distribution.md).
- Apple, [Bundle Structures](https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFBundles/BundleTypes/BundleTypes.html) and [TN2206 macOS Code Signing In Depth](https://developer.apple.com/library/archive/technotes/tn2206/_index.html). Both are archived documents and still the ones that state bundle layout rules in text.
- Microsoft, [Visual Studio Code on macOS](https://code.visualstudio.com/docs/setup/mac), section "Launching from the command line".

## Question 1: how ros2 resolves its environment

**Documented.** `bin/ros2` in the prefix is a two-line console script. Its shebang is the prefix's own `bin/python`, and it calls `ros2cli.cli.main`. The interpreter finds `site-packages` from its own location. **Measured:** with an empty environment, that interpreter's `sys.path` holds only the prefix's `lib/python3.12` entries. No `PYTHONPATH` is needed for the prefix's own packages.

**Documented.** Verbs are discovered through Python entry points, not through the file system or `PATH`. `cli.py` line 52 calls `add_subparsers_on_demand` for the group `ros2cli.command`. `entry_points.py` line 66 asks `importlib.metadata.entry_points()` for the group, and line 47 walks every installed distribution. A command such as `service` is the `ros2cli.command` entry point of the `ros2service` distribution, and `list` is a `ros2service.verb` entry point. So a verb exists when its distribution is importable. ([cli.py](https://github.com/ros2/ros2cli/blob/a71e5b3c982384aa8081202f8b21a189f0eb7ce7/ros2cli/ros2cli/cli.py), [entry_points.py](https://github.com/ros2/ros2cli/blob/a71e5b3c982384aa8081202f8b21a189f0eb7ce7/ros2cli/ros2cli/entry_points.py))

**Documented.** The table lists each variable, who reads it, and what happens without it.

| Variable | Reader | Without it |
|---|---|---|
| `AMENT_PREFIX_PATH` | `ament_index_python/search_paths.py` lines 28 to 31 raise `EnvironmentError` when it is unset or empty. `ros2pkg/api/__init__.py` line 44 joins `<prefix>/lib/<package>` for executables. `sros2/__init__.py` line 26 asks for its share directory at import. | `ros2 --help` prints `Failed to load entry point 'security'` and still works. `ros2 run`, `ros2 pkg` and `ros2 interface` fail. |
| `PYTHONPATH` | The interpreter, only without `-I`. **Measured:** `PYTHONPATH=/tmp/leak` reaches `sys.path` through `bin/ros2` and does not reach it with `python -I`. | Prefix packages work. Overlay Python packages are invisible. |
| `ROS_DOMAIN_ID` | `rcl/src/rcl/domain_id.c` line 25. `ros2cli/helpers.py` line 24 defaults it to 0. `ros2cli/daemon/__init__.py` lines 34 to 37 add it to port 11511. | Domain 0. |
| `RMW_IMPLEMENTATION` | `rmw_implementation`. **Measured:** the prefix's rclpy reports `rmw_fastrtps_cpp` when it is unset. The prefix also ships `librmw_cyclonedds_cpp.dylib` and `librmw_fastrtps_dynamic_cpp.dylib`. | The default happens to match the window's choice. The wrapper should still set it. |
| `ROS_AUTOMATIC_DISCOVERY_RANGE`, `ROS_STATIC_PEERS` | `rcl/src/rcl/discovery_options.c` lines 34 to 35. An empty range means `SUBNET` unless rcl was compiled with `RCL_DEFAULT_DISCOVERY_RANGE` (lines 62 to 67). `ros2cli/helpers.py` lines 127 to 155 warn when the range is `OFF` with no peers. | Subnet discovery. The window selects `LOCALHOST`. |
| `ROS_LOCALHOST_ONLY` | `rcl/src/rcl/localhost.c` line 25. Older variable, still read. | Not needed. The window does not set it. |
| `HOME` or `ROS_LOG_DIR` | rcl logging. **Measured:** with neither, `ros2 service list --no-daemon` fails with `failed to initialize logging: Failed to get logging directory`. With `HOME` only, logs go to `~/.ros/log`. With `ROS_LOG_DIR` only, it exits 0. | Every verb that creates a node fails. |
| `PATH` | `ros2 run` does not use it. `ros2run/api/__init__.py` line 64 runs the absolute path from the ament index. **Measured:** `ros2 run demo_nodes_py talker` publishes with `PATH=/usr/bin:/bin`. | Only matters for verbs that shell out, and for the user typing `ros2` directly. |
| `DYLD_LIBRARY_PATH` | The loader. **Measured:** rclpy loads without it in the prefix. | Needed only if an overlay's native library has no usable rpath. Unverified. |

**Documented.** `ros2 run` needs nothing beyond `AMENT_PREFIX_PATH`. It resolves `<prefix>/lib/<package>/<executable>` and calls `subprocess.Popen` with the inherited environment (`ros2run/api/__init__.py` lines 40 to 76). It forwards Ctrl-C by waiting, not by signalling. The talker started that way kept running after an `INT` to the `ros2` process during this research and needed a direct `TERM`. **Inference:** a `ros2 run` child outside the supervisor is an unowned process from ROSM-2's point of view.

**Documented, the daemon.** `NodeStrategy` (`node/strategy.py` lines 31 to 39) spawns a daemon when none answers on `127.0.0.1:11511 + ROS_DOMAIN_ID`. `daemonize.py` line 105 builds `[sys.executable, '-c', ...]` and line 131 calls `subprocess.Popen` without an `env` argument, so the daemon keeps the spawner's environment. `daemon/__init__.py` line 70 gives it a two-hour idle timeout. Its command line carries only `--ros-domain-id` and `--rmw-implementation` (`node/daemon.py` lines 166 to 168). **Measured:** `ros2 service list` under the cleared environment spawned a daemon on domain 173 that `ros2 daemon status` then reported running. **Inference:** two selections with the same domain and different overlays share one daemon. The second caller receives graph answers from the first caller's environment for up to two hours. `--no-daemon` avoids this at the cost of a direct node per call with a 0.5 s spin (`node/direct.py` lines 23 and 60).

## Question 2: does ros2 run under the window's context

**Documented.** `context::resolve` builds the environment at `context.rs` lines 203 to 229. It sets `PATH` to `<runtime_prefix>/bin:/usr/bin:/bin`, `AMENT_PREFIX_PATH` and `DYLD_LIBRARY_PATH` to the overlays followed by the runtime prefix, `ROS_DISTRO`, `ROS_VERSION`, `ROS_DOMAIN_ID`, `RMW_IMPLEMENTATION=rmw_fastrtps_cpp`, `ROS_AUTOMATIC_DISCOVERY_RANGE`, `ROS_STATIC_PEERS`, `SKIP_DEFAULT_XML`, `PYTHONUNBUFFERED` and two rcutils logging switches. It sets no `HOME` and no `PYTHONPATH`. `observe` adds `ROS_LOG_DIR` inside the evidence directory (line 263). `python_command` in `rosm-workspace/src/lib.rs` lines 466 to 510 does the same for owned programs and runs `python -I -B -u workers/workspace_program.py <context.json> <script>`. `workspace_program.py` line 19 inserts the overlay and runtime `site-packages` into `sys.path` in process. [ros-contexts.md](../development/ros-contexts.md) line 40 states the rule: "The selected Python runs with `-I -B`, an exact environment, and a selected cwd."

**Measured.** Under exactly those variables, with `HOME` present, `ros2 service list --no-daemon` exits 0 and `ros2 --help` prints no entry point warning. Under those variables with `ROS_LOG_DIR` and without `HOME`, it exits 0. The `-I` form, `python -I -B -c "from ros2cli.cli import main; ..." topic list --no-daemon`, exits 0 and lists `/parameter_events` and `/rosout`.

**Answer.** Yes, `ros2` runs under the cleared environment. The earlier open question is closed. Three gaps remain:

1. **Overlay Python packages.** The context relies on `sys.path` insertion inside the worker. `bin/ros2` has no such step. So `ros2 interface show my_pkg/srv/X` or `ros2 run my_pkg node.py` for a workspace package fails to import the generated module. The wrapper either sets `PYTHONPATH` to the overlay `site-packages` directories, which breaks the `-I` rule, or it runs the interpreter with `-I -B -c` and inserts the paths itself, which keeps the rule. **Inference:** the second form is a ten-line Python prologue equal to `workspace_program.py` lines 1 to 19 without the hash checks, or with them.
2. **Log directory.** The wrapper must set `ROS_LOG_DIR`. Without it the command fails unless `HOME` leaks in.
3. **The daemon.** The wrapper must pass `--no-daemon`, or spawn and stop its own daemon with the context applied, or accept stale answers.

**Unverified.** Whether overlay native libraries built by colcon on macOS need `DYLD_LIBRARY_PATH`. The context sets it, so a wrapper that copies the context carries it. Note that macOS strips `DYLD_*` variables when it execs a system binary such as `/usr/bin/env`. The prefix's shebang execs the prefix interpreter directly, so the variable survives there.

## Question 3: design options

What each option must find is the same. The window keeps the selection in memory only. `backend.rs` line 739 stores `selection_path` in the published state, and `SelectRuntime` reads the JSON from the path the user picked. `settings.rs` lines 16 to 22 and 45 write one file, `~/Library/Application Support/ROSM-2/settings.json`, that maps a workspace root to its `Layout` and nothing else. The runs directory is `<workspace>/.rosm/runs` or the explicit `evidence_root` (`backend.rs` lines 427 to 434). So no file today tells a second process which selection the window applied. **Inference:** every option needs one addition on the window side. The least invasive is a new sibling map in `settings.json`, keyed by workspace root, that records the selection path and the runs directory when `SelectRuntime` succeeds. The file is versioned, so the write is additive under `SETTINGS_VERSION` or a bump to 2.

The lookup order that keeps the command line honest is: `--selection <path>` argument, then an environment variable such as `ROSM2_SELECTION` that a window-owned Terminal tab exports, then the settings entry for the workspace that contains the current directory. The explicit argument always works without the window.

Records. `load_history` (`backend.rs` lines 2028 to 2068) lists every direct child of the runs directory that holds a `workbench-run.json` of at most 16 KiB, marks it historical, and rewrites a status of `starting`, `building` or `active` to "interrupted or outcome unknown". So a command line that writes a `cli-<nanoseconds>-<n>` folder with a `workbench-run.json` of `kind: "cli"` appears in the Runs view on the next history load without any new reader. Listing verbs such as `service list` are observations and need no record. Verbs that change the system, such as `service call`, `param set`, `lifecycle set` and `run`, are the ones worth a record.

### (a) A Rust binary that execs the prefix's ros2

Reads the selection JSON, calls `rosm_runtime::context::resolve` for the identical environment and context id, adds `ROS_LOG_DIR` under the record folder, and execs `<runtime_prefix>/bin/python -I -B -c <prologue> <verbs unchanged>` with `--no-daemon` appended for the verbs that accept it. `rosm.rs` lines 176 to 210 already show the pattern: build a `BTreeMap`, write `selected-launch.json`, `env_clear()`, `envs()`, `exec()`. The verbs are passed through unchanged, so every ros2 extension in the prefix works on day one.

Shared with the window: the selection file, `context::resolve`, the context id, the runs directory and the record format. Not shared: the supervisor. The `ros2` process replaces the wrapper and nothing owns it. A record written before the exec cannot carry the exit code unless the wrapper forks instead of execs.

### (b) The same plus rosm2-native verbs

`rosm2 runs list` reads the `workbench-run.json` files the same way `load_history` does. `rosm2 record show <id>` prints one. `rosm2 start <program> [args]` reuses `Workspace::open`, `prepare`, `open_build` and `launch_python` as `rosm-workspace/src/main.rs` already does in 81 lines, and drives the `OwnedOperation` until exit. `rosm2 run <package> <executable>` can become an owned run by building a `LaunchSpec` from the ament index path instead of calling `ros2 run`.

Shared with the window: everything in (a) plus the supervisor, `OwnedOperation`, the evidence layout and `built-context.json`. The limit is ownership. `OwnedOperation` owns the supervisor's control pipe (`lib.rs` line 534 comment: "Dropping it invokes existing owner-loss cleanup"). A run started by the command line dies when the command line exits, and `rosm2 stop` cannot reach a run the window owns, because no control socket exists between processes. **Inference:** (b) needs either a rule that the command line only stops what it started, or a new local control channel in the window. That is a design decision, not a coding detail.

### (c) A Python entry point inside the prefix

A `rosm2` console script in the pinned prefix, next to `ros2`, that reads the selection JSON and calls `ros2cli.cli.main` after fixing `sys.path` and `os.environ`. This is the smallest code. It costs a package in `runtime-inputs/ros/pixi.toml` and a lock change, so it changes the runtime lock digest that `context::resolve` hashes and that `rosm.rs` verifies. It cannot call `context::resolve`, so it reimplements the environment list in Python and the two copies can drift. It cannot start owned runs. It is the right shape only if the project wants `ros2`-style extensibility inside the prefix and accepts a second environment builder.

## Question 4: the name clash

**Documented.** `crates/rosm-workbench/Cargo.toml` lines 26 to 28 name the window binary `rosm2` since [`8fb8949`](https://github.com/yoelfme/rosm-2/commit/8fb89492f3fb6278f5372bd8f2d503e59c58878e). Its `main.rs` line 11 accepts `rosm2 [startup.json]` and nothing else. `crates/rosm-runtime/src/bin/rosm.rs` line 141 requires its own path to be `<App>/Contents/MacOS/rosm`. `distribution.md` line 13 promises "an included `rosm` CLI" and line 56 says "The shipped CLI uses the same manifests, project resolution, process supervisor, diagnostics, and logs as GPUI. An explicit activated shell or `rosm exec` context exposes the declared familiar `ros2`, `colcon`, and Python commands". **Measured:** 22 lines in 16 files name `rosm2` at `8fb8949`, and most of them are experiment files that mean something else.

| Option | What changes | Cost | Note |
|---|---|---|---|
| The command line takes `rosm2`. The window becomes another binary, opened by `rosm2 open <workspace>`. | Rename the `[[bin]]` in `Cargo.toml` and four documentation lines. `open` runs `open -n -a <App> --args <startup.json>` or execs the bundle executable. | Small. One commit reverses #87. | This is the VS Code pattern. The `code` script lives at `Visual Studio Code.app/Contents/Resources/app/bin` and a palette action symlinks it into `PATH`. The user's shell file is edited only on request, which matches `distribution.md` line 56. |
| The command line is `rosm2-cli`, or `rosm` as `distribution.md` already says. | Nothing in the window. `rosm` collides with the development launcher binary. | Smallest now. | People type the product name. A `-cli` suffix is what the issue tries to avoid. Reusing `rosm` requires retiring or renaming the manifest launcher. |
| The window stays `rosm2` and gains subcommands. | `main.rs` branches on `argv[1]` before `ui::run`. | Smallest code. | The GPUI binary links scene, bridge, zstd and mcap. Every `rosm2 service list` pays that binary's load. Whether GPUI runs static initialisers before `main` is unverified. The command line and the window then share one executable and one crash surface. |

**Documented, bundles.** Apple's bundle document says of `Contents/MacOS`: "you may put other standalone executables (such as command-line tools) in this directory as well." TN2206 lists `Contents/MacOS` and `Contents/Helpers` as the standard places for "Helper apps and tools", says nested code "must already be signed correctly or the signing attempt will fail", and says Gatekeeper rejects bundle symlinks that point outside the bundle except into `/System` and `/Library`. A symlink from `/usr/local/bin/rosm2` into the bundle points inward, so that rule does not apply to it. TN2206 also advises keeping scripts in `Contents/Resources`, not `Contents/MacOS`. **Inference:** a Rust helper goes in `Contents/MacOS` or `Contents/Helpers`, signed before the app, with the hardened runtime. It finds the app's `Resources` and the runtime payload from its own path, as `rosm.rs` does. Option (c) would ship as a script inside the payload, which already sits outside the bundle under Application Support (`distribution.md` line 40).

## Question 5: effort and risks

Estimates are for one developer who knows this repository, with tests and documentation, and no cargo build measured here.

**Option (a): 2 to 3 days.**

- Day 1: a `rosm2` binary in a new crate or in `rosm-runtime`. Selection lookup by argument, environment variable and settings entry. `context::resolve`, the `-I -B -c` prologue with overlay paths, `ROS_LOG_DIR`, `--no-daemon`, `selected-launch.json`, exec. The settings sibling map on the window side.
- Day 2: the `cli-*` record for mutating verbs, written by a fork-and-wait variant so the exit code lands in the record. Tests that drive the real prefix under `ROSM_NATIVE_PREFIX`, as `ros_contexts` does.
- Day 3, if taken: the rename and `rosm2 open`, documentation in `docs/development`, the GLOSSARY line.

**Option (b): 6 to 9 days.**

- Days 1 to 3: option (a).
- Days 4 to 5: `runs list`, `record show`, `start` over `rosm-workspace`, with the record written in the window's format and the build record marked in use.
- Days 6 to 7: `run <package> <executable>` as an owned run through a `LaunchSpec`, with the ament index lookup in Rust.
- Days 8 to 9: `stop` and the ownership rule. If the decision is a control channel in the window, add 3 to 5 days that are not in this estimate.

**Risks.**

1. Daemon staleness across selections on one domain. Mitigation: `--no-daemon` by default, or a daemon per context id, which ros2cli does not support without a port change.
2. Two environment builders if option (c) or any Python prologue grows logic of its own. Mitigation: the prologue inserts paths only, and Rust owns every variable.
3. Records written by two processes into one runs directory. `load_history` tolerates it, but a live `cli-*` record shows as "interrupted or outcome unknown" if the window loads history while the command runs.
4. Overlay native libraries on macOS. Unverified whether `DYLD_LIBRARY_PATH` from the context is enough or even needed.
5. The name. A rename now is one commit. A rename after a release is a migration.
6. Unowned `ros2 run` children. Mitigation: route `run` through the supervisor in option (b), or document that `rosm2 run` is the one verb that leaves ROSM-2's ownership.

## What this report could not verify

- Overlay packages. No workspace overlay was built here, so `ros2 interface show` and `ros2 run` against an overlay package were not run. The `sys.path` claim comes from reading `workspace_program.py` and the `-I` measurement.
- `DYLD_LIBRARY_PATH` for overlay native libraries.
- GPUI static initialisation cost if the window binary gains subcommands.
- `ros2 service call` against a live server under the context. Only listing verbs and `ros2 run` were run.
- Signing and notarisation of a helper in a bundle. Only the documents were read.
- Whether docs.ros.org states a different default discovery range than the rcl source. The site refused the fetch.

## Recommendation and its boundary

This is a recommendation for a human decision.

**Recommendation:** build option (a) first, as a Rust binary, with the selection lookup order argument, environment variable, settings entry. Make `--no-daemon` the default. Insert overlay paths through a `-I -B -c` prologue so the `-I` rule in `ros-contexts.md` holds. Write a record only for verbs that change the system. Decide the name before the first commit, and prefer the VS Code shape: `rosm2` is the command line, the window is opened by `rosm2 open`.

**Boundary.** This recommendation assumes the Terminal tab decision in the same issue does not change the lookup order. If the window exports the selection to a shell it owns, the environment variable path is the one that tab uses and the settings entry is for external terminals only. Option (b) is worth its cost only after the ownership rule for command-line runs is decided. Option (c) is the right shape only if the project wants extensibility inside the prefix more than a single environment builder.

## Decisions exposed by this investigation

- Who owns a run that the command line starts, and can the window stop it?
- Does a listing verb leave a record, or only a verb that changes the system?
- Is `--no-daemon` acceptable as the default, with its 0.5 s spin per call?
- Which binary carries the name `rosm2`, and what happens to the `rosm` launcher and the `rosm` CLI promised in `distribution.md`?
- Does the settings file gain a per-workspace selection entry, or does the window write a marker inside `.rosm`?

These choices remain open. This report supports answering them. It does not assume the answers.
