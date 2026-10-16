# Issue #44: registration and bounded reference analysis

The draft-registration CLI and independent freefall oracle are implemented at
`5d7130e83acefab57e0583b26fa50c9769137a56`. The retained analysis ran from that clean
revision. [Implementation and exact reproduction commands](../../../scripts/reference-registration/README.md)
describe the public CLI, typed contract, generic construction-package draft seam,
conditional power calculation, and deliberately bounded raw-data importer.

The [machine report](bounded-analysis/report.json) and
[human report](bounded-analysis/REPORT.md) retain all eight original issue #39
trial records. [The complete unchanged original archive](bounded-analysis/original-reference.tar.gz)
has SHA-256 `9ab78192fe138b006f4d1ff8adc859cd403ca20ef7ba62a8dfe1b35bb121f21f`.
It is byte-identical to the existing original evidence archive; no original failure,
abort, source-state record, process log, observed row or prior result was discarded.
This is hash verification against a pinned original archive/ledger, not author or
human-approval authentication.

| Original trial | Original outcome | Derived handling |
|---|---|---|
| issue39-attempt-001 | Failed compilation | Retained, excluded from numerical estimates |
| issue39-attempt-002 | Failed original comparison | Retained with original reason, excluded |
| issue39-attempt-003 | Blocked exploratory capture | Retained, earlier source revision |
| issue39-attempt-004 | Blocked exploratory capture | Retained, earlier source revision |
| issue39-abort-001 | Deliberate early abort | Retained, incomplete window |
| issue39-final-001 | Blocked scientific claim, complete capture | Independently analyzed |
| issue39-final-002 | Blocked scientific claim, complete capture | Independently analyzed |
| issue39-final-aborted | Deliberate early abort | Retained, incomplete window |

The two complete final captures retain their original clean source revision
`0937bc15a6b25e7e3bd30c096fab70c0f0d77af9`, pinned Linux Harmonic/DART image,
package/plugin identities and 1 ms step. The later analyzer has its own revision,
source snapshots and [clean source-state record](bounded-analysis/source-state.json).
The report does not relabel historical captures as having used this new analyzer.

Both selected captures use seed 39 and have 1,200 native rows, including 606
pre-contact samples. With the independent Newtonian vertical trajectory, each
whole-trial estimate is:

| Metric | Value (world-frame meters) |
|---|---:|
| Mean vertical residual | −0.0014871499999975794 |
| RMS vertical residual | 0.001716505505862329 |
| Maximum absolute vertical residual | 0.0029693999999942655 |

These are descriptive reference observations, not native candidate fidelity or
calibrated tolerances. There are zero independent-seed pilots and two fixed-seed
repeats, each measuring 1.2 simulation seconds after zero settling. This does not
satisfy the accepted minimum of ten independent pilots plus three repeats and
60 measured seconds per configuration/condition. Identical repeat estimates do not
establish zero variance or justify treating a pilot variance as known population
variance. Uncertainty, application engineering limits, proposed margins, anticipated
effects, power designs and actual approvals remain absent in the frozen example.
All applicable scientific claims remain blocked.

The validator separately computes conditional power for the implemented
known-σ normal TOST design when a typed proposal supplies it. Tests exercise a
visibly synthetic 95% marginal-power example and a three-metric example whose
conservative joint lower bound is only 85%. The formula, justified-known-σ
assumption, α/m worst-case Holm threshold and union bound are explicit in the
implementation guide. No synthetic calculation alters the original pilot counts,
duration, missing assumptions or missing human review.

## Verification

[Command records](checks/commands.json) retain exact commands and actual exits;
[the initial run record](checks/final-commands.json) identifies the clean-source
capture commands. Eight public CLI tests pass. They exercise the real full archive,
rehashed malformed observations, duplicate sample/seed identities, zero observations,
typed finite values, wrong frames/units/windows, source/profile/analyzer hash changes,
omitted failed trials, immutable output, generic asset tampering, unsupported methods,
registration identity changes, zero versus missing margins, and conditional power.
Tests construct synthetic approvals only as explicitly synthetic and verify that
they remain unverified and blocked.

[TDD logs](tdd/) preserve red and green attempts. `power-green.log` is intentionally
retained despite its name: it records a failed assertion caused by a rounded worked
example margin. `power-green-corrected-example.log` records the corrected full-precision
example. The final suite and source compile checks pass. No failed run was renamed
to a success or silently deleted.

The existing Rust evidence evaluator reads the new schema-v1 manifest/index without
changes to its compatibility contract. [Its actual output](checks/foundation-evaluate.json)
reports `integrity: valid` and `gate_result: blocked`, including that no registered
scientific case analyzer is selected. The local registration analyzer independently
computes the descriptive report; the Rust evaluator's integrity acceptance is not
scientific approval. The derived bundle uses `stage: feasibility`, pending review,
and an explicitly non-applicable approved-registration pointer; the unapproved typed
draft is an indexed artifact. Re-verification of the committed copy also passes.

No new simulator trial, native Mac performance run, full pilot calibration,
scientifically approved margin, independent human review, held-out validation or
release-gate qualification was performed by this ticket. These prerequisites remain
visible blockers for later phases. Generic draft validation verifies declared asset
bytes and structure; W/J/P-specific raw analysis and complete calibration are separate.
