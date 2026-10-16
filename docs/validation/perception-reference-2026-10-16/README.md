# P1/P2 perception reference construction — issue 42

The four final cases pass the independent construction checks from clean source
`169f544dcde0f1796d88a281a7bddb48cbc09a04`. This implements the accepted P1/P2
fixture construction, not G4 calibrated fidelity, a product bridge, the owned
viewport, native Mac performance or LAN interoperability. The accepted spec,
roadmap, ADR and release-gate decisions are unchanged.

The runtime is the existing Linux ARM64 image
`sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3`:
Gazebo Sim 8.15.0, Sensors 8.2.2, Rendering 8.2.3, Physics 7.8.0 and DART 6.13.2.
Every attempt has its full package lock, effective DART/Bullet/Dantzig/1ms/gravity
readback, native library hashes and Ogre2/OpenGL llvmpipe capabilities. The
software renderer is deliberately selected, not a silent fallback. GLX startup
warnings and the subsequent successful headless OpenGL context remain in the
original logs. This reference version differs from the separately pinned native
Mac closure; equality between them is not claimed.

## Construction result

| Case | Native RGB/depth | Actual image cadence | Received ROS clouds | Cloud source age |
| --- | --- | --- | --- | --- |
| P1 deterministic | 91 / 91, 640×480 | 66/67 ms; 15.149 Hz over acquisition span | 60 at 10 Hz publication | 13–100 ms |
| P1 native noise | 91 / 91, 640×480 | 66/67 ms; 15.149 Hz over acquisition span | 60 at 10 Hz publication | 15–100 ms |
| P2 deterministic | 91 / 91, 320×240 | 66/67 ms; 15.149 Hz over acquisition span | 60 at 10 Hz publication | 11–100 ms |
| P2 native noise | 91 / 91, 320×240 | 66/67 ms; 15.149 Hz over acquisition span | 60 at 10 Hz publication | 11–100 ms |

Each case also retains 91 messages from each native CameraInfo stream, an actual
ROS optical-TF subscription, 600 received ROS clock messages at 100 Hz, and
6,000 native pose/physics observations at 1 ms. Native clock messages while
paused repeat time zero; every distinct 0…6 s stamp at 1 ms is present. The raw
clock count includes those paused repeats and is not relabeled as an active
producer rate.

The P1/P2 world geometry is byte-equivalent after removing only the accepted
sensor pose/resolution fields. Ground, twenty boxes, targets with front faces at
world X=0.5/2/5 m, all four colors, the common checkerboard and the lateral
0.25 m/s occluder are serialized. Both variants use the same 0.12 m checker
cells. Explicit contact values, analytic box inertias and ignored static-link
inertial placeholders are frozen before calibration. The occluder is kinematic;
its measured native pose agrees with the commanded trajectory, without making
a dynamics or controller claim.

Independent rays use accepted FOV/pose and known box/ground geometry. Every
native image array is checked, including complete finite/+Infinity/-Infinity/NaN
class counts and moving-occlusion boundaries. Known near and far controls are
observed as -Infinity and +Infinity respectively; no NaN output was invented to
fill a class. Native RGB8 channel identity, projected white/color/checker patches,
CameraInfo and optical orientation pass discrete checks. The two-pixel interior
sampling mask avoids mixed raster/AA edges for patch/depth statistics; every
boundary pixel remains in raw arrays and full occlusion/class counts.

All PointCloud2 fields and every XYZ sample are checked against the corresponding
original depth frame. The final conversion differs by at most the declared
float32 representation bound; the reported maximum is zero metres for these
captures. Source sequence, full-depth SHA256, acquisition stamp and receipt time
remain immutable. Actual publication happens at each 100 ms simulation-clock
boundary using the latest already-received eligible depth frame. Header stamps
remain the nonuniform 15 Hz source stamps. Source age is measured rather than
silently reset to zero.

Array indices are integers, while the native raster projection uses centers
`(column+0.5,row+0.5)` and native principal point `(width/2,height/2)`. CameraInfo
is preserved unchanged. The optical basis is right=-body Y, down=-body Z,
forward=body X. These are explicit reference conversion semantics; generic ROS
camera consumers that assume integer center coordinates need a separately
specified CameraInfo conversion. This fixture does not qualify that integration.
Native images and CameraInfo remain Gazebo messages; the reference cloud, TF and
clock are the ROS publications/subscriptions exercised here.

## Noise and numeric limits

The accepted sigma values are upstream Gaussian **configuration inputs**:
0.002 m depth and 0.01 normalized RGB. Separate deterministic and native-noise
captures retain the complete workload and show nonzero output changes. Depth
interior residual standard deviations across frames are approximately
0.00199–0.00203 m in the noise cases, versus roughly 0.000003–0.000004 m in the
deterministic cases. These are descriptive correlated samples, not estimated
independent-trial variance or approved error margins.

The pinned RGB shader transforms Gaussian Z to `sign(Z)*abs(Z)^2.1`, adds a
shared value to linear RGB channels, clamps, and then passes through sRGB
encoding and RGB8 quantization. Final RGB8 is neither claimed additive Gaussian
sigma=0.01 nor channel-independent. Depth reconstructs XYZ, clips initially,
adds the native Gaussian XYZ perturbation, and clips again; far clipping uses
radial length and near clipping uses forward depth. The depth shader's uniform
variate clamp is also recorded. The five selected GLSL files in the immutable
runtime exactly match the pinned upstream source hashes, independently audited.
See [engine-contract.json](../../../fixtures/reference/perception/engine-contract.json)
and the archived runtime-source audit for the full chain and sources.

The observed occluder-mask IoU is approximately 0.99966–1.0 and geometric depth
residuals are retained per frame. These numbers are **not acceptance margins**.
No application engineering limits, equivalence intervals, 60-second independent
seed pilot, held-out candidate validation, photometric calibration or performance
qualification is claimed. Those release gates remain blocked.

## Preserved attempts and red/green history

The archive keeps all 15 captures: seven development attempts, four superseded
clean `f9555ad` cases, and four final clean `169f544` cases. None was overwritten.

- Development `001` produced images but zero depth CameraInfo/cloud messages:
  the pinned DepthCameraSensor ignores a custom `camera_info_topic` and derives
  it from the image topic. The corrected mapping is `/depth/image` to
  `/depth/camera_info`; the original metadata and logs remain.
- Early target placement obscured color targets, and the original small checker
  cells had no measurable interior under P2's declared raster boundary mask.
  The shared layout and checker size were corrected before the final freeze.
- Development `002`–`006` used integer projection indices in the reference cloud
  adapter. The independent pixel-center check exposed the half-pixel mismatch;
  the repaired converter was observed in `007`, then all cases were repeated.
- The four clean `f9555ad` captures passed the then-current sensor checks but
  still inherited static ground contact defaults. They are retained as
  superseded evidence. Final `169f544` inputs declare those values explicitly
  and add actual gravity readback.
- Public-boundary red/green logs cover missing generator/capture checker,
  fabricated source receipt identity, paired noise comparison, pixel-center
  reconstruction and explicit static configuration. Resealed negative controls
  reject wrong frames, 96×64 substitution, RGB channel swaps and renderer
  substitution, independently of file-integrity checks.

Original exploratory checker reports are preserved, including reports from
intermediate uncommitted analyzer versions. They are development observations,
not final-source validation. The final reports and comparison source identities
are audited against the clean revision in [source-audit.json](source-audit.json).
[final-tests.log](final-tests.log) records all five public-boundary tests passing,
with no skips. [integration-checks.json](integration-checks.json) proves the later integration
merge preserved the qualified source/assets unchanged.
[summary.json](summary.json) gives compact measured results; full
per-frame reports and complete lossless arrays are in the archive.

## Reproduce and inspect

Use the commands in [the reference runner guide](../../../scripts/perception-reference/README.md)
from source revision `169f544dcde0f1796d88a281a7bddb48cbc09a04`. Use new output
directories and seeds 4201/4211 for P1 deterministic/noise, 4202/4212 for P2.
The six seconds include all native sensor and ROS instrumentation work; there
is no simulation settling exclusion. A two-second paused wall-time connection
warmup is declared. The runner never pulls or rebuilds the image, disables the
container network, isolates logs/caches and terminates only its own processes.

The lossless evidence lives in the private unpublished Phase 1 evidence draft,
not a product release. [archive.json](archive.json) identifies its exact name,
size and SHA256; [archive-index.json](archive-index.json) lists each original
member and each decoded gzip identity. [archive-audit.json](archive-audit.json)
records local readback of every member and decoded stream. Draft download
requires an authenticated account with repository write access.

The root independently downloaded asset `646611503` and verified all 1,472
original members and 285 decoded gzip streams. The exact archive is
1,421,332,480 bytes, SHA256
`b8fd63925753473bf113adaeb8320b846adb67f5ace2a5bffc6ed678e6ccedf4`.
[download-verification.json](download-verification.json) records the remote
identity and successful independent readback. It remains a private unpublished
draft requiring authenticated repository write access, not a product release.

Repeat independent download verification without executing archive paths:

```sh
python3 docs/validation/perception-reference-2026-10-16/verify-download.py \
  docs/validation/perception-reference-2026-10-16/archive.json \
  docs/validation/perception-reference-2026-10-16/archive-index.json \
  /tmp/perception-independent-download-verification.json
```

The verification script discovers the uniquely named asset, checks that the
release remains a draft, validates provider/whole-archive identity, and reads
all original and decoded gzip member hashes. Raw arrays are never downsampled;
small native frame-zero previews are only inspection aids. Native upstream
prefixes, global settings, historical evidence and unrelated worktrees were not
modified.
