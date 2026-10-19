# Phase 2 local native integration

The accepted Phase 2 workbench subset passes local source-build validation on the
tested macOS Apple Silicon host. Tested implementation:
`60264291e1777886518fe9712f2b796b6d7c07c7`, clean before every final invocation.
This is not a public binary release, broad ROS compatibility, scientific approval
or G1–G7 qualification. Source builds and local checks remain the accepted policy;
Developer ID and hosted CI remain deferred.

## Final execution evidence

`target/phase2-final-checks-07/result.json` records all seven successful commands,
with original stdout/stderr and duration per command:

```sh
python3 scripts/check-inputs.py
cargo fmt --all --check
cargo build --locked --workspace
cargo build --locked -p rosm-workbench --examples
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked -p rosm-runtime --bin rosm-supervisor
```

The workspace suite reports **33 passed, zero failed, nine ignored**. Ignored cases
are not passes. Explicit native cases below establish their declared subsets.
`target/phase2-runtime/final-provenance-04.json` pins the four root executables and
three native helper hashes. Their bytes stayed unchanged through the final runs.
The standalone supervisor rebuild precedes those hashes and executions.

| Final artifact under `target/` | Actual result |
| --- | --- |
| `workbench-native-final-03/` | Functional exit 0: original multi-package/custom-interface build, exact build/program previews, owned Python program, real graph/sample, Stop preserving independent observer and native peer, historical reload. The immediate verifier saw one incomplete observer cleanup and three processes; `cleanup-readback.json` subsequently proved all three receipts complete and no remaining matches. Original instantaneous observations remain unchanged; no cleanup duration is inferred. |
| `workbench-native-final-04/` | Same ordinary workflow repeated successfully. Corrected verification polls asynchronous controller destruction for at most 30 seconds, retaining its initial observation. Exit 0, all three cleanup receipts complete, no remaining evidence-path processes. |
| `workbench-simulation-final-04/` | Exit 0: authoritative frame, real typed IMU with verified publisher/source stamp, observed pause/resume, camera/resize, reset generation, explicit bridge restart, Stop clearing pixels, stopped history and inspectable native Clock bag (312 messages). All 12 cleanup receipts complete; no remaining matches. |
| `workbench-simulation-final-05/` | Unmodified sequential repeat passes the same assertions, with 308 Clock messages and all 12 cleanup receipts complete; no remaining matches. |
| `workbench-ui-07g/` | Actual GPUI application: scene/pick/camera, native zoom/restore, Graph hide and Scene restore, real IMU, observed controls, confirmed reset to paused generation 2, Tab focus/Return explicit restart, active new recording and previous bag, Stop, historical recordings/current null and stopped Runs. Both native bags inspect successfully (3816 and 692 Clock messages); all 12 cleanup receipts complete and no matching processes remain. |

Reproduction commands are retained in each controller `verification.json`. The
archived `external/tmp/rosm-phase2/run-native-final.py` executes these exact local
commands without rebuilding or changing configuration:

```sh
python3 /tmp/rosm-phase2/run-native-final.py ordinary 04
python3 /tmp/rosm-phase2/run-native-final.py simulation 04
python3 /tmp/rosm-phase2/run-native-final.py simulation 05
```

Those output names are immutable attempts: reproduction must choose a new unused
numeric suffix. Ordinary arguments include the original workspace, selected
runtime, original publisher and root supervisor; simulation arguments include
startup and recorder selections. Each verification records command, source,
host/load, executable hashes, actual exit and cleanup observations.

GUI07g launches `target/debug/rosm-workbench` with the positional
`target/workbench-ui-07g/startup.json` through the retained app-bundle launcher.
`provenance.json`, AX text, original JPEG captures and `result.json` preserve the
walkthrough. The initial `live` capture precedes full bridge/scene readiness;
`connected` is the authoritative connected observation. Historical recording
`last_observed.active` remains historical, with `current: null`; recorder exit
receipts independently establish actual bag finalization.

GUI view-switch handler-to-paint submission samples are 18.18, 18.60 and 38.15 ms;
120 bounded frame observations are retained. Native request completions are
reported separately in `presentation.json`. Neither measures OS input dispatch,
GPU completion or scanout. The first bridge's bounded 1 MiB stdout capture reports
95,777 dropped bytes and a truncated final prefix line; retained event counts
cover only that prefix. Final connected/reset/restart/stop observations and
original exit/cleanup records support later states. No lossless-log claim is made.

## Repairs, reviews and original failures

Independent Standards and Spec reviews cover the fixed base
`224148e2640c05e3df5aaaf95f9ff626873f5d37` through the final repair deltas, with no
outstanding substantive source finding. The earlier duplicated lifecycle-reader
code is a nonblocking maintainability observation. Original per-axis reports and
the combined review are retained separately from runtime acceptance.

- [Bridge publication repair](phase2-bridge-deadline.md), `c895f49`: captured
  mid-run native synchronous-send lock contention holding the Python GIL; pin
  bridge-only asynchronous publication with launch/Hello/status provenance and
  policy rejection. Ordinary workspace environments, queue bounds and live
  deadlines remain unchanged. Publication counters mean native API acceptance,
  not subscriber delivery. Final seven-case native bridge aggregate passes with
  **26 complete cleanup receipts**.
- [Harmonic initialization repair](phase2-harmonic-startup.md), `369aff9`: bounded
  native initialization remains prior to real protocol readiness, with responsive
  cancellation and supervisor-owned escalation. Three explicit real startup
  cases pass with **three complete cleanup receipts**. Controlled delayed-native
  tests are not natural cold-start measurements or G6 readiness qualification.
- Test-only `6026429`: wait for the stopped/historical row before asserting the
  lifecycle test's terminal state. Original checks06 failed because the prior
  predicate could accept the durable prelaunch Starting row. Production behavior
  is unchanged. Focused eight tests plus ten repeats (80 executions) passed before
  the complete successful checks07 invocation.

Original failed checks, bridge deadlines, cold initialization, policy-red attempts,
recording/discovery failures, partial GUI07b/c and diagnostic GUI07d/e/f remain
retained with their actual source and executable provenance. Healthy diagnostic
fixtures are not relabeled as final production acceptance.

Earlier GUI evidence retains its own revision: UI06 covers ordinary Build/Start/
Stop, custom Reading, exact previews/history/Capabilities; UI04/05 cover empty
records and original-file argv-safe external editing; UI08 covers interrupted
startup history with null live identity and disabled Stop. UI07b additionally
covers exactly-once Enter/Space details, native resizing, controls and reset, but
its original disabled-restart defect makes that attempt partial. GUI07g supplies
the final repaired integration without relabeling those earlier captures.

## Durable retention and remaining qualification

The final private archive is
`.reference/phase2-final-integration-2026-10-19/evidence.tar.gz`. Its public receipt
records the archive SHA-256, verified entry count and archival source revision;
every listed entry is read back against its SHA-256 manifest before task-worktree
cleanup. Earlier immutable archives remain retained. Private process tokens stay
in local evidence and are not reproduced in committed documentation or GitHub.
The archive SHA-256 is `288aed18dd55ff1a4c1c2caa0ba4b232ac9e8b046426cddfe2165aebdf8108be`; **24,323 entries** passed read-back. The manifest SHA-256 is
`333a3395994d9fcac7144d3b54131390f9081d611dc76b918b3b48d345e437e9`.
The archival source is `60264291e1777886518fe9712f2b796b6d7c07c7`;
this later documentation commit does not relabel any earlier capture.

A subsequent independent inventory found all 2,191 scene and 19,675 workspace
evidence entries covered, zero unmatched files and clean source in all three task
worktrees. The three `phase2-*` task worktrees were removed only after that audit;
merged source, branches, native runtime/research worktrees and immutable evidence
remain. The small post-seal inventory/removal receipts are retained separately in
the archive directory's `cleanup-audit/`; they do not alter the sealed tar or its
manifest.

Simultaneous cold startup remains unqualified under [its separate follow-up](https://github.com/yoelfme/rosm-2/issues/60).
These successful normal single-session runs do not erase the original concurrent
startup failures. [Calibration owner/reviewer design and campaigns](https://github.com/yoelfme/rosm-2/issues/57)
and independent Ubuntu 24.04/Jazzy/Fast DDS LAN qualification remain pending
(#24/#37/#38/#46). No ad-hoc signing or same-host container substitutes for those
accepted qualification requirements. Later Phase 3/4 breadth and Phase 5 G1–G7
remain future work; general recording/replay formats, full VoiceOver and release
performance are not inferred from this bounded increment.
