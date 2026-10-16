# Typed registration and bounded reference analysis

Issue #44 supplies an executable draft-registration boundary and an independent
Newtonian analysis of the complete original issue #39 archive. It preserves the
accepted [calibration contract](../../docs/product/release-gates.md#reference-calibration-and-tolerance-registration).
A well-formed draft and successful file-integrity check are not scientific approval.
The CLI never publishes an equivalence pass, verifies a human identity, or executes
an archived analyzer.

## Run the bounded example

Run from the repository root with Python 3.10 or newer and the frozen implementation.
Choose a new output directory; existing outputs are never overwritten.

```sh
python3 scripts/reference-registration/cli.py validate fixtures/reference/registration/freefall-demo.json
python3 scripts/reference-registration/cli.py analyze \
  --registration fixtures/reference/registration/freefall-demo.json \
  --archive docs/validation/reference-trial-2026-10-15/attempts.tar.gz \
  --output .reference/registration/reproduction
python3 scripts/reference-registration/cli.py verify-result .reference/registration/reproduction
cargo run --locked --bin rosm-supervisor -- evaluate .reference/registration/reproduction/index.json
python3 scripts/reference-registration/test_cli.py
```

Exit codes: `template` succeeds with 0; malformed/inconsistent inputs produce 1;
valid draft validation, descriptive analysis and derived-integrity verification
produce 2 because the scientific claim is blocked. Argument-parser usage errors
also exit 2 but print usage to stderr, not a scientific JSON result. The existing
Rust evaluator exits 1 for this deliberately blocked feasibility bundle.
`inspect-trial DIR --registration REG` performs semantic preflight on one original
trial directory. Its `complete_ledger_verified: false` cannot establish completeness
of a batch. `verify-result` checks retained bytes and bindings; it does not replay
analysis, authenticate authors, or approve science.

The analysis reads all eight original records and all raw archive members. It
retains original results/reasons/revisions and excludes failed executions or failed
original comparisons, aborted windows, and exploratory source revisions using
registered rules. Only `issue39-final-001` and `issue39-final-002` match the final
clean source and complete capture. They have the same seed 39, 1,200 samples at
1 ms, and 1.2 seconds of simulation after zero settling. They count as two fixed-seed
repeats and zero independent-seed trials, not the accepted 10 + 3 / 60-second pilot.

For each retained complete trial the oracle computes `z(t) = 2 - 4.9*t*t` from the
frozen 2 m initial center height and 9.8 m/s² gravity. It uses samples strictly
before both the observed first ground contact and the analytic contact time
`sqrt(3.6/9.8)`. The three registered whole-trial metrics are mean, RMS and maximum
absolute vertical residual, in world-frame meters. There is no fitted trajectory,
time shift, candidate implementation, estimated confidence interval, or calibrated
error margin. The average of the two repeat estimates is descriptive; absent
uncertainty stays absent even when the repeats have identical estimates.

## Reuse the draft contract for another construction package

`template --output NEW.json` writes the freefall example. The schema is intentionally
small and exact: unknown fields, including caller-supplied pass/power flags, fail.
The generic command uses the same typed contract without assuming the package is
freefall:

```sh
python3 scripts/reference-registration/cli.py validate-draft draft.json \
  --profile-root path/to/profile-assets --analyzer-root path/to/analyzer-sources
```

This command verifies every declared relative file path against its SHA-256 and
checks profile/configuration/condition identity, source/engine/dependency hashes,
metric identities/formulas/units/frames, sample unit, windows, seeds, engineering
limits, margin/effect proposals, power design and review claims. It verifies only
the supplied profile/analyzer files, not a future package's raw ledger, authors,
capture provenance or completeness of the package's chosen asset inventory. Those
need a package-specific importer/checker. The profile asset map can include all
W1/W2/J1/J2/P1/P2 files and their manifest; register each configuration/condition
separately for calibration. The accepted numeric minima remain mandatory.

Metric IDs/formulas outside the three implemented freefall methods are retained as
proposals with `unsupported_metric_method`; their power is absent. Unsupported
power methods similarly produce a blocker in generic drafts. The current design
object has the explicit known-sigma schema; a future method with a different
parameter schema needs a versioned extension. No user formula string is evaluated.
The pinned `validate`, `inspect-trial` and `analyze` commands reject these unsupported
methods and any change to the pinned original source/profile/analyzer identities.
A reusable draft does not imply generic raw-data analysis has been implemented.

Registration identity is SHA-256 of canonical JSON for the entire `body` (sorted
keys, compact separators, finite numbers). Changes to assets, source/dependencies,
solver data, metrics, engineering limits, margins, windows, analyzer or seed plan
therefore require a new identity; `supersedes` can retain the prior identity.
Claims outside the body must explicitly bind that identity. A claim is always
unverified, even if all names and evidence URLs are populated. The independent
reviewer must differ from the owner and calibration author. Synthetic claims require
`purpose: synthetic` and can never become real approval. The independently verified
owner acceptance and calibration/reviewer approval steps remain external work.

Fields are typed: booleans and numeric strings cannot substitute for numbers;
NaN/infinity, duplicate JSON keys, duplicate metrics/seeds/samples, incoherent
windows and altered hashes fail. Explicit zero margin remains present but has an
empty interior and blocks equivalence; missing margin remains `null`. Missing
observations are invalid and never converted to zero error. Whole trials are the
sampling/resampling unit. Calibration seeds, fixed-repeat seed and held-out seeds
must be disjoint; previously exposed seeds cannot be held out. A changed
registration cannot make previously exposed data fresh: carry the complete exposed
seed history forward and independently review it. The pinned importer also keeps
original seed 39 exposed and checks every observed seed against the declared plan.
Generic validation cannot discover undisclosed historical exposure.

## Conditional power calculation

The only implemented design is `normal-known-sigma-tost`. It assumes independent,
identically distributed normal **whole-trial differences** with a scientifically
justified known population standard deviation σ. A sample variance from a pilot is
not known σ. This CLI never substitutes an observed pilot variance, and a typed
assumption assessment does not verify the assumptions. Unknown variance, paired or
clustered designs, nonnormal data, categorical/distribution/trajectory statistics,
asymmetric limits and bootstrap designs need their own supported method. They
cannot acquire a pass by supplying an asserted power number.

For anticipated true discrepancy δ, symmetric margin Δ, n independent trials and
per-metric one-sided level α′, let `SE = σ/sqrt(n)` and
`z = Φ⁻¹(1−α′)`. Both one-sided bounds are strictly inside the margin exactly when

```text
L = −Δ + z SE < mean difference < U = Δ − z SE
power = Φ((U−δ)/SE) − Φ((L−δ)/SE), if U > L; otherwise 0
```

This follows directly from `mean difference ~ Normal(δ, σ²/n)`. The anticipated
δ must be justified and strictly inside Δ; zero needs justification too. The
application-derived engineering limit is a separate object, and Δ cannot exceed
it. Nonzero-effect and changed-variance sensitivity scenarios are computed and
required. Missing assumption assessment, plans or sensitivity remains diagnostic
even if the conditional number exceeds 90%.

The registered within-profile family contains every metric. Holm is declared;
power planning conservatively uses α′ = 0.05/m for **each** of m metrics, the
strictest Holm threshold. This is not a claim that actual Holm p-value evaluation
has run. For computed marginal powers pᵢ, the joint probability of all metrics
succeeding is bounded below by `max(0, 1 − Σ(1−pᵢ))`, by the union bound, without
assuming independence between metrics. Both per-metric power and the joint bound
are compared with the registered target of at least 0.90. Missing any pᵢ leaves the
joint bound absent. This conservative bound may require more trials than a justified
joint model. The tests include a synthetic one-metric 95% example and a three-metric
case with 95% marginal powers but only an 85% joint lower bound.

The equivalence/power interpretation follows the primary author discussion in
[Lakens, Statistical Inferences: equivalence testing and interval-test power](https://lakens.github.io/statistical_inferences/09-equivalencetest.html#power-analysis-for-interval-hypothesis-tests),
consulted 2026-10-16. The known-σ formula above is an explicit normal-distribution
derivation; it must not be substituted for unknown-variance t-test power. The
accepted minimum pilot, independent review and held-out data requirements apply
regardless of synthetic planning calculations.

## Evidence and limits

Derived output is exclusive-create and retains the unchanged original archive,
registration, computed report, executed source bytes, actual Git/dirty state,
commands/environment/process identity, wall timing, and a schema-v1 foundation
manifest/index. The manifest is `stage: feasibility`, with a blocked G4 result,
pending review and no fabricated approved-registration pointer. Its candidate
field identifies the analyzer, not a native candidate simulator. The execution
`planned_duration_s: 60` is an analysis processing budget, not a simulated pilot or
an enforced process timeout; original simulation windows are reported separately.

The original archive is hash-verified against the pinned original archive/ledger.
Hashes establish byte integrity relative to those pins; they do not authenticate
capture authors or human approval. Original capture provenance and this later
analysis revision stay distinct. A later source change requires a new registration
and new output; use the recorded implementation revision to replay historical
results. All full original successes and failures remain available locally, without
requiring access to a draft GitHub release.
