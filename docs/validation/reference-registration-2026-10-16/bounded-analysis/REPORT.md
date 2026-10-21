# Bounded reference analysis

Integrity: valid. Analysis: descriptive. Calibration: incomplete. Scientific claim: blocked.

| Original trial | Original result | Derived use |
|---|---|---|
| issue39-abort-001 | fail | retain; incomplete planned window |
| issue39-attempt-001 | fail | retain; no metric estimate from failed execution or original failed comparison |
| issue39-attempt-002 | fail | retain; no metric estimate from failed execution or original failed comparison |
| issue39-attempt-003 | blocked | retain; capture source differs from frozen clean implementation |
| issue39-attempt-004 | blocked | retain; capture source differs from frozen clean implementation |
| issue39-final-001 | blocked | one complete trial estimate |
| issue39-final-002 | blocked | one complete trial estimate |
| issue39-final-aborted | fail | retain; incomplete planned window |

Every failed, aborted and exploratory record remains in the unchanged original archive.

Diagnostics:

- approval_unverified: This CLI verifies no human identity or approval; approval claims cannot authorize scientific publication.
- independent_plan_incomplete: The seed plan does not cover the minimum independent pilot count.
- held_out_plan_missing: No held-out validation seeds registered.
- engineering_limit_missing: Application-derived limit and owner acceptance absent.
- margin_missing: No proposed numerical margin registered.
- effect_missing: Justified anticipated true discrepancy absent.
- power_design_missing: No supported power design and variance assumptions supplied.
- engineering_limit_missing: Application-derived limit and owner acceptance absent.
- margin_missing: No proposed numerical margin registered.
- effect_missing: Justified anticipated true discrepancy absent.
- power_design_missing: No supported power design and variance assumptions supplied.
- engineering_limit_missing: Application-derived limit and owner acceptance absent.
- margin_missing: No proposed numerical margin registered.
- effect_missing: Justified anticipated true discrepancy absent.
- power_design_missing: No supported power design and variance assumptions supplied.
- owner_approval_missing: Required human role has no independently verified approval: owner
- calibration-author_approval_missing: Required human role has no independently verified approval: calibration-author
- independent-reviewer_approval_missing: Required human role has no independently verified approval: independent-reviewer
- pilot_independent_count: At least ten independently seeded complete trials per configuration/condition are required.
- pilot_repeat_count: At least three complete fixed-seed repeats are required.
- pilot_duration: Original 1.2-second observations are not a 60-second measured pilot after settling.
