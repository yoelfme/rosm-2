# Reference-only pilot preparation

Issue #54 extends the immutable construction inputs with **provisional reference
pilots**. It never runs the ROSM-2 candidate, evaluates equivalence, authenticates
reviewers, or asserts scientific approval. Original construction archives and
failed attempts stay unchanged.

The public seams are `plan`, `capture`, `import-construction`, `import-pilot`, and
`summarize`. Python 3.11 or newer is required for `hashlib.file_digest`. Native
capture requires the already pinned reference Docker image, not a product runtime
container. Capture uses the existing isolated, network-disabled reference runner
with fresh output directories. Run one world at a time.

```sh
# Version 2 reproduces the executed periodic-motion proposal.
python3 scripts/reference-calibration/cli.py plan --version 2 --output /tmp/pilot-plan-v2.json
python3 scripts/reference-calibration/cli.py capture \
  --plan /tmp/pilot-plan-v2.json --trial J1-motion-independent-01 \
  --output /tmp/NEW-J1-motion-independent-01
python3 scripts/reference-calibration/cli.py import-pilot \
  --capture /tmp/NEW-J1-motion-independent-01 --output /tmp/NEW-J1-estimate.json

# Version 3 also prepares all transient conditions. Inspect before scheduling.
python3 scripts/reference-calibration/cli.py plan --version 3 --output /tmp/pilot-plan-v3.json
python3 scripts/reference-calibration/cli.py capture \
  --plan /tmp/pilot-plan-v3.json --trial P2-noise-independent-01 \
  --output /tmp/NEW-P2-noise-independent-01 --dry-run

# Import pinned construction-oracle results; archive code is never executed.
python3 scripts/reference-calibration/cli.py import-construction \
  --archive PATH/issue45-construction-analysis-v2-c859b83c46da1bf8.tar \
  --output /tmp/NEW-construction-descriptors.json
python3 scripts/reference-calibration/test_cli.py
```

Every plan records all twenty W/J/P configuration/condition combinations, ten
independent seeds and three fixed-seed repeats each, immutable asset hashes,
measurement windows and missing approvals. Version 2 executes the four periodic
motion conditions. Its 20-second simulation settling window preserves full command
cycles before measuring `(20,80]` seconds. Version 3 additionally proposes `(0,60]`
for one-shot conditions: zero simulation settling preserves the initial event;
two paused wall seconds for transport setup do not become simulation settling.
No event is delayed, reset or silently removed. Native assets, rates and sensor
sizes stay frozen. Version 3's longer 1,800-second engine watchdog is an execution
budget, not a performance acceptance limit. The outer launcher allows 1,920 seconds.

All seeds fit the pinned Ruby bridge's nonnegative signed-int32 argument. Version
1's larger-seed failure remains evidence. Version 3 excludes the full version 2
seed proposal as well as recorded earlier exposure. Held-out seeds are absent;
no displayed calibration seed can later be relabeled held out.

The construction importer reads concrete scalar metrics from the hash-pinned
independent family-oracle output, preserving 23 current and 49 historical attempt
records. It does not call those trials pilots. Perception reductions weight frame
residual moments by pixel count **within each trial**; pixels are not independent
simulation replications. Missing metrics are not replaced by zero.

The pilot importer verifies the complete capture index, exact frozen assets,
plan/seed/role/window, original success, native family checks, and each measured
1-ms sample. Periodic descriptors are mean and RMS velocity-minus-request, with
no fitted time shift. They include controller/constraint response and asynchronous
command dispatch; they are not reference-versus-candidate fidelity metrics.
Transient import retains independent family event descriptors and splits contact
maxima at 14 seconds into early event and late rest; perception depth moments split
at 6 seconds into the original occluder interval and later stationary targets.
These are explicitly proposed analysis strata, not approved tolerances.

`summarize --input trials.json --output NEW.json` accepts
`{"purpose":"reference-only","trials":[...]}` using the `trial` records returned by
`import-pilot`; `purpose: synthetic` is for tests. It separates independent seeds,
fixed repeats and construction records. Mean, sample standard deviation and range
are between-whole-trial descriptors. One trial has absent SD, not zero uncertainty.
Repeated deterministic seeds never increase independent sample count. Differing
capture protocols/windows and duplicated independent seeds are rejected. The
summary itself does not authenticate supplied records; retain importer reports and
raw indexes. Even meeting 10 + 3 / 60 s minima is not scientific approval or proof
of independence, stationarity, adequate precision or power.

Full native tests require explicit evidence paths; without them they **skip**:

```sh
CALIBRATION_ANALYSIS_ARCHIVE=PATH/analysis.tar \
CALIBRATION_PILOT_CAPTURE=PATH/J1-motion-independent-01 \
  python3 scripts/reference-calibration/test_cli.py
```

See the [approval packet](../../docs/validation/reference-pilots-2026-10-18/README.md)
for exercised coverage, retained failures and remaining review inputs. There is no
approved numerical margin, known population variance, effect-size assumption,
validated multiplicity procedure, power calculation or candidate result here.
