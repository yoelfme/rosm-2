# Independent freefall capture — issue 39

The reference runner captured the accepted independent 0.4 m, 1 kg cube at
center z=2 m using upstream Harmonic 8.15.0 / gz-physics 7.8.0 / DART 6.13.2 in
the pinned Ubuntu 24.04.5 ARM64 image. Two final fixed-seed trials have identical
physical observation rows after excluding wall timestamps. This establishes
bounded construction, capture, analytic-comparison and repeatability behavior.
**G4 remains blocked.** No native candidate was compared and no numerical
fidelity tolerance, calibration approval, reviewer or owner acceptance exists.

Implementation revision: `0937bc15a6b25e7e3bd30c096fab70c0f0d77af9`. The final
captures record that clean source revision, copied analyzer/source hashes, and
all effective dependency identities. Later commits add this immutable evidence
and integrate completed sibling work without changing the reference code.

The [runner instructions](../../../scripts/reference-trial/README.md) describe
the public capture/checker seam and exact commands. The
[profile](../../../fixtures/reference/freefall/profile.json),
[expanded SDF](../../../fixtures/reference/freefall/world.sdf),
[independent oracle](../../../fixtures/reference/freefall/oracle.json), and
[engine contract](../../../fixtures/reference/freefall/engine-contract.json)
freeze geometry, mass/inertia, gravity, seed handling, step, Dantzig/Bullet,
contact material, effective DART constants, sampling and conventions.

| Final observation, both fixed-seed trials | Value |
| --- | ---: |
| Seed | 39 |
| Physics step / recorded pose and contact cadence | 1 ms / 1,000 Hz |
| Measurement simulation window / settling | 0.001–1.200 s / 0 s |
| Total / pre-contact samples | 1,200 / 606 |
| Analytic first geometric contact | 0.6060915267313264 s |
| First observed contact | 0.607 s |
| Maximum absolute pre-contact z deviation | 0.0029693999999942655 m |
| RMS pre-contact z deviation | 0.0017165055058623285 m |
| Maximum absolute pre-contact vertical velocity deviation | 3.552713678800501e-14 m/s |
| Last observed center z | 0.19816808239001424 m |
| Maximum reported contact depth | 0.0024257898330688477 m |

These are descriptive measurements, not accepted error margins. The oracle
integrates constant gravity independently (`z=2−4.9t²`, `vz=−9.8t`) before the
first observed contact and analytic geometric-contact time. It uses absolute
simulation time, no fitted delay, initial conditions or engine integration
correction. A 1.2-second transient is not a 60-second reference calibration pilot.
The 0.001–1.2 s observation window and host wall duration are separate fields;
host duration includes compilation. Linux `steady_clock` and host Python
`monotonic` timestamps are not compared across machines/domains.

The [2.3 MB archive](attempts.tar.gz) contains the original eight bundles,
aggregate schema-v1 index, complete raw JSONL, binaries/source snapshots, engine
logs, commands, processes/exits, package locks, loaded-library hashes, environment
and copied pinned upstream source files. Its exact SHA-256 is in
[archive-index.json](archive-index.json). [summary.json](summary.json) preserves
the original comparisons and typed per-trial evaluations.

| Retained attempt | Original outcome and reason |
| --- | --- |
| `issue39-attempt-001` | Failed compile: incorrect `WorldPose.hh` include; log retained. |
| `issue39-attempt-002` | Invalid comparison: loaded-library filename guard was too narrow. Engine also warned that FCL ignored the requested max-contact setting; final profile selects Bullet. |
| `issue39-attempt-003` | Initial complete descriptive capture; preceded the additional direct DART contact-constant readback. |
| `issue39-attempt-004` | Complete descriptive capture with effective contact-constant readback. |
| `issue39-abort-001` | Deliberate 250-step early stop against the unchanged 1,200-step plan; invalid comparison. |
| `issue39-final-001`, `issue39-final-002` | Complete captures from the committed clean implementation; exact repeatability excluding wall timestamps. |
| `issue39-final-aborted` | Committed implementation retained the deliberate 250-step early stop and rejected comparison. |

Earlier exploratory successes retain their original analyzer snapshots and
qualifications. They are not silently upgraded to the final contract. Failed
and aborted attempts remain in the aggregate; none are excluded to improve a
numerical result.

Four red/green cycles are retained in `tdd-red-*.log` and `tdd-green-*.log`: absent
public runner → real capture; integrity-bypass option → rejection; absent DART
constant readback → observed/frozen constants; unavailable launcher losing its
index → retained failed evidence. [cli-checks.log](cli-checks.log) records six
passing public-boundary tests, including resealed missing samples, resealed unit
mismatch, deliberate wrong oracle gravity, hash changes, overwrite rejection,
and unavailable launcher retention. Synthetic negative tests operate on copied
evidence and preserve originals. [archive-audit.json](archive-audit.json) records
276 matching extracted file hashes, valid typed aggregate integrity, both valid
final descriptive comparisons, and the rejected aborted comparison.

Reproduce the actual final captures with new directories:

```sh
python3 scripts/reference-trial/run.py --output .reference/reproduce-39-a \
  --trial-id reproduce-39-a --seed 39
python3 scripts/reference-trial/run.py --output .reference/reproduce-39-b \
  --trial-id reproduce-39-b --seed 39
python3 scripts/reference-trial/run.py --output .reference/reproduce-39-abort \
  --trial-id reproduce-39-abort --seed 39 --abort-after-steps 250
python3 scripts/reference-trial/check.py .reference/reproduce-39-a
ROSM_REFERENCE_TRIAL=.reference/reproduce-39-a \
  python3 scripts/reference-trial/test_cli.py -v
```

Audit the immutable originals independently:

```sh
python3 -m tarfile -e docs/validation/reference-trial-2026-10-15/attempts.tar.gz \
  .reference/extracted-39
python3 scripts/reference-trial/check.py .reference/extracted-39/issue39-final-001
cargo run --locked --bin rosm-supervisor -- evaluate .reference/extracted-39/index.json
```

The last command intentionally exits nonzero: `integrity` is `valid` and
`gate_result` is `blocked`. The archive's `archive-files.json` maps every evidence
file to its SHA-256; recompute those after extracting. The archive hash anchors
the index itself. The runner and all Docker attempts use the exact image ID
`sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3`,
task-specific names/labels and `--network none`; the image is a prerequisite,
not bundled or rebuilt by this ticket.

Unassessed conditions remain explicit: the full S2 mechanism and common scene,
W/J/P variants, candidate comparison, 60-second/multiple-seed calibration,
engineering limits and margin approval, rendering, ROS clock/TF/contact
conversion, separate-host LAN, and native Mac performance. The nominal 20 m
plane has the pinned DART backend's larger physical extent; only its central
surface is checked. Raw contact forces/normals cannot establish signed
per-collision wrenches; torque and solver impulse are unavailable. The initial
Dantzig solver is observed, while its secondary PGS fallback remains pinned by
the DART dependency and has not been separately triggered/qualified.
