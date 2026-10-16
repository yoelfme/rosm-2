# Bounded supervision evaluator — issue 31

Implementation: `ba06e036f575ee7d9a496ad6ab554c1426120de4`. The final native
capture records that clean source revision and the executable actually run.
Owning ticket: [#31](https://github.com/yoelfme/rosm-2/issues/31).

A separate [integration supplement](integration-30-33/README.md) records a new
native capture after diagnostic recovery and ROS CLI integration. The original
capture below keeps its original source and executable identity.

The public `evaluate` CLI now computes a bounded process-policy result from
indexed original guardian/worker journals, stable process identities, independent
before/after observations and fixed deterministic rules. A submitted manifest
result cannot establish the computed outcome. JSON and a readable explanation
name each rule, its artifacts, the ruleset revision, compiled source SHA-256 and
running executable SHA-256. [The input contract](../../development/supervision-evidence.md)
defines this analyzer's exact scope and non-applicability rules.

**A fresh native normal Stop computed `pass`; the release aggregate remains
`blocked`.** The real infrastructure worker produced an original stale response
which was rejected; a second request remained pending until invalidation and
failed; the launcher received one graceful INT; its launcher/helper birth
identities were observed absent; and the independently launched external control
remained alive. Trigger-to-graceful intent was 16.766 ms, reported without an
invented detection threshold. Owned absence was observed within the five-second
grace interval. The original supervisor process exit status is also retained.
This is not a ROS, Harmonic, full cleanup-authority, reset or LAN qualification.

The 32 retained deterministic contract fixtures produced their specified outcomes:

| Computed outcome | Fixtures |
| --- | ---: |
| Scoped pass | 2 |
| Semantic failure | 10 |
| Blocked semantic evidence | 19 |
| Blocked integrity | 1 |

All 32 harness assertions passed. These counts describe expected counterexamples,
not 32 successful product runs. They cover surviving owned processes, external
signals/death, changed five-second deadlines, live ownership beyond the TERM
deadline, KILL before two full seconds, failed final inventories, unterminated
requests, accepted stale generations, and original observations contradicting
reported flags. Recomputed hashes on semantic negatives demonstrate that those
checks reach the analyzer. Separate cases reject missing/broken references,
unsupported schemas/rules, absent inventories/events, ambiguous birth identities,
clock origins/domains, truncated intervals/JSONL, blank non-applicability reasons,
modified checksums, and bounded collector drops or missing EOF.

Escalation timing with unapproved dispatch/observation lateness remains blocked.
The rules preserve the accepted five seconds from graceful completion and two
seconds from actual TERM completion. The nine-second test watchdog in older
cleanup probes is never used as a release allowance. No candidate-derived
threshold or approved tolerance was invented.

The integrated reference39 archive was evaluated unchanged: all eight original
manifests retain valid integrity, blocked aggregate qualification and blocked
unimplemented case coverage. No reference trial is dispatched to the supervision
rules. Statistical registration and reference calibration remain separate work.

## Evidence and reproduction

[attempts.tar.gz](attempts.tar.gz) contains 378 files: the 32 rehashed contract
bundles, original early/final native captures, red/green development logs, exact
commands/host provenance, reference compatibility reports, final check logs,
source snapshots and the final executable. [archive-index.json](archive-index.json)
records every member's bytes and SHA-256 plus the archive's own digest. Every
member was read back and matched. [summary.json](summary.json) records individual
fixture outcomes and the final native rule explanations.

The first native capture and exploratory red/green logs predate the committed
implementation; their original results remain unchanged and are not substituted
for the final capture. Some intermediate failures are intentional TDD failures;
others record tightening the contract, including a confirmed live final inventory
that had previously been masked by an earlier empty snapshot. Final contracts
and `native-final` identify the committed implementation above.

From that revision:

```sh
cargo test --locked --workspace --lib --test evidence_contract --test supervision_evidence
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all --check
python3 scripts/check-inputs.py
python3 scripts/check-supervision-evidence.py target/debug/rosm-supervisor \
  --output /tmp/rosm-evaluator-contract-new
python3 scripts/capture-supervision-evidence.py \
  --binary target/debug/rosm-supervisor --output /tmp/rosm-evaluator-native-new
```

All listed checks passed. Python source compilation also passed. The 24 existing
integrity CLI cases remain green. Cleanup algorithms were not modified, so the
220-second descendant-process matrix and unrelated ROS/Harmonic integrations
were not rerun for this evaluator-only change.

To inspect original evaluations without launching processes:

```sh
python3 -m tarfile -e docs/validation/supervision-evaluator-2026-10-16/attempts.tar.gz \
  /tmp/rosm-evaluator-originals
cargo run --locked --bin rosm-supervisor -- evaluate \
  /tmp/rosm-evaluator-originals/native-final/index.json
```

The last command intentionally exits nonzero: the bounded case passes while
`gate_result` stays blocked. The archived JSON/human report retains the original
analyzer executable identity; a rebuilt executable may have a different binary
hash while preserving the compiled source hash and computed rules.

## Unqualified scope

Only a complete single guardian journal is supported. Multi-authority takeover,
loss of the authoritative journal, all-authority loss, pre-trigger process exit,
actual kernel PID wrap, per-descendant exit codes/reaping, cross-host clock
alignment and the entire C15/G7 matrix remain unqualified or blocked. Linux
execution was not exercised in this ticket. Diagnostic collector compatibility
is covered at the typed fixture boundary; a native capture using that later
integration requires its own recorded check. No G1–G7 gate can pass from this
subset, and no statistical calibration or approval is supplied.
