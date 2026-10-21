# Diagnostic capture and CLI integration check

This supplement evaluates a **new** native capture from clean merge revision
`a8501991545ee1a45775f10758a7fba7bc68b635`, including integration
`06f536dd80286628d4d127423e35fd7d6f802893` (diagnostic recovery #30 and ROS
packaging/CLI #33). The earlier `ba06e03` capture and archive remain unchanged.
No production code change was needed for compatibility.

The current native normal Stop computes a scoped `pass`, with the release
aggregate still `blocked`. The original bounded stdout collector retained all
**1,567 bytes**, reported EOF and closure, and recorded zero dropped bytes and
records. The guardian's original `worker_termination` observation is retained.
The same capture proves failed pending requests, rejected stale responses, one
graceful owned-launcher signal, owned launcher/helper absence and external-control
survival within the evaluator's declared bounded scope.

The exact executed supervisor SHA-256 is
`a7decb59fd6684b0eda6a19120fced3cb952c04957e0d76594acd16eb2703cdd`.
The compiled analyzer source hash remains
`69d73108a45e39f55f61146421d721411dbda533c758b39e8f1cd1958f87bfcb`.
The changed executable identity reflects the integrated runtime and diagnostics;
the original archived executable is not relabelled.

Three separate copies of this real capture were modified and fully rehashed:
reported dropped bytes/records, missing EOF, and a false legacy non-applicability
claim that omitted bounded-capture status. All three retain **valid integrity**
and compute **blocked** cases from semantic evidence. Their original baseline
is unchanged, and each copied bundle keeps the full report and artifact hashes.

The eight original reference39 manifests still have valid integrity, blocked
aggregate qualification, and no supervision analyzer dispatch. `cargo run --
evaluate ...` continues selecting `rosm-supervisor` after addition of the separate
`rosm` binary. The 32 supervision fixtures and 24 existing integrity fixtures,
locked library tests, all-target clippy, formatting and input-pin checks passed.
The unrelated full descendant-process matrix was not rerun for this check.

[attempts.tar.gz](attempts.tar.gz) preserves 137 files (40,850 compressed bytes),
including raw native observations, resealed copies, reports, check logs, exact
commands, source hashes and a reproducible `check-copies.py` driver.
[archive-index.json](archive-index.json) records the archive digest and every
member's byte count/SHA-256; all 137 members were read back and matched.
[summary.json](summary.json) records the original computed outcomes and identities.

Reproduce from the merge revision, using new destinations:

```sh
cargo test --locked --workspace --lib --test evidence_contract --test supervision_evidence
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all --check
python3 scripts/check-inputs.py
python3 scripts/capture-supervision-evidence.py \
  --binary target/debug/rosm-supervisor --output /tmp/rosm-evaluator-integrated-new
python3 -m tarfile -e \
  docs/validation/supervision-evaluator-2026-10-16/integration-30-33/attempts.tar.gz \
  /tmp/rosm-evaluator-integration-originals
python3 /tmp/rosm-evaluator-integration-originals/check-copies.py \
  target/debug/rosm-supervisor /tmp/rosm-evaluator-integrated-new \
  /tmp/rosm-evaluator-integrated-negative-new
cargo run --locked -- evaluate /tmp/rosm-evaluator-integrated-new/index.json
```

The final command intentionally exits nonzero because full C15/G7 and G1–G7
coverage remains absent. This supplement adds current diagnostic-collector
compatibility; it does not expand the analyzer to multi-authority takeover,
statistical calibration, reset, signed relocation or independent LAN evidence.
