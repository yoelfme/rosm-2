# J1/J2 reference construction — 2026-10-16

[Issue #41](https://github.com/yoelfme/rosm-2/issues/41) constructs both accepted jointed mechanisms in pinned upstream Harmonic 8.15.0 / gz-physics 7.8.0 / DART 6.13.2. Each variant completes the alternating command, stop, limit, passive pendulum and separate freefall/contact cases. Independent checks cover analytic mass/inertia, accepted axes/limits/materials, effort-only native PID commands, rigid frame composition, complete native sample cadence and published joint-state consistency. **This is reference construction evidence; G4, calibrated native equivalence and native performance remain blocked.**

## Frozen construction and actuation

J1 has 0.40/0.30 m links of 1.0/0.5 kg and a 0.5 kg slider. J2 changes the second link to 0.45 m and slider to 1.0 kg. Both use 0.05×0.05 m link cross-sections, +Y revolute axes, +X initial serial construction and a slider along the second-link +X axis. The declared slider collider is 0.10×0.05×0.05 m. The fixed base is a 0.10 m cube of 5 kg at world (2,4,1.5) m; world attachment is a native fixed joint. Geometry, full diagonal inertia, zero off-diagonals, limits, damping, Coulomb friction, spring settings, collision shapes/materials and nonoverlapping regions are serialized and hashed.

The real native `JointController` uses `use_force_commands=true`, with revolute P/I/D 20/5/0 and integral/output bounds ±2/±5 N·m; slider P/I/D 200/20/0 with integral/output bounds ±5/±10 N. Offset and initial velocity are zero. Commands alternate ±0.5 rad/s and ±0.05 m/s every 5 seconds. Publication begins at simulation 1 ms and repeats every 20 ms. The observer captures native `JointForceCmd` before Physics consumes it and confirms `JointVelocityCmd` is absent. Caps constrain actuator commands, not gravity, contact or constraint reaction forces. Gains were frozen before calibration; finite tracking/hold errors are retained.

The `motion` construction smoke is 20 seconds (four complete command segments). Separate `stop` and `limits` cases each last 10 seconds. Stop sends zero velocity after 5 seconds, which is velocity hold, not a position lock. The limit probe starts at [-1.56,-1.56,0.001] and first commands negative velocities, explicitly separate from the accepted +X initial main mechanism. These durations are construction checks and do not replace the later 60-second replicated calibration pilot.

The passive 8-second analytic probe has **only the variant's second-link rectangular box**, mass 0.5 kg, a fixed parent and +Y hinge. Its zero angle hangs vertically downward; a one-shot native position reset sets +0.3 rad before stepping. No JointController or force/velocity command component exists. The separate [initial-state audit](initial-state-audit.json) confirms exact 0.3 rad in every paused native joint message before stepping, and exact main/limit initial positions in their own cases. Its period/damping analysis describes this isolated passive probe, not the full serial mechanism. The full mechanisms retain their +X initial geometry and separate command/stop/limit observations.

The independent 0.4 m, 1 kg freefall cube begins at rest with center (3,-5,2) m. Every world contains it, and each variant also has a separate 1.2-second cube-only freefall/contact capture. Longer motion/stop captures retain its post-contact recovery and rest behavior. All worlds keep the common 20 boxes, 20×20 requested ground, 1 ms step and gravity (0,0,-9.8). The pinned DART plane representation extends beyond the requested 20 m edges; only central contact is assessed.

## Evidence and analytic limits

The final ten captures recorded clean source `7431ec40715496bce4d97c26ae97ad32e5e222fc`; their exact source snapshots, generated inputs, observer binary and loaded library hashes remain in every capture. The final independent checker is `4b1c0f9c14832675723a5a5e15ae7d00f0ac9470`; its revision is also in [analysis-provenance.json](analysis-provenance.json). [source-audit.json](source-audit.json) compares original captured sources and assets with that analysis revision; older exploratory probes retain their original dirty base state and earlier analysis source. They are not relabeled as clean final runs.

| Final capture | Seed | Simulation seconds | Truth rows | Construction |
|---|---:|---:|---:|---|
| `J1-freefall` | 4105 | 1.2 | 1,200 | Verified |
| `J1-limits` | 4103 | 10 | 10,000 | Verified |
| `J1-motion` | 4101 | 20 | 20,000 | Verified |
| `J1-pendulum` | 4104 | 8 | 8,000 | Verified |
| `J1-stop` | 4102 | 10 | 10,000 | Verified |
| `J2-freefall` | 4115 | 1.2 | 1,200 | Verified |
| `J2-limits` | 4113 | 10 | 10,000 | Verified |
| `J2-motion` | 4111 | 20 | 20,000 | Verified |
| `J2-pendulum` | 4114 | 8 | 8,000 | Verified |
| `J2-stop` | 4112 | 10 | 10,000 | Verified |

All final trials retain every 1 ms observation: 98,400 truth rows and 240,000 native effort-command samples across the six actuated cases. No numerical margin is inferred from those samples. Native JointStatePublisher is 50 Hz, clock is 1000 Hz, and nonempty Contact messages reach 1000 Hz despite the nominal contact update_rate of 50. Paused zero-stamp messages are counted separately. Empty contact observations remain present in truth. Exact native contact timestamp coverage is checked against Physics truth, and joint position/velocity values are checked at matching native stamps. The proposed ROS mapping is clock 100 Hz and joint/TF/contact 50 Hz, with all original contact observations retained per output window; this ticket does not qualify a product bridge.

The native joint protobuf does not populate joint type, effort, friction or force. Its default `REVOLUTE` value for a slider is therefore not interpreted as truth. Conversion uses frozen SDF topology/type/dynamics and observed native axis position/velocity; force evidence comes from the direct native component. Independent forward kinematics use fresh Physics reporting frames, avoiding cached model pose. Small arithmetic guards detect inconsistent serialization/frame composition; they are not physics-equivalence margins.

The freefall oracle is separately derived: z(t)=2−4.9t², vz(t)=−9.8t, expected impact at sqrt(3.6/9.8)=0.6060915 s. All final cases first observe contact at 0.607 s; the maximum precontact position residual is 0.0029694 m, with velocity residual below 4×10⁻¹⁴ m/s. This is descriptive continuous-vs-discrete evidence, not an approved tolerance. Raw contact force/normal vectors use world basis, but signed collision-pair assignment, torque and direct solver impulse are unavailable. The report's sum of raw force×dt includes reporting semantics and is not an identified net body impulse.

The passive oracle uses endpoint inertia I=m(L²/3+0.05²/12), gravity torque −mgL sin(q)/2, viscous torque −0.1qdot and Coulomb magnitude 0.05 N·m. It integrates the independently derived piecewise continuous ODE by RK4 at 0.1 ms with static-friction handling, without fitting phase, offset or parameters. Reported residuals also include numerical integration error and differences in DART's discrete constraint/friction treatment; no rigorous integration-error bound or approved fidelity margin is claimed. Analytic small-angle undamped and viscous-only periods are reference quantities, not exact periods of finite-amplitude motion with Coulomb sticking.

J1: 0 zero crossings, final angle 0.026388056 rad, maximum continuous-ODE position residual 0.000850844 rad. Its viscous-only small-angle period is 1.023264631 s. J2: 1 zero crossings, final angle -0.037768145 rad, maximum continuous-ODE position residual 0.000556042 rad. Its viscous-only small-angle period is 1.139859453 s. Neither trial completes a same-direction crossing pair, so measured period is unavailable under the accepted damping/friction. No altered damping, smaller friction or tuned initial displacement is substituted to obtain an oscillation.

Whole-engine process CPU, observer PostUpdate callback thread CPU and native-message collector callback CPU are measured separately. Callback costs include serialization/compression; they are not individual native-plugin CPU attribution. Reference wall time is from the Linux monotonic clock and is distinct from simulation time. No performance comparison to the native Mac or independent LAN peer is made.

## Original exploratory and failed attempts

The archive preserves the deliberately incomplete `attempt-01`: 2,000 of 20,000 requested J1 motion steps, rejected as aborted. It also preserves the complete `J1-motion-probe`, `J1-pendulum-probe` and `J1-freefall-probe`, with original source-state files and binary/input hashes. The initial aborted build's compiler warning and subsequent formatting repair remain visible. No native trial is discarded. The public CLI negative tests use temporary copies with resealed semantic corruption; those test inputs are not represented as real native trials.

Original red/green logs preserve checker repairs for omitted native channels, wrong command timing and inconsistent published joint values. Final tests reject thirteen corruption classes: missing joint stream, wrong ground size, wrong mass, wrong published position, wrong axis, wrong inertia, wrong limit, effort over cap, kinematic override, wrong frame, wrong command segment, missing truth sample and changed artifact hash. A correct capture passes construction while the release gate remains blocked. Python compilation, byte-identical fixture regeneration and diff checks pass.

## Retrieve and reproduce

The complete 665-member archive keeps original gzip bytes without transcoding. It contains all 14 native captures, final replay reports, original failures and red/green logs, analysis source, generated assets and source identity audit. The complete compressed-member and decoded-stream hashes are in [archive-index.json](archive-index.json), with [local read-back audit](archive-audit.json) and [archive metadata](archive.json).

- Asset name: `issue41-mechanism-reference-259f23d4ce8d2124.tar`.
- Size: `99880960` bytes.
- SHA-256: `259f23d4ce8d2124222d1092b440631d3ce69712ba57eeef69799d708e089917`.
- Private unpublished draft release ID `414625283`, logical tag `phase1-development-evidence-20261016`.
- [Private unpublished draft](https://github.com/yoelfme/rosm-2/releases/tag/untagged-4cc52d6d158a73b06270), asset ID `646496296`.
- [Authenticated independent download verification](download-verification.json): provider digest, archive SHA-256, all 665 original members and 91 decoded gzip streams match.

Draft access requires authenticated repository write permission. This development evidence store is not a public release or a release-gate approval. Exact asset API retrieval is the verified path for this unpublished draft:

```sh
mkdir -p /tmp/rosm-mechanism-evidence
gh api -H 'Accept: application/octet-stream' \
  repos/yoelfme/rosm-2/releases/assets/646496296 \
  > /tmp/rosm-mechanism-evidence/issue41-mechanism-reference-259f23d4ce8d2124.tar
shasum -a256 /tmp/rosm-mechanism-evidence/issue41-mechanism-reference-259f23d4ce8d2124.tar
tar -xf /tmp/rosm-mechanism-evidence/issue41-mechanism-reference-259f23d4ce8d2124.tar \
  -C /tmp/rosm-mechanism-evidence
python3 scripts/mechanism-reference/check.py /tmp/rosm-mechanism-evidence/J2-motion
```

To authenticate, download and verify every member without extracting paths, choose a new result path:

```sh
python3 docs/validation/mechanism-reference-2026-10-16/verify-download.py \
  docs/validation/mechanism-reference-2026-10-16/archive.json \
  docs/validation/mechanism-reference-2026-10-16/archive-index.json \
  /tmp/mechanism-download-verification.json
```

The [capture guide](../../../scripts/mechanism-reference/README.md) describes the isolated runner. Execution requires the existing pinned reference image `sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3` from reference issue #39; this archive records its identity and package/library locks but does not distribute the container image itself. For fresh captures, use new output paths and one world at a time:

```sh
python3 scripts/mechanism-reference/generate.py fixtures/reference/mechanism
python3 scripts/mechanism-reference/run.py --output .reference/new-J1-motion --variant J1 --case motion --seed 4101
python3 scripts/mechanism-reference/check.py .reference/new-J1-motion
MECHANISM_REFERENCE_ATTEMPT=.reference/new-J1-motion python3 scripts/mechanism-reference/test_cli.py
```

Seeds are J1 motion/stop/limits/pendulum/freefall 4101–4105 and J2 4111–4115. Run all five cases for each variant as listed in [summary.json](summary.json). Full raw traces, native transport messages, commands/environment, process exits, expanded SDF, packages, source snapshots, loaded binaries and exact compressed/decoded hashes are preserved. All generated primitive assets are project-owned CC0. No candidate fidelity, MoveIt/ros2_control integration, calibration review, engineering-limit approval or release-gate approval is implied.
