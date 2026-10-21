# Real native reset foundation — 2026-10-16

Issue [32](https://github.com/yoelfme/rosm-2/issues/32) is verified at the public
CLI/core boundary on native Apple Silicon with an ordinary upstream ROS program,
upstream Jazzy rosbag2 recorder and native Harmonic world. The production binary
was built from clean revision `1dc713d3e3fd5dcff00e6bc1976bc72d99a936cd`, including
integration `0afa702`; later commits strengthen only the observation harness.
`summary.json` identifies the exact binary, runtime locks and current fixtures.

The canonical native integration test passed **13 cases**: actual reset, private
credential handoff, clean empty recording, caller deadline, program-stop failure,
recording-stop failure, native reset rejection, native reset transport timeout,
world loss, owner SIGKILL, coordinator/supervisor SIGKILL, stale frames and guardian
loss after the generation handoff. All ten existing native Harmonic cases also
passed. Additional final probes replay a positive old-world clock frame byte for
byte and include the nested ROS observer ownership tree in loss inventories.

The main native reset recorded 31 messages in bag-g1, verified clean native exits
and upstream bag metadata/record counts, then advanced only run generation 1→2.
Context generation remained 3. The world returned to time zero, paused, with the
falling body's native scene pose at z=2 m. Programs and recorder remained stopped.
A later explicit Start used a distinct bag-g2 and received a fresh command from
the same surviving external native publisher. An unrelated context (generation
11, no run) and unrelated native recording continued through every primary case.

The shared command publisher required explicit confirmation before mutation.
Generation change cancelled pending old-run work, rejected old requests and
filtered delayed old protocol samples/completions. The exact next-generation
transition is sanctioned; ordinary unexpected backwards clocks remain faults.
Rejected controls, timeouts, failed prerequisites and native world loss report
failed/unknown state. No case automatically retries or restarts.

The independent audit verifies 48 owned cleanup trees, one graceful launcher
attempt per tree, five full seconds before TERM and two full seconds after actual
TERM before KILL, original inventories showing no live owned descendants, and
stable external birth identities. It also re-hashes 23 finalized bags against
their original inspection records. The frozen program's observed cleanup took
about 7.20 s after owner loss and 7.14 s after coordinator loss, measured from the
original cleanup start; exact timings and dispatch lateness remain in the
summary and raw journals. These observations are **not** an approved timing
margin, a `supervision-v1` semantic qualification, or a C15/G7 release pass.

## Retained attempts and verification

`attempts.tar.gz` contains original native stdout/stderr, bounded-capture indexes,
protocol and authority journals, PID/birth/version registries, independent OS
inventories, injections, exact commands/selections, upstream bags and metadata,
source/binary/lock digests, and raw build/test output. `archive-index.json` hashes
every file; `archive-audit.json` records the independent member-by-member audit.
The original files are retained, including unsuccessful attempts:

- `red-01`: missing public reset route, before implementation.
- `attempt-01`, `attempt-02`: native cold-start/handshake and world-observation
  failures; `attempt-03` first real reset success. No retry is hidden as success.
- `red-deadline`, `green-deadline`: caller deadline previously ignored, then fixed.
- `red-credential`, `green-credential-02`: harmless canary exposed in durable
  metadata, then private handoff verified. The intervening `green-credential`
  directory is a failed attempt after a compiler error left the prior binary.
- `red-guardian-generation`, `green-guardian-generation`: loss previously
  invalidated generation 1 after handoff; both recovery authorities now retain
  generation 2 and fail the correlated pending request.
- `matrix-02/owner_kill` and `supervisor_kill`: initial checker read before durable
  cleanup completion. Original journals show cleanup; the corrected checker
  waits for the actual completion record, never a fixed sleep or new margin.
- `canonical-01/reset`: reset during real topic discovery produced an empty bag.
  `red-empty` additionally caught interrupting an unready ordinary program;
  `red-empty-02` isolates the incorrect rejection of a clean empty bag.
  Runtime now accepts finalized empty bags, while positive proof waits for actual
  stored native records and actual external-command receipt. The canonical final
  run validates both cases separately.

The original 301 ROS artifact URLs/hashes remain unchanged. A **separate**
recorder extension adds 25 locked artifacts; its installed set and enlarged lock
are verified. `recorder-preflight/` preserves the original solver, installation
and availability observations. The Harmonic closure remains separate. No global
installation or historical prefix modification was used.

Locked formatting and clippy checks passed. The full locked workspace suite
passed at `59dcb71`, including the existing full descendant cleanup matrix.
The subsequent clean-empty/readiness change passed locked clippy and the full
native reset suite at `1dc713d`; the current native Harmonic suite also passed.
No native skip is counted as a pass. See `checks-source.json`, `tests-final.log`,
`native-final-02.log`, and `harmonic-regression.log` inside the archive.

The later [integration readiness supplement](integration-readiness-2026-10-16/README.md)
retains an additional failed native recorder attempt caused by a SQLite lock
error, a controlled reader-lock reproduction, and the narrowly repaired readiness
observer. Its successful replay still requires clean-stop native bag inspection;
copied live-file queries are only nonauthoritative readiness hints. The original
archive, implementation identity and results above remain unchanged.

## Reproduce

Use the selected prefixes and build commands in
[the reset development guide](../../development/reset.md). The exact local run was:

```sh
ROSM_RECORDER_PREFIX=/tmp/rosm-phase1-implementation/recorder-lock-preflight/.pixi/envs/default \
ROSM_HARMONIC_PREFIX=/Users/yoel/Code/side-projects/rosm-2/.worktrees/native-feasibility/experiments/native-graphics/.pixi/envs/default \
ROSM_HARMONIC_NATIVE="$PWD/target/harmonic-native/harmonic-native" \
cargo test --locked --test reset_contract -- --ignored --nocapture
```

Every attempt uses a fresh output directory, reserved ROS domains 84/85 and a
unique Gazebo partition. This proves the selected bounded String-recording world
fixture. It does not implement GPUI, viewport invalidation, generic world reset,
all ROS message rendering, Linux recorder equivalence, distribution packaging,
performance qualification, or complete C15/G7 behavior. Those scopes remain open.
