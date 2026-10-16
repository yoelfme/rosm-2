# Phase 1 review corrections

The review of `9b23c91...251cd6b` established one P1 Harmonic shutdown defect and three P3 design findings. This change addresses those four findings. It does not qualify a release gate, begin the #45 construction freeze, or change accepted simulator workloads or scientific oracles.

## Changes

- Harmonic forwards one graceful signal to its exact child handles and reaps them. It no longer owns a private two-second kill timer. The existing guardian/reaper cleanup authority retains birth-identity membership, its persisted five-second grace deadline, TERM, and a full two seconds after actual TERM dispatch before KILL. Escalation remains an unsuccessful stop; child exit codes that the worker reaps remain in its diagnostics.
- Reset records named observer, Harmonic, program and recorder handles. Command routing, health checks and shutdown no longer depend on observer/Harmonic vector positions. Retired handles remain in the owned collection until cleanup is complete.
- W/J/P/resource runners share source snapshots, input copying, Git provenance, isolated container launch, failure retention and final artifact indexing. Every new attempt includes the exact common directory at `source/reference_common` and identifies it in `source-state.json`.
- W/J/P/resource checkers share one artifact policy: unique canonical relative paths, no symlinks/traversal/special files, complete inventory, exact lengths and SHA256. Their numerical and semantic oracles remain independent. Detached source snapshots carry the common code and remain runnable.

## Evidence and source identities

`064782d` contains the native correction and initial shared helpers. The successful native workers, reset coordinator and Rust gates use those exact component bytes. `22acb27` corrects only the perception check/compare mounting paths and adds a detached-snapshot regression. `958624a` adopts the same helpers for the subsequently integrated resource family. `114a04e` separates launcher/container metadata, and `1c93eb6` prevents archived entrypoints from writing bytecode. Historical reference captures retain their original source identities; the new checker identity does not relabel their observations.

The original review's AST reproduction is retained as review context only. The public-boundary RED launches the actual Harmonic Python worker and supervisor, a real Gazebo server and an explicitly injected INT/TERM-resistant native-boundary process. Before the correction the child received INT, no shared TERM/KILL escalation was recorded, and the regression failed. The injected process is not represented as a real Gazebo transport implementation.

The first fixed attempt also failed its checker: that checker incorrectly measured the five-second deadline from the forwarded child's receipt rather than the shared launcher's graceful attempt. Its original output is retained. The corrected assertion anchors the accepted deadline to the shared action journal, retains child delivery latency separately, and checks the full interval after actual TERM. The original development checker is reconstructed from the recorded applied patch and labeled as reconstructed; it is not claimed to have been snapshotted at launch.

The four-case shutdown matrix passes requested stop, owner SIGKILL, supervisor SIGKILL and guardian SIGKILL during grace. Each retains original signal receipts, process inventories, shared schedules, matching process birth identities, one graceful attempt, external-process survival and truthful unsuccessful stop after escalation.

The native Harmonic suite's first initial-observation attempt failed without a clock sample: its driver waited eight seconds while the worker request allowed ten. That original attempt remains failed. The unchanged ten-case suite passed when run separately from other native startup; no timeout or workload was relaxed. Normal control and external-peer cases stopped without escalation. Deliberate worker-kill/stale cases retained TERM as escalation. This is functional verification, not a cold-start timing qualification.

The native reset suite passes all eleven coordinator cases plus stale-generation and guardian-generation checks. It uses actual native ROS programs, upstream SQLite rosbag recording and Harmonic. Bags, native output and failure-injection traces remain intact.

The byte-integrity RED exposes perception's prior duplicate-path acceptance at the integrity stage. The shared negative matrix checks every family for duplicates, absolute/traversal/noncanonical paths, internal/external symlinks, unindexed files and changed sizes/bytes. Tiny synthetic aborted attempts establish rejection at the integrity boundary; they are not scientific or native successes. The lifecycle tests explicitly substitute a failing external Docker command and verify retained failure plus exact common-source snapshots. The detached-snapshot RED at `064782d` exposed a new perception path assumption; `22acb27` fixes it and preserves both reports.

## Historical references remain immutable

The new family checks pass against the original W1 motion, J1 motion, P1 deterministic and P1 noise captures, including existing resealed semantic-failure controls. W and J were freshly extracted only after verifying every archived original member and every declared decoded gzip member. The P inputs match their original archive-member hashes. Their unchanged large captures are referenced through the existing archives rather than copied into the new review archive:

- [Wheeled archive and index](../wheeled-reference-2026-10-16/README.md): `d9e109c397b84958b7f27f0329531e83c066f678bd8f99241319413200d4f88c`.
- [Mechanism archive and index](../mechanism-reference-2026-10-16/README.md): `259f23d4ce8d2124222d1092b440631d3ce69712ba57eeef69799d708e089917`.
- [Perception archive and index](../perception-reference-2026-10-16/README.md): `b8fd63925753473bf113adaeb8320b846adb67f5ace2a5bffc6ed678e6ccedf4`.
- [Resource archive and index](../resource-reference-2026-10-16/README.md): `5e47509f94185bf201bb0a1f8b09be835f15e73533b94899c0b77c5bfc61aae6`.

New derived reports and source/extraction audits are retained separately. No historical source, report or archive was rewritten.

## Reproduction

Select the preserved native prefixes and build the adapter using [Harmonic development instructions](../../development/harmonic.md). The recorder extension uses [reset instructions](../../development/reset.md). Use fresh output directories and isolated task partitions/domains.

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
python3 scripts/check-inputs.py
python3 scripts/reference-tests/test_integrity.py
python3 scripts/reference-tests/test_lifecycle.py

# Set ROSM_HARMONIC_PREFIX / ROSM_HARMONIC_NATIVE to the preserved selected inputs.
cargo test --locked --test harmonic_contract -- --ignored --nocapture
# Also set ROSM_RECORDER_PREFIX to the independently locked recorder extension.
cargo test --locked --test reset_contract -- --ignored --nocapture

# Exact original capture directories, after archive verification:
ROSM_WHEELED_TRIAL=/path/to/W1-motion-102 python3 scripts/wheeled-reference/test_cli.py
MECHANISM_REFERENCE_ATTEMPT=/path/to/J1-motion python3 scripts/mechanism-reference/test_cli.py
PERCEPTION_CAPTURE=/path/to/P1-deterministic PERCEPTION_NOISE=/path/to/P1-noise python3 scripts/perception-reference/test_cli.py
```

Locked Rust formatting, workspace tests, clippy and input-pin checks passed. Native opt-ins were explicitly executed as described above; unrelated opt-in suites remain unexecuted. W/J/P family tests passed without skips using verified originals. The preserved environments and cached reference image were not modified.

After #43 integration at `7d2c8c0`, the resource runner/checker adopts the same mechanics. Resource inputs remain a complete copied project, the launcher keeps its 300-second bound, and its scientific oracle is unchanged. New resource attempts use common `launcher.json` / `attempt.json` metadata. Their original archive (`5e47509f94185bf201bb0a1f8b09be835f15e73533b94899c0b77c5bfc61aae6`) and source identity remain unchanged. The new checker reproduces all six committed final #43 analysis reports exactly, preserving the original missing-mesh attempt as failed. Seven resealed semantic counterexamples and the resource CLI tests pass. An initial comparison to the older capture-time reports failed because those reports preceded #43’s silhouette-check amendment; this comparison and its explanation are retained separately.

A fresh upstream `unsupported-joint` negative at clean `958624a` passes through the shared launcher with the complete resource project and common-source snapshot. Its diagnostic remains a negative control, with scientific qualification blocked. The final process audit found zero live matches among 366 recorded native process birth identities; the exact resource container is also absent.

The [summary](summary.json), [source audit](source-audit.json), [archive index](archive-index.json) and [local archive audit](archive-audit.json) link every new observation and report to retained bytes. The final archive is 8,266,220 bytes, SHA256 `48ee9bd0db3fa41761f8163a7aed3fa918c5cd155a702f8acb1984e7641db4e9`, with all 4,875 original members verified. The index SHA256 is `a330283765d80131968e28749ae237e70862a287f1315c25fc5708bfa0e88cc8`. The [independent authenticated download](download-verification.json) verified the archive, provider digest and every original member after upload, without changing the seal or index.

The first new resource adoption capture at `958624a` exposed a metadata collision: container environment capture overwrote the shared launcher’s `environment.json`. Its original bytes and successful negative diagnostic remain retained, but it lacks the original host command record. A public-runner RED reproduces the collision; the corrected common helper writes `launcher.json` separately, preserving both records. A fresh bounded unsupported-joint capture verifies the correction.

Independent review then reproduced bytecode writes when a capture’s own embedded `source/check.py` imported the common helper. The original repro and RED remain retained. The correction disables bytecode writes before local imports, and the public regression now executes embedded checkers, runner help, and perception comparison while comparing every file and hash before/after. All four families preserve the exact inventory and reach the expected semantic rejection. The earlier detached-snapshot test remains as separate path-resolution coverage.

The superseded local seal (`d9bdadb8351f8100cd86ccdbbd9a729ba116d8f4a8017fd855bffd2106d481e6`) was created immediately before independent review found the embedded-bytecode issue. It was never published. Its original index, audit and reason for supersession are retained under `review-evidence/context/superseded-*`; the final archive contains the original observations plus the correction history without nesting the earlier archive.

The native supervisor used in measurements is recorded with SHA256 `e7559418dcd2b5be0c1a4218bced700c38585aacb67d69dea3971cb29c9f7fbc`. Independent review later rebuilt the same runtime source. The later binary hash is a separate record, never substituted into the earlier observations. Reproducible build products are excluded from the archive; exact native source snapshots, lock inputs and measured hashes remain included.

Verify the downloaded archive before extracting it:

```sh
python3 docs/validation/review-fixes-2026-10-16/verify-archive.py /path/to/review-fixes-48ee9bd0db3fa417.tar.gz
```

The final evidence asset **646790766**, `review-fixes-48ee9bd0db3fa417.tar.gz`, is stored in the [private unpublished draft](https://github.com/yoelfme/rosm-2/releases/tag/untagged-4cc52d6d158a73b06270), release `414625283`, logical tag `phase1-development-evidence-20261016`. Draft access requires authenticated repository **write** permission; repository read permission alone does not make this draft accessible. The parent agent uploaded and independently downloaded the asset.

```sh
gh api -H 'Accept: application/octet-stream' \
  repos/yoelfme/rosm-2/releases/assets/646790766 \
  > /tmp/review-fixes-48ee9bd0db3fa417.tar.gz
```
