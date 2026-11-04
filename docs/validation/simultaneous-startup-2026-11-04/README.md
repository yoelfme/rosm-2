# Simultaneous native-session startup

Issue [#60](https://github.com/yoelfme/rosm-2/issues/60). This is local
development evidence on one Mac. It does not pass G6 or any other release gate.
It adds to the [#59 diagnosis](../phase2-bridge-deadline.md) and does not change it.

Base revision: `4a67ee6` (origin/main). The only addition is the campaign script
`scripts/qualify-simultaneous-startup.py` (SHA-256 `efd119c9…`). No product source
changed. Host: Apple M4 Max, 14 cores, 36 GiB, macOS 27.0.1 (26A434). During the
attempts the Spotlight indexer, a virtual machine and an endpoint security product
were active. The 1-minute load average was 7.9 to 27.3. Every attempt has 1 s load
samples (`load.jsonl`).

## What a session is

One `check-simulation` process is one full native workbench session. It drives the
same Controller as the window: open the workspace, open the simulation, live scene
frame, Start, typed bridge connected and publishing, observer, graph, a decoded IMU
sample, pause, resume, camera resize, Reset, explicit bridge restart, Stop, stopped
history and the recorded `/clock` bag. The world is the repository's bridge proof
world (`workers/bridge/world.sdf`, IMU, lidar, camera), as in the #59 campaigns.
Each session uses its own copy of `examples/fsm-demo` with its own pixi
environment and its own `runtime.json` domain (92 and 93). An unrelated rclpy
publisher that no session owns runs on domain 92 during each attempt.

"First load" means an environment whose files were never loaded since install.
"Loaded" means the same copies after earlier sessions loaded their files.

## Results

41 sessions in 31 attempts through the script, plus one direct first session
(`probe-single-01`). Every attempt is kept. A failure stays a failure.

| Campaign | Condition | Sessions | Pass | Fail |
| --- | --- | --- | --- | --- |
| probe-single-01, c1-single-try, try2, try3, try4 | single, copy a, first sessions after install | 6 | 2 | 4 |
| c2-single-b | single, copy b, first sessions after install | 5 | 1 | 4 |
| c3-single-a | single, copy a, loaded (prebuilt-run readiness) | 5 | 5 | 0 |
| c4-pairs-warm | simultaneous pair, copies a+b, loaded | 20 (10 pairs) | 18 (8 pairs) | 2 |
| c5-pairs-first-load | simultaneous pair, two new copies per attempt | 6 (3 pairs) | 0 | 6 |

The failure causes, from the retained journals:

| Attempt | Cause |
| --- | --- |
| probe-single-01 | Coordinator ROS observer sent no Hello in the 12 s startup budget. Its stderr shows it still importing (`lark`, `random`). |
| c1-single-try | Harmonic worker: native initialization deadline (10 s) exceeded. |
| c1-single-try2 | Harness configuration, not product: the lab world's IMU is silent, so the IMU sample cannot pass. Live frame came at 83 s. |
| c1 try3, c2 1-3, c5 2-3 (both) | Reset: the recorder was stopped before it opened its bag. The coordinator failed the reset truthfully. |
| c2 4, c4 pair 2 b, c4 pair 8 a | Reset: the `/clock` bag was finalized with 0 messages. The recorder subscribed after the 1.5 s run. |
| c5 1 (both) | Pre-Ready: coordinator ROS observer sent no Hello in the 12 s startup budget. |

All 456 cleanup receipts are complete. No session left a process. The unrelated
publisher was alive and advancing after every attempt. In the 12 pairs that reached
the bridge, the two sessions had different domains, Gazebo partitions, context IDs
and run IDs.

## Stage timings

Seconds from worker start to Ready (Hello is sent after the native imports, #224)
and from acknowledgement to completion of the first request. Ranges over sessions;
"no value" counts sessions where the stage never ended.

| Stage | First load | Loaded |
| --- | --- | --- |
| Coordinator ROS observer, start to Ready | 0.22-11.42 (2 no value) | 0.19-1.58 |
| Harmonic worker, start to Ready | 0.45-7.14 (1 no value) | 0.17-0.21 |
| Harmonic worker, first request (world) | 3.74-50.31 | 2.36-4.12 |
| Bridge ROS adapter, start to Ready | 1.31-8.62 | 0.28-0.75 |
| Bridge ROS adapter, first request | 0.000-0.001 | 0.000-0.002 |

Per-session values are in `summary.json` (`sessions[].stages`).

## Cause

The delay is the first load of each Mach-O file. dyld registers the file's code
signature through `fcntl` in `dyld4::SyscallDelegate::registerSignature`. In a
`sample` of a first-load import, 2,473 of 2,922 main-thread samples were in that
`__fcntl`. Each file costs about 0.1 to 0.5 s, even small ones (`binascii` 0.54 s).
The observer import set took 8.4 to 11.0 s on a new environment and 0.14 to 0.20 s
on the second run. Reading every file of the environment first (58 s) did not help:
the import still took 11.8 s. An APFS clone of a loaded environment was cold again
(10.3 s), so the state is per file, not per content. The same environment was
partly cold again 40 minutes later (3.4 s). The raw measurements are in
`diagnosis/` in the archive.

The cost lands in the startup budgets before Hello (12 s), in Harmonic's 10 s
native initialization, and in the recorder start. Two simultaneous sessions on two
new copies load two sets of files at the same time. In #59's campaign04 the
first-request budget fired because the imports then ran after Hello. Since #224 the
bridge's first request takes about 1 ms; the time moved to start-to-Ready.

The share of the endpoint security product could not be separated from the
kernel's share without disabling that product. This run did not disable it.

## Correction

No correction is in this change. The cost is per file, scales with the number of
files and with concurrency, and comes back after time. No fixed budget follows from
it, so raising the 10 s or 12 s budgets would be raising them to pass. The
candidates are an owner decision:

1. After the owned Install operation, load the worker import sets and natives once.
   Covers new installs only. Not the user's existing copies, not after a restart.
2. Before a session starts its workers, an owned, visible "loading native libraries"
   step with its own bounded deadline. Covers every case. Adds a product state and
   touches every spawn site (observers, Harmonic, scene, bridge, recorder, helpers).
3. Raise the startup budgets with this measurement as the reason. No fixed value
   covers the measured range.

## Readiness procedure (release-gates.md, Startup)

| Part | Status |
| --- | --- |
| Five cold app launches after reboot to the workspace chooser within 10 s | Not run. It needs a reboot and the window. No reboot or sudo was available to this run. |
| Ten warm app launches to the workspace chooser within 3 s | Not run with the window. The Controller reached its first snapshot in 0.06 to 0.17 s in every session; that is not the chooser. |
| Five starts per already-built profile, ready with graph and first valid sensor data within 15 s | c3 (loaded single): 12.28, **15.87**, 9.04, 8.09, 8.11 s. One of five fails. In c4 (loaded pairs) all 20 sessions were ready in 8.12 to 13.24 s. |

Ready time is measured from the session start to the IMU sample; the Simulation
command is sent about 0.1 s after start. In c3 attempt 2 the observer waited 8.0 s
on the unrelated node's parameter service before the sample. That node does not
spin, so its service never answers. The observer reported "values unknown". This is
a harness node, but one silent external node delayed readiness by 8 s.

## Findings for follow-up

1. The coordinator waits 60 s for its observer's Ready (#195, `reset.rs`), but the
   supervisor stops a worker without Hello after 12 s. The shorter budget wins.
2. Reset is allowed before the recorder has opened its bag or received a message.
   The result is a truthful failure or an empty bag. 11 of the 16 failed sessions are this.
3. Both shipped copies of `examples/fsm-demo` declare domain 173, and the run ID is
   the configuration file name. Two unmodified copies opening `sim/empty.json` share
   both. Here each copy had its own domain and configuration name.
4. A session that ends right after Stop can leave an empty `*.zst.partial` beside a
   complete journal. No data was lost.

## Archive

`attempts.tar.gz` holds 4,427 files: per attempt the result, load samples, startup,
runtime and simulation files, console output, failure snapshots, cleanup receipts,
launch files, worker stderr, coordinator journals and recording histories.
Supervisor journals are cut to their lifecycle (`supervisor.lifecycle.jsonl`: the
first five requests and every non-exchange event). `all-files.json` in the archive
holds the size and SHA-256 of all 10,653 original files. `archive-index.json`
records each member. The archive was read back and checked against that index.
Environments and bags are not in the archive.

## Reproduction

```sh
export CARGO_TARGET_DIR=$PWD/target/qual-60
cargo build -j 4 --locked --workspace --bins --examples
python3 scripts/build-natives.py
cp -R examples/fsm-demo /abs/copy-a && (cd /abs/copy-a && pixi install --locked)
cp -R examples/fsm-demo /abs/copy-b && (cd /abs/copy-b && pixi install --locked)
python3 scripts/qualify-simultaneous-startup.py --target $CARGO_TARGET_DIR \
  --copy /abs/copy-a --copy /abs/copy-b --attempts 10 --out /abs/new-dir
# first load: a new pair of copies per attempt
python3 scripts/qualify-simultaneous-startup.py --target $CARGO_TARGET_DIR \
  --copy x --copy y --fresh $PWD/examples/fsm-demo --attempts 3 --out /abs/new-dir-2
```

`c1-single-try` and `try2` ran an earlier script revision that opened the lab
`sim/empty.json`; from `try3` on the script is the committed one.

## Limits

One Mac, one example environment, debug builds. No reboot, so no true cold start.
No window, so no chooser timing. The endpoint security product stayed on.
Simultaneous cold startup is not qualified: on first load it failed 6 of 6 sessions.
