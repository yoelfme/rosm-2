# J1/J2 upstream reference construction

This scoped runner uses the already pinned Linux Harmonic/DART reference image.
It creates a network-disabled, task-labeled container with a read-only source
snapshot and a new output directory. It never invokes the ROSM-2 candidate.

```sh
python3 scripts/mechanism-reference/generate.py fixtures/reference/mechanism
python3 scripts/mechanism-reference/run.py --output .reference/mechanism/J1-motion --variant J1 --case motion --seed 4101
python3 scripts/mechanism-reference/check.py .reference/mechanism/J1-motion
MECHANISM_REFERENCE_ATTEMPT=.reference/mechanism/J1-motion python3 scripts/mechanism-reference/test_cli.py
```

Repeat the run for J2 and cases `stop`, `limits`, `pendulum`, and `freefall`.
Every output must be a new directory. `--abort-after-steps 2000` retains an
incomplete motion attempt; the checker must reject it. The checker checks raw
artifact integrity, exact construction, effort-only commands, frame composition,
complete native cadence and transport/truth consistency. It reports numerical
motion differences descriptively, with the release gate always blocked.

Motion is a 20-second construction smoke with four 5-second command segments.
Stop and limits are separate 10-second probes. The passive 8-second probe uses
only the variant's second-link box, a fixed parent, a +Y hinge with zero angle
hanging downward, and initial displacement 0.3 rad. It has no controller. Its
period/damping analysis does not describe the full serial mechanism. Separate
1.2-second freefall captures include contact onset; longer mechanism runs also
retain the independent cube's resting behavior. These are not the later
60-second, replicated reference calibration or performance workloads.

Native JointStatePublisher is 50 Hz; clock and nonempty contact observations are
1 kHz. Declared ROS output mappings are in the profiles. Native protobuf defaults
for joint type, effort, friction and force are not authoritative; mapping uses
frozen SDF metadata and observed axis position/velocity. Effort evidence is the
native JointForceCmd component before Physics, with JointVelocityCmd absent.
Native transports, fresh physics frames, process/callback CPU costs, source
snapshots, expanded assets, versions, loaded-library hashes and failures are
retained. The contact force integral is an unsigned/duplicated reporting sum,
not a direct solver impulse or identified net body impulse.

The generator selects and freezes native PID gains and declared materials before
calibration. The independent checker derives rigid transforms and analytic
inertias without calling the generator. Its continuous freefall and Coulomb plus
viscous pendulum ODE have no fitted offset or calibrated acceptance margin.
A pendulum may stick before a full oscillation, making measured period unavailable.
