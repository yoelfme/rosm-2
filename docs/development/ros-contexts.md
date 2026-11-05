# Native ROS observation contexts

`rosm-supervisor ros-context <selection.json> <new-evidence-directory>` resolves
and starts the narrow no-simulation observer from issue #27. This is the native
macOS/Python 3.12/Jazzy/Fast DDS engineering path, not a packaged runtime, a
complete ROS inspector, or a passed C03/C14/C15 release case.

The public selection is explicit. A `runtime_prefix`, `runtime_lock` or `cwd`
that is not absolute resolves against the folder of the selection file;
overlays are absolute (#188).

```json
{
  "runtime_prefix": "/absolute/locked/pixi/prefix",
  "runtime_lock": "/absolute/runtime-inputs/ros/pixi.lock",
  "overlays": ["/absolute/first/install/interface_package", "/absolute/second/install/interface_package"],
  "domain": 71,
  "discovery": {"range": "LOCALHOST", "static_peers": []},
  "cwd": "/absolute/working/directory",
  "context_generation": 1,
  "run": null
}
```

An overlay entry is an installed prefix, in first-match order. Use one entry per
package for an isolated colcon installation, or its merged prefix for a merged
installation. Directory symlinks are currently rejected explicitly; regular
installed files and file symlinks are content hashed. Python bytecode caches do
not define an interface identity. The adapter does not invoke `setup.bash`, infer
overlays from a shell, install packages, or build the user's project.

The context ID hashes the runtime lock, installed package metadata, native
Python/rclpy/RMW artifact identities, ordered overlay file identities, domain and
discovery selection. Every installed Conda package URL and checksum must occur as a
`- conda:` record of the selected Pixi lock version 7, whichever file the
selection names. A changed selection creates a distinct context ID and
fresh process. A caller selects the context generation and, independently, an
optional run ID/generation; neither run identity nor a reset generation changes
the environment content identity. Reopening/restarting advances the applicable
generation explicitly. The shared supervisor rejects mismatched identities and
never resumes an invalidated worker automatically.

The selected Python runs with `-I -B`, an exact environment, and a selected cwd.
The adapter inserts only the selected Python overlay paths. ROS logs go inside
the evidence directory; ambient ROS, Python, loader, user-site, shell and
discovery settings are excluded. Fast DDS default XML search is disabled. The
worker requires core rclpy and the loaded Fast DDS RMW image to come from the
locked runtime. It reports actual Python/rclpy/RMW versions, paths and native
hashes in its handshake. Full clean-machine relocation/signing remains later
distribution work.

Every owned run of a workspace, a build, a program or a launch file, gets one
addition to that cleared environment (#129): `HOME`, set to the workspace's
`.rosm/home` folder, created when the run starts and shared between runs, so a
window program keeps its layout and writes nothing into the real home. Nothing
else ambient is added. A console session and an install do not clear the
environment: they keep the window's own `HOME` for the user's shell and pixi's
caches. The Scene view's render worker keeps the real user `HOME`, because
Ogre writes its log there; the simulation coordinator's Harmonic worker and
the gz server it starts get the `HOME` of the table below (#199).
Every owned run stops on one schedule:
the interrupt at 0 seconds, the terminate at 5 seconds and the kill at 10 seconds,
each signal sent to every surviving owned process at once.

A program started beside an open simulation (#192, spec #181) runs in the
simulation's context, not the workspace selection's. Its domain and discovery
range are the coordinator's observed ROS selection, so it joins the
simulation's domain and sees `/clock` and the bridged topics by construction.
Its overlays are the workspace's, the build's `install` overlay first on
`AMENT_PREFIX_PATH` and the runtime prefix after it, so a package built in the
workspace is found. The runtime prefix and lock stay the selected runtime's,
which the simulation configuration reads too (#189). With a simulation open,
an empty arguments field is pre-filled once with
`--ros-args -p use_sim_time:=true` for a script or a console script, never for
a launch file, so the program's timers follow simulation time (#194); the
field stays editable. The `helpers` of a simulation configuration (#201,
[reset.md](reset.md)) run under this program-beside-simulation context: the
coordinator starts them with its recorder's ROS environment, the workspace
overlays first on `AMENT_PREFIX_PATH` and the runtime prefix after them, the
workspace's `.rosm/home` as `HOME`, from the configuration file's folder.

`context.json` persists effective identities and the selection. The exact argv,
cwd and non-secret environment are in `selected-launch.json`; the existing
supervisor retains its own launch copy, worker stdout/stderr, requests, events,
process inventory and shutdown evidence under `supervisor/`. These directories
must be new, so an invocation cannot overwrite earlier evidence.

After `ready`, send the existing newline-delimited protocol on stdin, using the
identity from that event and increasing numeric request IDs:

```json
{"type":"request","request_id":"1","identity":{"context_id":"ros-<from-ready>","context_generation":1,"run":null},"operation":"graph","arguments":{},"timeout_ms":10000}
{"type":"request","request_id":"2","identity":{"context_id":"ros-<from-ready>","context_generation":1,"run":null},"operation":"sample","arguments":{"topic":"/native_sample","type":"std_msgs/msg/String"},"timeout_ms":10000}
{"type":"stop"}
```

`graph` observes actual nodes, topics and publisher endpoints, including type
hashes, graph endpoint GIDs and reliability/durability. Names do not establish
ownership. `sample` takes one bounded preview using native generated support.
It reads the generated type descriptor from the selected ament prefix, verifies
Python/native support resolve to that same prefix, and compares all discovered
publisher type hashes before subscribing. It subscribes to raw CDR and checks
the publisher set again before native deserialization. Known conflicts,
unverified local/remote hashes, missing support, missing producers/samples and
disconnected workers produce distinct failures. Changed overlay artifacts fail
the request and invalidate the process, requiring a newly resolved context.

Overlay verification runs on a single bounded background gate, so traversal and
content reads cannot block the executor's heartbeat or owner-input handling. An
unchanged digest is reused only while device/inode, size, nanosecond mtime/ctime
and symlink metadata match; changed metadata requires content re-verification.
Each scan still compares complete file membership with the resolved manifest.
Graph completion and captured raw sample decoding wait for a successful check;
changed/missing artifacts remain a context failure. At most one raw preview waits
on the gate; live preview retains its declared lossy QoS. Stop does not join a
blocked filesystem thread, and the supervisor keeps its existing cleanup bound.

Jazzy's installed `MessageInfo` provides source/receive timestamps and sequence
information but **no publisher GID**. `verified_publishers` records graph endpoint
evidence, not per-sample sender attribution. Discovery is asynchronous: the
adapter rejects conflicting/unverified endpoints once discovered and does not
claim a security boundary against undiscovered or dishonest DDS participants.
There is no authentication of a remote peer's advertised type hash.

The control transport is limited to 64 KiB frames. A preview exceeding this
bound fails visibly rather than establishing image/cloud support. The current
preview uses reliable/volatile depth-10 QoS; arbitrary QoS negotiation,
continuous subscriptions, recording, service/action/lifecycle inspection and
LAN qualification remain later work.

## Harmonic server environment

The simulation coordinator (`rosm-supervisor reset-run`) starts the Harmonic
worker, and the worker starts `gz sim -s`, with exactly the variables below and
nothing ambient (#199, spec #182). The rule is this table; the function
`server_environment` in `crates/rosm-runtime/src/reset.rs` builds it and a
drift test fails when the two disagree. `<harmonic_prefix>` is the
configuration's `harmonic_prefix`, by default the runtime prefix;
`<ros_prefix>` is the runtime selection's `runtime_prefix`; `<workspace>` is the
runtime selection's `cwd`.

| Variable | Value |
| --- | --- |
| `PATH` | `<harmonic_prefix>/bin:/usr/bin:/bin` |
| `CONDA_PREFIX` | `<harmonic_prefix>` |
| `GZ_PARTITION` | the run's partition, `rosm-reset-<pid>-<monotonic ns>` |
| `GZ_IP` | `127.0.0.1` |
| `PYTHONUNBUFFERED` | `1` |
| `PYTHONDONTWRITEBYTECODE` | `1` |
| `GZ_SIM_RESOURCE_PATH` | `<harmonic_prefix>/share/gz/gz-sim8/worlds`, then every `<ros_prefix>/share/<package>/models` folder that exists, sorted by package name, then the configuration's resolved `resource_paths` in their written order (#200), joined with `:` |
| `OGRE2_RESOURCE_PATH` | `<harmonic_prefix>/lib/OGRE-Next` |
| `GZ_RENDERING_RESOURCE_PATH` | `<harmonic_prefix>/share/gz/gz-rendering8` |
| `GZ_SIM_SYSTEM_PLUGIN_PATH` | `<harmonic_prefix>/lib/gz-sim-8/plugins:<ros_prefix>/lib` (the ROS system plugins, such as `gz_ros2_control-system`, #325) |
| `HOME` | `<workspace>/.rosm/home`, created when missing |

The coordinator adds the variables of the simulation's ROS context to the
server's environment (#325): each `ROS_*` variable, `AMENT_PREFIX_PATH`,
`RMW_IMPLEMENTATION` and `SKIP_DEFAULT_XML`, with the values that a helper
gets. A ROS system plugin, such as `gz_ros2_control`, runs a ROS node inside
the server, and that node must join the simulation's domain and find its
controllers on the ament path. The server keeps its own `PATH` and `HOME`, and
gets no `DYLD_LIBRARY_PATH`. Without these variables and `<ros_prefix>/lib`, the
server writes "Failed to load system plugin [gz_ros2_control-system] : Could
not find shared library" (the #325 probe).

Why these values (the #198 experiment on this Mac, gz-sim 8.10): the Harmonic
prefix has a `share/gz/gz-sim8/worlds` folder and no `models` folder;
`<ros_prefix>/share` alone does not resolve `model://turtlebot3_burger`, and
`share/turtlebot3_gazebo/models` does, so each package's `models` folder is
listed; the three Ogre and plugin paths are the ones the Scene view's render
worker derives from the same prefix, and without them the sensors system's
`ogre2` renderer fails to load and a `gpu_lidar` kills the server; a fresh
empty `HOME` works, and the server writes `.gz/rendering/ogre2.log`,
`.gz/sim/log/` and `.sdformat/sdformat.log` into it. The public
`harmonic.launch.json` keeps every value of the table except `HOME`, which
the redaction rule hides by name because a console session's `HOME` is the
user's real home; its value here is the rule above.

## Reproduce the native contract

Reuse an already provisioned prefix matching `runtime-inputs/ros/pixi.lock`;
these commands neither install dependencies nor modify global settings:

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
ROSM_NATIVE_PREFIX=/absolute/existing/native/prefix \
  cargo test --locked --test ros_contexts -- --ignored --nocapture
```

The native test is ignored in the ordinary suite because it requires the native
closure and macOS SDK. Running it explicitly without `ROSM_NATIVE_PREFIX` fails;
an ignored test is not counted as a native pass. It builds two real versions of
`rosm_context_interfaces` with colcon/native generators in a new directory,
starts external publishers on domains 71–74, and exercises the CLI with real
rclpy workers. No ROS implementation or samples are mocked. It retains every
scenario's raw artifacts, exact commands, source hashes and process audit under
`target/ros-context-evidence/test-*`.

Individual reproductions use `scripts/build-context-fixtures.py --prefix ...
--output <new-build-directory>`, then `scripts/check-ros-contexts.py --binary
target/debug/rosm-supervisor --prefix ... --fixtures <build-directory> --case
<ordinary|lock|custom|mutation|faults|identity|core-shadow> --output <new-directory>`.
The `custom` invalid-hash peer deliberately clears the version of its real
generated native C type hash before publisher creation, emulating legacy
unverified support. The stale-event shim duplicates an actual native response
with a prior generation; the original response is forwarded unchanged. These
are documented fault injections, not stand-in ROS backends.

The native `ros_observer` has a 12-second initial handshake budget for cold native
imports and selected-artifact validation. Hello/Ready still occurs only after real
rclpy, context and middleware validation. After Hello, the existing 3-second live
heartbeat limit applies. Other worker roles keep their existing startup budget;
this does not silently claim a native capability during initialization.

Context identity hashes compact JSON with object keys sorted recursively (array
order remains meaningful). This is independent of serde_json's `preserve_order`
feature, which GPUI can enable transitively. Separately built supervisors and GUI
consumers must resolve identical selections to the same identity. Retained builds
created with the earlier insertion-order hash may require an explicit rebuild;
historical run identities and original evidence are not rewritten.
