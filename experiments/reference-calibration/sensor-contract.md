# Sensor semantics for reference calibration

Source audit for [Measure reference variability for first-lab fidelity margins](https://github.com/yoelfme/rosm-2/issues/17), 2026-10-15. This report defines expected quantities and limits for the calibration analysis. It does not select release margins or claim that unmeasured edge cases passed.

## Evidence and pins

The observed reference uses `gz-sensors 8.2.2`, `gz-rendering 8.2.3`, and `gz-sim 8.15.0`, as recorded in the [vendor manifest](../../docs/validation/reference-2026-10-15/provenance/vendor-versions.json). The corresponding upstream tags resolve to these commits:

| Library | Commit |
| --- | --- |
| `gz-sensors8_8.2.2` | `9348f9fe8a11b9d50381819f51e17e136aedab8a` |
| `gz-rendering8_8.2.3` | `f1249da6e07f0d6b7adaba28109fa7af727fd322` |
| `gz-sim8_8.15.0` | `446a44335a45b704b4d36dabcc5508ee34eeb3d8` |

These are version-matched source findings; package provenance and live measurements remain separate evidence. The Burger [source SDF](https://github.com/ROBOTIS-GIT/turtlebot3_simulations/blob/45633014a14e8f438495b532a723e4ad45cbbd31/turtlebot3_gazebo/models/turtlebot3_burger/model.sdf) has SHA-256 `1f0d0ecda42cf5481de780c42e6aef15054951eb23c736714df1306e789ed771`, matching the original asset manifest. No simulator assets were changed for this audit. Context7 resolved `/gazebosim/docs` but returned no matching implementation detail, so the audit uses the pinned primary sources directly.

The accepted [measurement-frame profile](../../docs/validation/sensor-frames-2026-10-15/README.md) has IMU origin `(0,0,0)` and lidar origin `(-0.032,0,0.171)` relative to the physical `base_link`, with identity local rotations. Use actual simulator poses, not wheel odometry, to construct ground truth. The corrected ROS sensor-local transforms do not establish complete world/odometry alignment.

## Lidar values and ordering

The GPU sensor installs near/far limits and disables renderer clamping, renders, applies CPU noise, then publishes. [GPU sensor setup and update](https://github.com/gazebosim/gz-sensors/blob/9348f9fe8a11b9d50381819f51e17e136aedab8a/src/GpuLidarSensor.cc#L198-L205), [update ordering](https://github.com/gazebosim/gz-sensors/blob/9348f9fe8a11b9d50381819f51e17e136aedab8a/src/GpuLidarSensor.cc#L277-L282).

The Ogre2 first-pass shader converts depth to radial distance. For a rendered distance `d`, `d > far` becomes `+Infinity`, `d < near` becomes `-Infinity`, and equality remains finite. Its infinity constants come from `SetClamp(false)`. [GLSL classification](https://github.com/gazebosim/gz-rendering/blob/f1249da6e07f0d6b7adaba28109fa7af727fd322/ogre2/src/media/materials/programs/GLSL/gpu_rays_1st_pass_fs.glsl#L79-L135), [infinity configuration](https://github.com/gazebosim/gz-rendering/blob/f1249da6e07f0d6b7adaba28109fa7af727fd322/include/gz/rendering/base/BaseGpuRays.hh#L235-L248).

**A physical object inside the near limit is not guaranteed to produce `-Infinity`.** Ogre2 also performs spherical near clipping before the pixel shader. Clipped geometry can expose a farther surface or empty space. The exact outcome depends on rendered geometry and direction; verify it experimentally. This caveat is especially relevant to targets inside the robot footprint. [Spherical clipping](https://github.com/gazebosim/gz-rendering/blob/f1249da6e07f0d6b7adaba28109fa7af727fd322/ogre2/src/Ogre2GpuRays.cc#L1254-L1267).

After rendering, CPU Gaussian noise is added. The sensor clamps finite outputs to the limits, preserves either infinity, and replaces NaN with finite `range_max`. Publication applies the same conversion again. Thus noise alone does not turn a finite ordinary range into infinity, and raw renderer NaN is not an expected published NaN. [Noise and clamp](https://github.com/gazebosim/gz-sensors/blob/9348f9fe8a11b9d50381819f51e17e136aedab8a/src/Lidar.cc#L223-L238), [publication](https://github.com/gazebosim/gz-sensors/blob/9348f9fe8a11b9d50381819f51e17e136aedab8a/src/Lidar.cc#L285-L295), [conversion](https://github.com/gazebosim/gz-sensors/blob/9348f9fe8a11b9d50381819f51e17e136aedab8a/src/Lidar.cc#L517-L525).

| Published class | Interpretation for analysis |
| --- | --- |
| Finite interior | Range residual can be compared with analytic geometry, subject to renderer discretization. |
| Finite minimum / maximum | May be a clipped noisy return; maximum may also conceal an upstream NaN. Do not classify as no-return. |
| `+Infinity` | Preserve as a separate no-return / beyond-far class. Do not replace with `3.5` before statistics. |
| `-Infinity` | Preserve as a separate below-near class. Physical target placement alone does not establish that this class must occur. |
| NaN | Preserve and count; investigate, because the inspected publishing path converts renderer NaN to finite maximum. |

The source configures 360 horizontal samples, resolution 1, angles `0..6.28`, limits `0.12..3.5 m`, Gaussian mean zero / standard deviation `0.01 m`, and rate `5 Hz`. For ideal sampling, `theta_i = i * 6.28 / 359`, `i=0..359`; this is not exactly one-degree spacing or a duplicated `2*pi` endpoint. Ogre2 builds a cubemap sampling texture with these angles. Rasterization and finite texture resolution make the resulting range an approximation to analytic ray intersection, especially at edges, corners and grazing incidence. [Sampling texture](https://github.com/gazebosim/gz-rendering/blob/f1249da6e07f0d6b7adaba28109fa7af727fd322/ogre2/src/Ogre2GpuRays.cc#L815-L913), [first-pass texture sizing](https://github.com/gazebosim/gz-rendering/blob/f1249da6e07f0d6b7adaba28109fa7af727fd322/ogre2/src/Ogre2GpuRays.cc#L738-L780).

The SDF's range resolution is `0.015 m`. The inspected GPU path does not quantize outputs to this increment: noise precision is a separate setting, and the captured ranges are continuous float values. Preserve the declaration, but do not use `0.015 m` as either an observed quantization step or a release tolerance.

## Practical lidar truth calculation

For each sensor timestamp, obtain the actual sensor world pose `(p_WS, R_WS)`. For the single horizontal layer, construct `u_S = (cos(theta_i), sin(theta_i), 0)` and `u_W = R_WS u_S`. Use the full rotation, including pitch and roll. The ray is `p_WS + t*u_W`, `t >= 0`.

For a box with world center `c`, orientation `R_WB`, and half sizes `h`, transform into box coordinates: `o = R_WB^T(p_WS-c)`, `v = R_WB^T u_W`. Intersect the three slabs `-h_j <= o_j+t*v_j <= h_j`. Nonzero components yield entry/exit parameters from `(-h_j-o_j)/v_j` and `(h_j-o_j)/v_j`; combine with maximum entry and minimum exit. A parallel component outside its slab means no hit. Choose the closest nonnegative visible intersection across all visuals. Flag inside-target cases separately; do not hide them with absolute values.

For the course corridor, inner wall faces are `x=-1`, `x=5`, `y=-1.5`, `y=1.5`, spanning `z=0..0.5`. Compute each positive face-intersection parameter and retain only intersections within that wall's finite extents. A level robot at model origin has lidar `x=-0.032`; its forward wall is approximately `5.032 m` away (beyond the far limit), its rear wall approximately `0.968 m`, and lateral walls approximately `1.5 m`. Use actual `theta_i` and measured poses rather than selecting rounded 90/180/270-degree rays. [Recorded corridor geometry](../../docs/validation/sensor-frames-2026-10-15/motion/trials/corridor-motion-101/effective.sdf).

In the obstacles world, the front box center is `(1.5,0,0.25)`, size `(0.5,0.5,0.5)`. An ideal level origin pose gives ray-zero front-face distance `1.25-(-0.032)=1.282 m`. The other box centers are `(-1.5,1.2,0.25)`, `(1,2,0.25)`, and `(2.5,-1.5,0.25)`, with the same dimensions. Settling and motion alter these expectations. [Recorded obstacle geometry](../../docs/validation/sensor-frames-2026-10-15/motion/trials/obstacles-motion-101/effective.sdf).

These formulas model geometry, not the exact rasterizer. Use visual geometry for lidar and collision geometry for contact; their agreement must be checked rather than assumed. The course boxes have matching box visuals/collisions. Robot meshes, ground interception under pitch, occlusion and near clipping require their own handling.

For a rendered finite range `mu` with independent noise `X ~ N(mu,sigma²)`, the source predicts `Y=clip(X,a,b)` for `a=0.12`, `b=3.5`, `sigma=0.01`. This gives point masses `P(Y=a)=Phi((a-mu)/sigma)` and `P(Y=b)=1-Phi((b-mu)/sigma)`. Its mean is:

```text
alpha = (a-mu)/sigma; beta = (b-mu)/sigma
E[Y] = a*Phi(alpha)
     + mu*(Phi(beta)-Phi(alpha))
     + sigma*(phi(alpha)-phi(beta))
     + b*(1-Phi(beta))
```

Here `Phi` and `phi` are the standard normal distribution and density. This is an analytic consequence of clipping, not a fitted acceptance rule. Apply it only to finite renderer returns; do not extend it through infinity classes or substitute an exact geometric ray for a measured renderer mean without accounting for raster error. Interior, threshold and occlusion strata must remain separate.

## IMU truth, noise and covariance

Let `R_WS` map vectors from the actual IMU frame to world, `g_W=(0,0,-9.8) m/s²`, `a_W,S` be the actual acceleration at the sensor origin, and `omega_W` the world angular velocity. Expected noise-free measurements are:

```text
specific_force_S = transpose(R_WS) * (a_W,S - g_W)
angular_velocity_S = transpose(R_WS) * omega_W
orientation = inverse(q_WS_initial) * q_WS
```

The acceleration gravity subtraction occurs before per-axis noise. Level stationary acceleration is consequently `(0,0,+9.8)`, while a tilted stationary robot has gravity projected into all axes. The plugin supplies acceleration and angular velocity at the sensor frame, and sets the initial orientation reference unless an explicit orientation-reference configuration overrides it. [IMU measurement generation](https://github.com/gazebosim/gz-sensors/blob/9348f9fe8a11b9d50381819f51e17e136aedab8a/src/ImuSensor.cc#L231-L250), [orientation](https://github.com/gazebosim/gz-sensors/blob/9348f9fe8a11b9d50381819f51e17e136aedab8a/src/ImuSensor.cc#L296-L307), [initial reference](https://github.com/gazebosim/gz-sim/blob/446a44335a45b704b4d36dabcc5508ee34eeb3d8/src/systems/imu/Imu.cc#L214-L243), [local inputs](https://github.com/gazebosim/gz-sim/blob/446a44335a45b704b4d36dabcc5508ee34eeb3d8/src/systems/imu/Imu.cc#L313-L338).

The physics system calculates sensor-frame acceleration at its offset from the parent link. If reconstructing from another rigid-body origin, include `a_W,S = a_W,B + alpha_W × r_W + omega_W × (omega_W × r_W)`. The corrected Burger IMU is at the physical base-link origin, but a center-of-mass measurement need not be at that origin. Prefer direct physics components over numerical second derivatives of a decimated pose stream. Such derivatives introduce sampling and discretization errors and are not exact IMU ground truth. [Physics sensor offset and acceleration](https://github.com/gazebosim/gz-sim/blob/446a44335a45b704b4d36dabcc5508ee34eeb3d8/src/systems/physics/Physics.cc#L3939-L4009).

The Burger declares zero-mean Gaussian noise, `sigma_accel=0.017 m/s²` and `sigma_gyro=0.0002 rad/s`, independently configured for every axis. It does not configure bias, dynamic bias, quantization or a named orientation-reference override. Its observed `sdformat 14.9.0` library has zero defaults for bias, dynamic-bias and precision fields. [Loaded library](../../docs/validation/reference-2026-10-15/provenance/loaded-libraries.json), [version-matched defaults](https://github.com/gazebosim/sdformat/blob/sdformat14_14.9.0/src/Noise.cc#L28-L53). The general Gaussian implementation also supports one sampled signed bias, a time-correlated bias process, and quantization when configured; these features must not be inferred from the word Gaussian alone. [Noise initialization and application](https://github.com/gazebosim/gz-sensors/blob/9348f9fe8a11b9d50381819f51e17e136aedab8a/src/GaussianNoiseModel.cc#L75-L163).

The emitted covariance is diagonal `sigma²` for acceleration and gyro, zero off-diagonal, and all-zero orientation covariance. It does not estimate variance from actual movement, contact vibration or sample history. [Covariance production](https://github.com/gazebosim/gz-sensors/blob/9348f9fe8a11b9d50381819f51e17e136aedab8a/src/ImuSensor.cc#L259-L294). Runtime observations below confirm the float-rounded values; orientation remains a truth-derived channel, not a noisy integrated gyro estimate.

## Time alignment and verified observations

IMU updates run in simulator `PostUpdate`, skip paused updates, and pass simulation time to the sensor. The sensor writes that time into the message. Rendering sensors propagate an ECM state to the rendering thread and pass its applied simulation time to the sensor manager. Arrival wall time and the last received `/clock` value are not substitutes for the measurement stamp. [IMU scheduling](https://github.com/gazebosim/gz-sim/blob/446a44335a45b704b4d36dabcc5508ee34eeb3d8/src/systems/imu/Imu.cc#L133-L181), [render-state synchronization](https://github.com/gazebosim/gz-sim/blob/446a44335a45b704b4d36dabcc5508ee34eeb3d8/src/systems/sensors/Sensors.cc#L414-L420), [render publication](https://github.com/gazebosim/gz-sim/blob/446a44335a45b704b4d36dabcc5508ee34eeb3d8/src/systems/sensors/Sensors.cc#L488-L496).

The generic sensor scheduler advances its update deadline and skips missed deadlines rather than creating historical samples. On the 1 ms physics step, 200 Hz IMU and 5 Hz lidar normally correspond to 5 and 200 steps. Startup scheduling can produce a short first interval. Compare unique timestamps and count gaps, duplicates, startup and reset separately. [Scheduler](https://github.com/gazebosim/gz-sensors/blob/9348f9fe8a11b9d50381819f51e17e136aedab8a/src/Sensor.cc#L479-L531).

Re-reading the three existing corrected-profile seed-101 traces, without running new simulations, produced:

| World | Scans / ranges | Finite ranges | `+Infinity` | `-Infinity` / NaN |
| --- | --- | --- | --- | --- |
| Empty | 61 / 21,960 | 0 | 21,960 | 0 / 0 |
| Obstacles | 61 / 21,960 | 5,659 | 16,301 | 0 / 0 |
| Corridor | 61 / 21,960 | 18,862 | 3,098 | 0 / 0 |

These are whole motion traces, not independent samples or stationary calibration. Each contains 2,431 IMU records. ROS scan metadata has `angle_max=6.28000020980835`, `angle_increment=0.01749303564429283`, `range_min=0.11999999731779099`, `range_max=3.5`, and both timing fields zero. Recorded covariance diagonals are acceleration `0.00028899998869746923` and gyro `3.999999975690116e-08`; orientation covariance is zero.

The interval `1 < sensor_time < 2 s` is **not fully settled**: empty/corridor mean acceleration x is approximately `0.1015 m/s²` and mean gyro y approximately `-0.006544 rad/s`. Therefore neither a zero-command interval nor a nominal two-second warmup establishes zero dynamics. Record pose/velocity/acceleration and an explicit settled criterion before using a static noise stratum. Source traces: [empty](../../docs/validation/sensor-frames-2026-10-15/motion/trials/empty-motion-101/trace.jsonl.gz), [obstacles](../../docs/validation/sensor-frames-2026-10-15/motion/trials/obstacles-motion-101/trace.jsonl.gz), [corridor](../../docs/validation/sensor-frames-2026-10-15/motion/trials/corridor-motion-101/trace.jsonl.gz).

## Required calibration strata and limits

1. **Lidar interior:** multiple known distances and incidences, with independent scans/trials and actual world-pose truth; report geometric residual mean, spread and quantiles separately from renderer bias.
2. **Lidar class boundaries:** just below/at/above near and far limits, visible edges, grazing rays, no-return and nearer occluders; report class counts/confusion and endpoint masses. Preserve NaN and infinities explicitly in serialized evidence. Do not average invalid classes into metres.
3. **IMU static:** verified settled poses, full gravity projection, per-axis mean/variance and correlation; orientation error uses quaternion angle with `q` and `-q` equivalent.
4. **IMU dynamic:** forward/reverse acceleration, constant-speed turn, stops and contact, with sensor-stamped physics truth. A command is an input, not a measured acceleration or yaw rate. Keep transition/contact residuals distinct from static noise.
5. **Scheduling:** production timestamps, observed delivery gaps, first-update behavior, pause and reset epochs. Never interpolate across reset or report repeated timestamps as additional independent observations.

Current evidence verifies ordinary finite and positive-infinity values, frame consistency and normal rates. It does **not** verify near clipping, NaN conversion through an injected fault, threshold-class probabilities, raster edge behavior, or residual distributions under instrumented dynamic truth. The analytic formulas guide measurement and instrumentation; they do not make those missing tests pass or supply the numerical release margins.

## Coverage-pilot geometry review

The proposed front distances `0.48/0.50/0.52 m` and corridor far-limit distances `3.49/3.51 m` are correctly placed for the initial level model poses. They are nominal distances, not post-settling ground truth. Evaluate them from each stamped sensor pose and check that the settled pilot still brackets the intended thresholds. Do not add the ROS description's 10 mm `base_footprint` offset to the physical model pose.

For the rear near-limit setup, yaw `pi` places the lidar at `x_model+0.032`. The front obstacle face is `x=1.25`; therefore model positions `1.118`, `1.098`, `1.078` give nominal perpendicular distances `0.10`, `0.12`, `0.14 m`. The original base collision extends to `x_model+0.102` in that orientation, leaving respectively `30/50/70 mm` clearance. At the closest setup, the caster and lidar collision clearances are `46 mm` and `61.2 mm`. These calculations support collision-free initial placement; actual settling, contact observations and full orientations must still be inspected. Ray 180 is `180.409886°`, so its ideal level ray distances are the perpendicular distances divided by `cos(0.007153864516056707)`, not the perpendicular distances themselves.

The minimum useful near-limit coverage is below/near/above (`0.10/0.12/0.14 m`), with selected-ray class counts, finite endpoint masses and actual geometry. A below-minimum condition alone cannot establish finite-side clipping behavior. The `3.49/3.51 m` pair provides finite-side clipping and beyond-far classes; an exactly `3.50 m` placement is unnecessary unless exact boundary classification becomes a separate requirement. Floating-point rasterization and settling make nominal equality unreliable.

Existing obstacle scans can cover edges without adding a new world: at the ideal `0.50 m` front condition, the front box's horizontal corner bearings are approximately `±atan(0.25/0.50)=±26.565°`. Rays 26/27 and 332/333 bracket those edges. Recompute brackets from actual pose, keep adjacent inside/outside rays separate, and retain their distance from the geometric edge rather than pooling them with broad planar surfaces. This establishes edge-straddling coverage, not exhaustive singular corner/mesh/material coverage. The motion trials add changing incidence and occlusion; separate those results from settled planar residuals. Near grazing, use whichever existing corridor rays have a verified in-range first hit; do not add an artificial infinite plane to the analytic model.

The perpendicular and 20-degree oblique contacts start without initial overlap and target different contact directions. Contact trials also provide dynamic lidar observations, but should not substitute for the settled range-limit conditions. Keep sensor geometry and body contact metrics distinct. Before freezing the final matrix, confirm that the pilot contains the required measured strata and that the analysis explicitly reports the rear selected ray; an all-ray histogram and ray-zero summary alone can hide its behavior.
