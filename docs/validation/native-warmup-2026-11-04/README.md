# Native library step before a session

Issues [#60](https://github.com/yoelfme/rosm-2/issues/60) and
[#302](https://github.com/yoelfme/rosm-2/issues/302). Local development evidence
on one Mac. It does not pass G6 or any other release gate. It adds to the #60
evidence in [`../simultaneous-startup-2026-11-04/`](../simultaneous-startup-2026-11-04/)
and does not change it.

Source: branch `feat/native-warmup-60` at `43c4bcb` (the step, the #302 change and
the script's `native_step` field). Same host as #60: Apple M4 Max, 14 cores,
36 GiB, macOS 27.0.1. The 1-minute load average was 9.7 to 22.5 during the
attempts. Debug builds.

## What changed

The owner decision of 2026-11-04 on #60: load the native libraries once at the
end of Install packages, and show a "Loading native libraries…" step before a
session starts, with its own limit. The existing limits stay: 12 s Hello, 10 s
Harmonic native start, first request.

- `workers/warm_up.py` imports, in the worker's own environment, every module that
  the worker scripts import at module level. A repository module beside a worker
  is read for its imports, not run. A ROS message class loads its type support,
  and an imported rclpy loads its middleware (no node, no participant, no socket).
- `rosm_runtime::warmup` runs that for the ROS workers and the Harmonic workers,
  runs each `*-native` once with no arguments (dyld loads every linked library,
  then the native prints its usage), and loads the Harmonic server's first world
  with the worker's own command for one iteration. The server load runs at
  Install packages always, and before a session only when the worker sets took
  over 1 s (cold files).
- The coordinator runs the step before it starts any worker. The window shows
  `Loading native libraries…` in the launch bar and one Workbench line per load.
  Its limit is 180 s (reason in `warmup.rs`). A failure or a timeout stops the
  open with `Loading native libraries failed: <load> …`, and the window records
  "Simulation failed to open".
- Install packages stays "installing packages" until the step ends; the Workbench
  log shows `Loading native libraries…` and the summary. Stop ends the step.
- #302: the coordinator's observer wait is `OBSERVER_READY` = context resolution
  allowance 40 s + `STARTUP_BUDGET` 12 s + the supervisor's stop 10 s + 3 s. The
  supervisor's 12 s budget governs the observer's Hello; the coordinator's wait
  only covers the resolution before the observer starts.

## Results

21 sessions in 13 attempts through `scripts/qualify-simultaneous-startup.py`.
Every attempt is kept. No attempt failed.

| Campaign | Condition | Sessions | Pass |
| --- | --- | --- | --- |
| p1-pairs-new | simultaneous pair, two new copies per attempt (the #60 case that failed 6 of 6) | 10 (5 pairs) | 10 |
| p2-singles-new | single, one new copy per attempt | 5 | 5 |
| p3-pairs-used | simultaneous pair, the copies of p1 attempt 5, used again | 6 (3 pairs) | 6 |

Seconds per session ("after step" counts from the end of the step):

| Stage | p1 new pairs | p2 new singles | p3 used pairs |
| --- | --- | --- | --- |
| Native library step | 37.7-66.8 | 43.2-50.8 | 0.57-12.5 |
| Start to first IMU sample (ready) | 49.5-80.3 | 54.4-64.5 | 9.1-24.7 |
| Observer Ready, after step | 1.0-2.9 | 1.0-1.2 | 0.9-1.3 |
| Harmonic worker, start to Ready | 0.17-0.33 | 0.17-0.27 | 0.16-0.21 |
| Harmonic worker, start to first request done | 2.5-3.0 | 2.6-2.9 | 2.5-3.1 |
| Bridge ROS adapter, start to Ready | 0.36-1.08 | 0.29-0.59 | 0.30-1.40 |

Before the step (#60, first load): observer Ready 0.22-11.42 s with 2 sessions
that never ended it, Harmonic Ready 0.45-7.14 s, Harmonic first request
3.74-50.31 s, bridge ROS Ready 1.31-8.62 s. With the step, every worker limit has
a margin of more than 4x.

p3 attempt 1 ran about 25 minutes after the copies were last used. The step found
them partly cold (9.9 s and 12.5 s, with the server load) and the sessions were
ready in 18.7 s and 24.7 s. Attempts 2 and 3, warm, had a step of 0.57-0.80 s and
were ready in 9.1-10.3 s.

All cleanup receipts are complete. No session left a process. The unrelated
publisher was alive and advancing after every attempt. In every pair the two
sessions had different domains, Gazebo partitions, context IDs and run IDs.

Per-session values: `summary.json`. Per-attempt results and provenance (source
head, binary and worker hashes): `p*/results.json`, `p*/provenance.json`.
`attempts.tar.gz` holds per attempt the coordinator journals (`reset.jsonl`), the
step's per-load logs, worker launch files, cleanup receipts, load samples,
console output and configurations. Supervisor journals, snapshots, environments
and bags are not in the archive.

## Window

On a new copy with no environment, Install packages ran pixi (11 s) and then the
step (45.3 s, with the server load) before the install ended. On a second new
copy installed outside the window, Open simulation showed `Loading native
libraries…` in the launch bar for 37.3 s, then the world opened paused. The review
page has the screenshots.

## Limits

- The step covers the module-level imports of the worker scripts, the natives'
  linked libraries and the server's first world. Modules a worker imports later by
  name (message types it decodes, rosbag2 storage plugins, a spawned model's
  plugins) are outside it; the first-request budgets and the recorder's 30 s
  bag wait cover them.
- The window's workspace observer starts when a workspace opens, before any
  simulation, and is not behind the session step. After Install packages its files
  are loaded. On a copy installed outside the window it loads them itself.
- Ready time on a new copy includes the step (38-67 s). The 15 s prebuilt-run
  readiness of `release-gates.md` holds on warm copies (9.1-10.3 s) and not on a
  copy that decayed for 25 minutes (18.7-24.7 s).
- Not run: five cold app launches after a reboot and ten warm launches to the
  workspace chooser (no reboot, no chooser timing). One Mac, one example
  environment, debug builds, the endpoint security product stayed on.

## Reproduction

```sh
export CARGO_TARGET_DIR=$PWD/target/warmup-60
cargo build -j 4 --locked --workspace --bins --examples
python3 scripts/build-natives.py
python3 scripts/qualify-simultaneous-startup.py --target $CARGO_TARGET_DIR \
  --copy x --copy y --fresh $PWD/examples/fsm-demo --attempts 5 --out /abs/p1
python3 scripts/qualify-simultaneous-startup.py --target $CARGO_TARGET_DIR \
  --copy x --fresh $PWD/examples/fsm-demo --attempts 5 --out /abs/p2
python3 scripts/qualify-simultaneous-startup.py --target $CARGO_TARGET_DIR \
  --copy /abs/p1/attempt-05/copy-a --copy /abs/p1/attempt-05/copy-b --attempts 3 --out /abs/p3
```
