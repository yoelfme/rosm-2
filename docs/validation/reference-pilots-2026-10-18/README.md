# Reference-only pilot preparation — 2026-10-18

**Provisional descriptive evidence; scientific and release claims remain blocked.**
This packet belongs to [issue #54](https://github.com/yoelfme/rosm-2/issues/54); the
remaining design and campaign are tracked in [issue #57](https://github.com/yoelfme/rosm-2/issues/57). It preserves the accepted
[calibration contract](../../product/release-gates.md#fidelity-calibration-and-threshold-registration).
It does not reopen the frozen W1/W2/J1/J2/P1/P2 construction or the source-build,
local-check decision. Containers remain independent reference tools.

## Concrete review inputs

- `pilot-plan-v2.json` records the executed periodic-motion proposal: 20 seconds
  simulation settling, followed by 60 seconds measured, ten independent seeds and
  three fixed-seed repeats for each selected condition. Whole trials are the units.
- `pilot-plan-v3.json` prepares all twenty conditions while preserving original
  assets. For one-shot cases, zero simulation settling retains the initial event,
  and all 60 seconds remain observed. Early event and late rest descriptors remain
  separate. Its suitability requires scientific review before a calibrated claim.
- `approval-inputs.json` retains all 24 prior frame-specific registration proposals,
  their original identities, formulas, units and absent numerical decisions.
- `construction-descriptors.json` contains reproducible scalar reductions from the
  immutable independent oracle reports. All 23 current and 49 historical attempts
  remain in the imported ledger and original archives. They are not added to the
  independent pilot count.
- `failed-seed-attempt.json` records the first native failure unchanged: the pinned
  `gz sim` Ruby bridge rejected a seed above signed-int32 range before readiness.
  `superseded-pilot-plan-v1.json` preserves that earlier plan. Version 2 fixes the
  seed domain; no failed attempt becomes a successful one through relabeling.

The preparation command and public test seam are documented in
[`scripts/reference-calibration`](../../../scripts/reference-calibration/README.md).
Original native and analysis archives are available from the authenticated private
[draft evidence store](../construction-freeze-2026-10-16/archives.json). SHA-256
identities establish exact-byte linkage, not author authentication.

## Decisions still required

1. **Owner: application-derived engineering limits.** Fill the limit and rationale
   for every registered metric in `approval-inputs.json`. Needed requirements include
   acceptable clearance/penetration and pose error, joint/slider positioning and
   stopping accuracy, and depth/color/frame/timing accuracy across declared ranges.
   Units and physical context matter. A limit chosen because an observed number
   passes is not an application requirement. Exact semantic invariants remain
   separate from continuous numerical tolerances.
2. **Calibration maintainer: complete numerical methods and trial design.** Review
   settling and transient event/rest strata, stationary-versus-moving noise,
   exclusions, alignment, missing classes and instrumentation precision. The new
   scalar descriptors do not implement the entire original proposed metric family.
   Preserve each required metric; add implementations and collect the remaining
   conditions rather than dropping difficult metrics.
3. **Maintainer plus independent reviewer: uncertainty, multiplicity and power.**
   A sample SD of reference trials is not a known population variance of future
   reference/candidate differences. Specify pairing or independence, an appropriate
   distribution/resampling method, variance uncertainty, a reasoned nonzero
   anticipated discrepancy strictly within the proposed margin, and sensitivity.
   Retain alpha 0.05, at least 90% planned power, and Holm within-profile correction
   or a justified joint bound. Existing known-sigma TOST tooling is applicable only
   when its assumptions have actually been justified; no such justification is
   asserted here.
4. **Human approval and immutable registration before candidate validation.**
   The owner accepts engineering limits, calibration author signs provenance, and
   another reviewer verifies analysis. Fresh validation seeds must remain separate
   from every exposed construction/pilot seed. No candidate or held-out validation
   has run as part of this work.

The reference pilot runs share the development Mac with other implementation and
analysis work. Internal clocks and processing observations are retained, but there
is no quiet-host control or uninstrumented performance claim. Between-trial
dispersion is descriptive; no stationarity or future-variance model is asserted.

## Remaining campaign

The full twenty-condition minimum is 260 complete trials, each with at least 60
measured simulation seconds; periodic motion also has 20 settling seconds. A
complete J1/J2 motion subset covers two conditions, leaving eighteen conditions
and 234 minimum trials. Failed/reference-invalid attempts add to retained evidence
and never reduce these minima. The minima do not establish sufficient power.

Version 3 is executable preparation, not an instruction to launch the entire
campaign without checking storage, the reference design and pending approvals.
Record remaining capture/analysis coverage, storage estimates and exact reproduction
revisions in the execution report alongside this packet. Local workbench behavior,
LAN interoperability, native performance and scientific fidelity have distinct
acceptance evidence.
