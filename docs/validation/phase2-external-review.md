# Phase 2 external review corrections

All ten owner-supplied findings are corrected in the bounded source-built Phase 2
workbench. Runtime/controller-tested source: `1b9f3e5bb925c84bcc05e2648acb33809fce97b4`;
final UI-tested source: `5f426cdf5d6623f0ac1740885f98705c1d89cb85`.
Final controller/desktop invocations retain clean source pins and executable
hashes; focused diagnostics retain their original acquisition state. This receipt adds to the
[earlier local integration](phase2-local-integration.md); it preserves the original
attempts and accepted architecture instead of relabeling their outcomes.

| Tracking issue | Final behavior and focused evidence |
| --- | --- |
| [KILL observation](https://github.com/yoelfme/rosm-2/issues/63) | Observe disappearance for a persisted bounded interval after actual KILL; discover late-born identities; retry unsuccessful/no-op dispatch. Late-birth red/green and retry injections pass. The original heavy-process variant was not directly reproduced. |
| [Program completion](https://github.com/yoelfme/rosm-2/issues/64) | Natural exits 0/7 preserve the world/recorder/observer and exact terminal history; the protocol adapter stays healthy under its known lease. Actual adapter loss remains fatal. |
| [Program interruption](https://github.com/yoelfme/rosm-2/issues/65) | Requested program Stop accepts 0/-2/130; other failures remain errors. Recorder exit/readback policy is unchanged. |
| [Observer backpressure](https://github.com/yoelfme/rosm-2/issues/66) | Typed Capacity defers the latest sample without dropping simulation ownership. Public saturation red/green preserves the 32-request cap. |
| [Sample correlation](https://github.com/yoelfme/rosm-2/issues/67) | Every terminal/drop path clears requested/in-flight sample state. Proven internal transition invariant; the reported public reconnect symptom was not reproduced. |
| [Idle supervision](https://github.com/yoelfme/rosm-2/issues/68) | Native inventory, exec-generation-safe successful negative caching and change-only writes preserve discovery. Five-second paired CPU observation 0.99→0.16 s; added journal bytes 28,710→0. Local sample, not G6. |
| [Overlay verification](https://github.com/yoelfme/rosm-2/issues/69) | Bounded background verification preserves membership/content integrity, heartbeat and owner loss. Observations serialize through the existing bounded queue. [Focused receipt](phase2-review-observer.md) retains the integrated sequencing failure and repair. |
| [UI snapshots](https://github.com/yoelfme/rosm-2/issues/70) | Revision polling copies only changed state, including quiet active Build/Run. About 1.2 MB public-controller fixture: 16/17 unchanged snapshots before, 0/0 after over about 600 ms; real stdout still publishes. |
| [Worker relocation](https://github.com/yoelfme/rosm-2/issues/71) | Per-instance explicit/environment/executable-relative assets propagate through all workers. Invalid explicit roots fail closed. Copied supervisor and real helper Build/Run canaries pass; inert ROS metadata is not packaging/G1. |
| [Run chronology](https://github.com/yoelfme/rosm-2/issues/72) | Immutable numeric start times sort mixed run kinds newest-first; legacy numeric IDs and unknown-date ties remain deterministic without rewriting old records. |

## Validation

Check03 began at clean `46b2bef`; while it ran, test-only `1b9f3e5` changed
only manual native-harness request IDs to positive increasing decimals. No
production, default-test or build input changed. The original suite revision
and source delta remain recorded, and the corrected native harness was rerun
separately at `1b9f3e5`.

Final check03 commands: inputs, formatting, workspace build, examples build,
workspace tests, all-target workspace Clippy with warnings denied, and standalone
supervisor build. Exact commands, stdout/stderr and outcomes are retained in
`target/phase2-review-checks-03/result.json`. **48 passed, zero failed, 11 ignored**. Ignored tests are not passes.

```sh
python3 scripts/check-inputs.py
cargo fmt --all --check
cargo build --locked --workspace
cargo build --locked -p rosm-workbench --examples
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked -p rosm-runtime --bin rosm-supervisor
```


Independent Standards and Spec review covered fixed baseline `57f0f33` through
`60bf959`, then only the repair delta through `2d67440`, followed by the narrow
observer sequencing and UI/AX corrections. Both axes report no outstanding substantive
finding. Follow-ups corrected identity-unsafe regression failure cleanup,
quiet active snapshot publication, captured-sample field naming and observer
request serialization. Later native checking also repaired idle AX publication;
both axes' stale no-redraw documentation note is resolved. No source diagnostic
mutants remain.

| Final evidence under `target/` | Actual result |
| --- | --- |
| `workbench-native-final-06/` | Ordinary multi-package/custom-message Build/Run/graph/sample/Stop/history passes at `1b9f3e5`; 3/3 cleanup receipts complete and no remaining matches. Earlier 05 also passes at `2d67440`. |
| `workbench-simulation-final-07/` | Real IMU, authoritative frame, observed pause/resume, camera/resize, reset generation 2, explicit bridge/program/recorder restart, Stop/history and inspectable Clock bag pass at `1b9f3e5`; 14/14 cleanup receipts complete; 300 Clock messages inspected. |
| `workbench-simulation-final-08/` | Same sequential complete workflow passes again at `1b9f3e5`; 14/14 complete receipts, no remaining matches; 296 Clock messages inspected. |
| `workbench-ui-review-01/` | Functional actual GPUI scene/camera/native zoom/entity/sample/controls/reset/keyboard restart/recording/Stop/history subset passes at `1b9f3e5`; 14/14 complete cleanup receipts, bags 4164/560 Clock messages. It exposed an idle AX regression investigated separately; it is not final AX acceptance. |
| `workbench-ui-review-02/` → `03/` | Actual idle AX red/green. Red retains the initial empty tree after painting the workspace and ignores the AX-target Capabilities click. Green at `5f426cd` reports the correct workspace and the same AX-target action updates view/focus. No ROS session configured. |
| `workbench-ui-review-04/` | Corrected final desktop binary at `5f426cd`: real graph/IMU, observed pause/resume, reset, Tab/Return restart, active generation 2 recording, keyboard Stop, historical `current: null` in both AX/image, idle AX Runs/details/Scene actions and cleared scene. 14/14 cleanup receipts complete; actual program exits -2/-2, bag inspections exit 0 with 2951/560 Clock messages; no session processes remain. |

After `1b9f3e5`, native helpers, workers and non-UI executables stayed unchanged. Only the
workbench UI executable changed: `6d263b6` restores baseline render notifications
while full state copies remain revision-gated. This fixes the custom AX bridge's
previous-paint publication and render-time action draining without restoring
unchanged state clones. The actual idle regression and final desktop check prove
this affected path. Focused workbench tests: **22 passed, zero failed, one manual benchmark ignored**;
all-target workbench Clippy, build, inputs, formatting and diffcheck pass.
Documentation `5f426cd` resolves both axes' stale no-redraw note. Full workspace
suite 03 is retained at its original pre-UI-correction source; unaffected process
matrix/controller/native receipts are not relabeled or unnecessarily repeated.

Native invocations, configs, original stdout/stderr, per-attempt executable/source
hashes, AX text and original JPEG captures are retained. Screenshot 01 of GUI04 is
pre-readiness despite its early filename; 02 is the connected observation.
Historical `last_observed.active` is historical; `current: null` and independent
recorder exit/readback establish actual finalization. Full VoiceOver, lossless
logs, GPU scanout and release performance are not inferred.


The seven real program lifecycle cases at clean `2d67440` pass with **38/38**
complete cleanup receipts: natural 0/7, requested -2/130, unhandled native
`rclpy.spin`, adapter SIGKILL negative control and Stop at child completion.
The later source delta changes observer scheduling; final complete workflows at
`1b9f3e5` exercise the actual observer, typed sample and selected program again.
Program/recorder lifecycle source and native helpers are unchanged.

The final simulation 06 invocation at `2d67440` failed before sample completion:
a second graph request overlapped the integrity scan and received a busy error;
that stale diagnostic tripped the native driver. All eight cleanup receipts
completed. The expanded actual-native regression reproduces that failure and
passes after serial dispatch; owner loss during a scan exits in 0.257 s. The final decimal-ID replay remains
red against the original worker and green against the fix: 0.227 s maximum
heartbeat gap through a 4.397 s scan, both graphs complete, mutation rejected;
owner loss exits in 0.259 s.
`sequencing-red-01` has an invalid context path and is explicitly an invalid
fixture. Original failed/invalid attempts remain intact; no assertion or live
request deadline was relaxed.

## Retention

Private archive: `.reference/phase2-review-final-2026-10-19/evidence.tar.gz`.
Archive SHA-256: `da5c149272a9e32f88d3edd6f27dbe14efa4520b2eb675f3e5c48c35b572f7f9`.
Manifest SHA-256: `5c9536f071940565880e03932b85f68d40a751c3fecf781a69d64690dc3f28b3`.
All **29,615 file entries** and **3,688 directory entries** passed read-back.
The archival source is `5f426cdf5d6623f0ac1740885f98705c1d89cb85`; per-attempt
source, candidate hashes and original outcomes are retained unchanged. Private
launch/ownership tokens remain local and are absent from committed/public receipts.

A subsequent independent source/archive audit found zero unmatched noncache
files in the three review worktrees: 1,377 supervision and 1,869 lifecycle files,
including selected executables. Workbench used the shared root Cargo target;
its original peer fixtures and reports are retained separately in the archive.
All three sources were clean and ancestors of the integrated branch before only
those review worktrees were removed. Their branches, source, native/research
worktrees and all earlier archives remain. Post-seal cleanup receipts live in
`cleanup-audit/` beside the immutable tar; they do not alter its manifest.


Source builds/local checks remain accepted; Developer ID and hosted CI remain
deferred. Independent Ubuntu LAN qualification, calibration design/approval and
campaigns (#57), simultaneous cold startup (#60), later compatibility breadth
and G1–G7 remain pending. Neither controlled I/O, metadata-only relocation
canaries, desktop captures nor passing local tests establish those gates.
