# Disposable physics observer

This plugin is calibration instrumentation for the pinned Linux reference, not
native product code or a performance benchmark. It is compiled against Gazebo
Sim **8.15.0** in the reference image
`sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3`.
It does not modify model assets, commands, dynamics, noise, or sensor rates.

## Build and load

The source directory is mounted read-only at `/observer`; an ignored writable
build directory is mounted at `/observer-build`.

```sh
source /opt/ros/jazzy/setup.bash
cmake -S /observer -B /observer-build -DCMAKE_BUILD_TYPE=Release
cmake --build /observer-build -j 2
```

Add to the generated world, preserving all original plugins:

```xml
<plugin filename="/observer-build/libcalibration-observer.so"
        name="rosm2::CalibrationObserver">
  <output_path>/trial/truth.jsonl.gz</output_path>
  <status_path>/trial/truth-status.json</status_path>
  <model_name>turtlebot3_burger</model_name>
  <imu_link_name>imu_link</imu_link_name>
  <sample_period_ns>1000000</sample_period_ns>
  <record_contacts>true</record_contacts>
  <full_rate_after_ns>30000000000</full_rate_after_ns>
</plugin>
```

`output_path` is required and always contains gzip, irrespective of its suffix.
The output directory must already exist. `status_path` is optional. The plugin
requests priority **100** itself; do not override it. DiffDrive runs at default
priority zero. PreUpdate snapshots `JointVelocityCmd` after DiffDrive writes it
and before Physics consumes and clears it in Update. PostUpdate records physical
results for the same simulation step.

`sample_period_ns` defaults to 1,000,000 ns (every physics step). It must be a
positive multiple of physics `dt`. For stationary/geometry conditions the runner
may explicitly select 5,000,000 ns: the first unpaused step is retained, followed
by exact multiples of 5 ms. This matches the pinned IMU timestamp grid (the first
1 ms sample, then 5 ms multiples). It does **not** lower simulation or sensor
rates. Motion/contact cases keep every 1 ms step. `record_contacts=false` omits
observer contact components and contact serialization, returning `contacts:null`
with an explicit reason; it does not disable physics contact handling. Both
choices are recorded in each emitted row and must appear in the trial manifest.

`full_rate_after_ns` defaults to zero (no separate warmup log policy). When the
runner explicitly chooses 30,000,000,000 ns, observations before 30 simulation
seconds retain the first 1 ms record and then the 5 ms grid; contacts are omitted
with an explicit warmup reason. At and after 30 seconds, the requested per-case
cadence and contact recording apply. Physics, all sensors, commands, observation
frames, and contact-report freshness continue unchanged throughout warmup.
`recording_phase`, `full_rate_after_ns`, `requested_sample_period_ns`, and
`configured_record_contacts` describe this policy; `sample_period_ns` and
`record_contacts` describe the **actual current record**. The transition from
29.995 to 30.000 seconds is deliberately a 5 ms gap; subsequent motion/contact
records occur every 1 ms. Analysis windows must start after the declared boundary.

Use a fresh server for each trial. Stop it cleanly (SIGINT, wait for exit) so the
gzip footer is written; truncated gzip or unexpected record gaps invalidate
the capture. Output is streamed with zlib level 6, with a sync flush every 100
steps. The atomic status file updates every 100 steps and contains `sim_ns`,
`iteration`, and the `base_link` body record. It is a progress/control aid, not
the authoritative trace. Its cadence is independent of `sample_period_ns`.
Use a container-local status path when Docker shared-filesystem rename visibility
is unreliable. Paused steps do not generate records or refresh status.

## JSONL schema version 1

Every emitted record has integer `sim_ns`, `dt_ns`, and `iteration`, plus `paused`,
`sample_period_ns`, and `record_contacts`. `dt_ns` always describes the physics
step, not the gap between deliberately sampled observations.
Vectors are `[x,y,z]`; poses contain `position_m` and `quaternion_wxyz`.
Unavailable values are JSON null. IEEE non-finite values are the explicit strings
`NaN`, `Infinity`, or `-Infinity`, never nonstandard JSON numeric literals.

- `model`: entity, name, pose derived from the fresh canonical-link observation
  and its model-relative transform; `pose_source` identifies the method or a
  fallback to the potentially cached ECM hierarchy.
- `links.base_link`: full body record. Other physical links remain observed for
  contact calculations, but their redundant body records are not serialized.
- `imu`: full body record for the **measurement sensor entity** `tb3_imu` under
  `imu_link`, including its actual SDF offset.
- `lidar`: entity, name, pose and pose source for measurement entity
  `hls_lfcd_lds` under `base_scan`. Its redundant velocity/acceleration fields
  are not serialized. `body_output_profile=base_imu_full_lidar_pose` declares
  this lossless selection of the observations needed by the analysis.
- Body: entity, name, pose, pose source, linear/angular velocity and acceleration
  in both world coordinates and body coordinates. Units are explicit in keys:
  `linear_velocity_world_m_s`, `angular_velocity_body_rad_s`, etc. Body-coordinate
  vectors are the world vectors rotated by the inverse measured orientation;
  linear acceleration is kinematic acceleration, **not gravity-subtracted
  accelerometer specific force**. `gravity_world_m_s2` is separately recorded.
  Missing component names appear in `missing_components`. `measurement_entity`
  identifies the source entity; for links this is a nonphysical observation
  frame with exactly the same origin and orientation as the link.
- `joints`: `wheel_left_joint` and `wheel_right_joint`, each with joint position
  in radians, measured velocity and PreUpdate command in rad/s, and command phase.
  Actual motor effort `force_nm` is null with an explicit reason: Physics 8.15.0
  does not populate `JointForce`. Empty position/velocity arrays must fail the
  measurement audit; they are not equivalent to zero.
- `contacts`: unordered collision pairs involving at least one robot collision,
  deduplicated by entity IDs; collision entries include scoped name and parent
  link entity/name. Points contain measured position, raw world normal, penetration
  depth, raw world force when present, and per-body point velocity computed as
  `linear_velocity + angular_velocity × (point - link_origin)` from synchronized
  link state. Relative tangential speed removes the normal projection from the
  point-velocity difference. It is actual contact slip speed, not an odometry
  discrepancy or wheel-speed proxy.

## Contact limitations and observation changes

The plugin enables world pose/velocity/acceleration reporting components on links
and sensors, and position/velocity reporting on the wheel joints. It creates
`ContactSensorData` only when `record_contacts=true`, on robot collisions where
it is absent. At each PreUpdate
it clears only those **owned reporting components**; Physics then repopulates
them from its existing solver contacts in Update. This is necessary because the
pinned `contactsEql` comparator ignores depth and accepts other differences below
1e-6. Clearing reporting data does not clear or change solver contacts. Both
`monitored_robot_collisions` and `freshly_requested_collisions` must be equal and
positive in these isolated worlds. Existing contact components would retain the
upstream caching behavior and require a separate capture audit.

**Link reporting also has a cache.** `Physics::ChangedLinks` may omit a link
when its pose changes less than the backend/reporting threshold; link velocity
and acceleration report components can then retain earlier values even when
acceleration changes. The first short pilot demonstrated a 0.072 m/s² stale
base acceleration difference at 2 ms while the zero-offset IMU sensor already
had current physics values. Those original link components are unsuitable as
unqualified per-step ground truth.

The observer therefore creates an identity-offset observation entity under each
physical link, carrying only `Name`, `Pose`, `ParentEntity`, and report components.
These entities have no link, joint, collision, geometry, or sensor definition and
cannot alter dynamics or sensor rates. The pinned `Physics::UpdateSim` reads
`LinkFrameDataAtOffset` for non-link child entities on **every** step. Fresh base
kinematics, canonical model pose, status data, and contact-point velocities use
these observation frames. The actual IMU/lidar sensor entities already follow
that path. The pilot must verify equality of base and zero-offset IMU truth,
including the startup steps where the cached-link bug occurred.

Pinned DART returns contact position, normal, force, and penetration depth.
Gazebo Physics duplicates each contact under both collision lookup directions
without changing the raw normal/force sign. The contact message no longer retains
the original physics pair ordering. Consequently:

- Raw vectors are preserved exactly; **signed force assignment to the reported
  collision1 is unavailable**, recorded as null with reason. Force magnitude is
  meaningful; do not silently assign its sign to the robot.
- World normal sign is similarly ambiguous. Tangential speed magnitude is
  invariant to that sign and can be calculated when both body velocities exist.
- Contact torque is not populated by the pinned Physics system; solver impulse
  is not part of `ContactSensorData`. Both remain null. A separately calculated
  force integral must be identified as an estimate, not an observed impulse.
- An empty contact array means no reported robot contacts, not universal proof
  that an arbitrary engine supports contacts. This observer is scoped to the
  pinned DART engine; a live pilot must demonstrate ground and obstacle contacts.

## Required runtime checks before calibration

Compilation alone does not establish measurement correctness. The live pilot
must verify the declared record cadence (1 ms by default; first 1 ms then 5 ms
multiples for explicitly sampled cases); nonempty wheel position/velocity arrays;
nonzero wheel commands during commanded motion; exact sensor poses against the
corrected frame profile; finite physical velocity/acceleration; fresh contact
counts; observed ground and obstacle points with force/depth; and successful gzip
completion. Compare IMU samples by their **simulation timestamp** to physics truth,
never by ROS callback arrival time. A startup or phase-offset discrepancy must
be investigated, not absorbed into a fidelity margin.

## Pinned primary sources

- [Gazebo System phases, priorities, and simulation-time semantics](https://github.com/gazebosim/gz-sim/blob/gz-sim8_8.15.0/include/gz/sim/System.hh).
- [Physics reporting, command reset, contact caching and message construction](https://github.com/gazebosim/gz-sim/blob/gz-sim8_8.15.0/src/systems/physics/Physics.cc),
  particularly `UpdateSim`, `UpdateCollisions`, and `contactsEql`.
- [DART backend contact conversion](https://github.com/gazebosim/gz-physics/blob/gz-physics7_7.8.0/dartsim/src/SimulationFeatures.cc),
  `GetContactsFromLastStep` and `convertContact`.
- [DART 6.13.2 contact coordinate semantics](https://github.com/dartsim/dart/blob/v6.13.2/dart/collision/Contact.hpp).

Context7 resolved `/gazebosim/docs` and supplied the general system architecture
and Harmonic plugin context. The exact behavior above was checked against pinned
source plus the installed headers and libraries in the reference image.

## Reference-only wall pacing

The pinned [SimulationRunner constructor and loop](https://github.com/gazebosim/gz-sim/blob/gz-sim8_8.15.0/src/SimulationRunner.cc)
read `max_step_size` into the simulation step and `real_time_factor` into a
separate target wall period. With a 0.001 s step, factor 5 requests a 200 µs
wall period. An initial SDF factor below 1e-9, including zero, selects no wall
delay. The loop sleeps/spins between steps; every unpaused iteration still
advances simulation time by exactly the configured step. An overloaded process
misses the target speed rather than increasing the simulation timestep.

`Physics::Update` passes that simulation `dt` into the physics step. The pinned
[DART backend](https://github.com/gazebosim/gz-physics/blob/gz-physics7_7.8.0/dartsim/src/SimulationFeatures.cc)
sets its timestep from that value and performs `world->step()`. Changing only
the requested wall pacing therefore preserves the solver timestep and physics
configuration. The installed SDF 14.9.0 schema still declares
`real_time_update_rate`, but this pinned runner/physics path does not read it;
leave it unchanged. A [ServerConfig update-period override](https://github.com/gazebosim/gz-sim/blob/gz-sim8_8.15.0/src/Server.cc)
can supersede the SDF period and must not be silently supplied. Loading a world
with factor zero differs from the runtime `PhysicsCmd` path: that path accepts
a replacement factor only when it is greater than zero.

The pinned [IMU system](https://github.com/gazebosim/gz-sim/blob/gz-sim8_8.15.0/src/systems/imu/Imu.cc)
passes simulation time into sensor updates. [Sensor scheduling](https://github.com/gazebosim/gz-sensors/blob/gz-sensors8_8.2.2/src/Sensor.cc)
and [IMU noise integration](https://github.com/gazebosim/gz-sensors/blob/gz-sensors8_8.2.2/src/ImuSensor.cc)
use these simulation timestamps; the [rendering-sensor system](https://github.com/gazebosim/gz-sim/blob/gz-sim8_8.15.0/src/systems/sensors/Sensors.cc)
also schedules from simulation time and waits for scene/render updates. This
preserves intended sensor cadence and noise laws, **not a promise of identical
captured traces**. Faster wall pacing can affect subscriber startup, asynchronous
noise-draw ordering, transport/collector backlog, and the physical steps at which
commands arrive.

An accelerated capture therefore needs a comparison pilot against 1x: unchanged
1 ms physics steps, complete expected sensor timestamps and record grids, actual
wheel-command transition timestamps, valid finished gzip streams, and physical
and noise-residual summaries consistent with the same workload. A bounded factor
5 is a candidate calibration setting, not an already validated guarantee. These
reference runs provide no native macOS/GPUI performance evidence.
