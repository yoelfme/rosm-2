# Independent freefall reference trial

This public CLI captures one generic upstream Harmonic/DART freefall trial in the
pinned Linux reference image. It has no native candidate dependency and supplies
no LAN or native performance evidence. Python 3, Docker, Git and the existing
image below are required. It never pulls an image or uses the network.

```sh
python3 scripts/reference-trial/run.py \
  --output .reference/freefall-001 --trial-id freefall-001 --seed 39
python3 scripts/reference-trial/check.py .reference/freefall-001
cargo run --locked --bin rosm-supervisor -- evaluate .reference/freefall-001/index.json
```

The capture and analytic checker return zero only for complete descriptive
comparisons. The foundation evaluator intentionally returns nonzero with
`integrity: valid` and `gate_result: blocked`: no engineering limit, calibration,
confidence interval, numerical margin, reviewer or owner acceptance is invented.
The schema's `candidate` identifies the **capture instrumentation**, as stated in
`claim_scope`; it does not identify a native simulation candidate.

Each output directory must be new. All source scripts, expanded SDF, inputs,
physical/oracle contracts, image ID, package versions, loaded-library hashes,
engine logs, process IDs/exits, raw JSONL, clocks and analysis are retained and
hashed by a schema-v1 Manifest/Index. The index is anchored by the versioned
archive hash when published. Do not edit an attempt to repair it; make a new
attempt. A start/build/capture failure still creates an indexed failed attempt.
A deliberately aborted run is reproducible:

```sh
python3 scripts/reference-trial/run.py \
  --output .reference/freefall-aborted --trial-id freefall-aborted \
  --seed 39 --abort-after-steps 250
```

That injection requests 250 engine steps while retaining the original 1,200-step
measurement plan. It exits nonzero, records `aborted`, and cannot yield a valid
comparison. This is a bounded early-stop test, not a claim about crash recovery.

`generate.py PROFILE OUTPUT` is the narrow deterministic asset-expansion boundary.
`run.py --output NEW --trial-id ID --seed UINT32` owns a single isolated reference
attempt; `check.py TRIAL [--oracle ORACLE]` consumes sealed evidence. The observer
is a separate upstream system: its SDF parameters select the monitored model and
output paths, and it reads the `body` link and its collision without using a
candidate adapter. Future fixture tickets can extend this small seam with their
own versioned assets and independent checker; this CLI currently accepts only
the freefall measurement contract.

The retained expanded `fixtures/reference/freefall/world.sdf` is generated from
`profile.json`. `oracle.json` separately specifies initial conditions and the
continuous Newtonian equations. The checker parses the actual SDF, verifies
physical inputs and effective engine settings, requires every numbered 1 ms
sample, checks units/frame identity, and compares pre-contact observations
without fitting initial conditions or shifting time. Contact observations remain
at the producer's 1,000 Hz rate; no 50 Hz ROS output is claimed. There is no
settling window before a freefall transient. The measured interval is
0.001–1.200 simulation seconds, with independent reference steady-clock
nanoseconds retained for pacing diagnostics. Host elapsed wall time includes
compilation and is never presented as simulation duration or performance.

`engine-contract.json` records supported solver/material fields, directly read
DART contact constants, pinned upstream sources/hashes, and limitations. In
particular, DART represents an SDF plane using a much larger box; the oracle
checks its central top surface only. The primary solver is Dantzig; DART's
secondary PGS behavior remains package-pinned. Signed contact force/normal
assignment, torque and solver impulse are unavailable; raw force/normal, depth,
contact position and collision identity are preserved without invented values.

Run the public-boundary checks with a new retained engine attempt, or reuse a
known original:

```sh
python3 scripts/reference-trial/test_cli.py -v
ROSM_REFERENCE_TRIAL=.reference/freefall-001 \
  python3 scripts/reference-trial/test_cli.py -v
```

Negative tests isolate copied evidence: hash changes, missing samples even after
resealing, inconsistent units even after resealing, a wrong analytic gravity,
overwrite attempts, and unavailable container launchers must fail. Repeated
fixed-seed real captures demonstrate deterministic repeatability; they are not
independent noise draws, a calibration pilot, or a G4 pass.
