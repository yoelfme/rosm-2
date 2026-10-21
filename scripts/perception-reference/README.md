# Perception reference construction

These scripts construct and measure the accepted P1/P2 RGB/depth workload in the
already cached, pinned Linux ARM64 reference image. They do not implement the
product bridge, owned viewport, native Mac execution or candidate calibration.
No global installs, image rebuilds, network access or fixture-size reductions are
required. The task containers deliberately use Ogre2/OpenGL with llvmpipe.

```sh
python3 scripts/perception-reference/generate.py --output fixtures/reference/perception
python3 scripts/perception-reference/run.py --variant P1 --condition deterministic \
  --seed 4201 --output /tmp/perception-new-P1-deterministic
python3 scripts/perception-reference/run.py --variant P1 --condition noise \
  --seed 4211 --output /tmp/perception-new-P1-noise
python3 scripts/perception-reference/check.py /tmp/perception-new-P1-deterministic
python3 scripts/perception-reference/check.py /tmp/perception-new-P1-noise
python3 scripts/perception-reference/compare.py \
  /tmp/perception-new-P1-deterministic /tmp/perception-new-P1-noise
```

Repeat with P2 and seeds 4202/4212. Every attempt requires a new directory and
retains its exact source snapshot, expanded SDF, package lock, loaded native
library hashes, renderer capabilities, logs, complete raw arrays and source
metadata. A six-second construction case includes both declared sensor streams,
noise when selected, the moving occluder, real ROS cloud/clock publication and an
independent subscription. There is no simulation settling exclusion; the server
is paused for two wall seconds while transport connections settle. A measured
frame or pixel is not an independent simulation trial. The later calibration
pilot, human engineering limits, candidate comparison and performance runs are
separate gates.

The common scene is identical across P1/P2: ground, twenty boxes, near/mid/far
front faces at world X=0.5/2/5 m, white/red/green/blue panels, a 6x6 checkerboard
with 0.12 m cells, and a 0.5x0.5 m lateral occluder. P2 changes only sensor pose
and resolution. Extra fixed controls below the near plane and beyond the far
plane exercise clipping classes. Exact poses, sizes, materials, inertias and
contact values are serialized in each SDF/profile. Colors are emissive for
channel checks; this is not photometric calibration. The occluder receives a
kinematic pose command at every physics step, and actual native poses are
captured separately. Its motion does not qualify a force controller.

## Frames, coordinates and conversion

Native images preserve every byte, native sequence, actual acquisition stamp,
width/height/stride, pixel format and optical frame ID. CameraInfo is captured
unchanged. The pinned depth sensor derives its CameraInfo topic from its image
topic, ignoring a custom `camera_info_topic`: `/depth/image` therefore maps to
`/depth/camera_info`. RGB uses its supported explicit `/rgb/info` topic.

The optical basis is right=-body Y, down=-body Z, forward=body X. The static ROS
TF message is captured through a real subscription and checked against the
native rig pose. Array row/column indices are integers; raster projection
coordinates are the pixel centers `(column+0.5,row+0.5)` with native principal
point `(width/2,height/2)`. The independent ray oracle and reference cloud
conversion state that convention explicitly. This does not claim generic ROS
camera-model interoperability for consumers that assume integer pixel-center
coordinates; such an adapter needs its own declared CameraInfo conversion.

At each actual simulation-clock 100 ms boundary, the reference adapter uses the
latest complete **already received** depth frame with an acquisition stamp no
later than that boundary. The ROS PointCloud2 header retains that source stamp.
The separate publication record retains source sequence, full-array SHA256,
source receipt time, actual publication simulation stamp and wall receipt time.
A late source can therefore be older than one nominal depth period; age and all
source gaps are reported. There is no interpolation or fabricated uniform source
time. Native acquisition cadence, 10 Hz cloud publication, and 100 Hz ROS clock
publication are measured separately. Paused native clock repeats are retained.

Cloud XYZ is little-endian float32, offsets 0/4/8, point stride 12, organized rows,
metres in `camera_optical`, with no color field. Nonfinite depth maps to NaN XYZ;
the original depth +/-Infinity/NaN classes remain in the native capture. Complete
ROS messages are retained as CDR serialized snapshots. Re-serialization can
change irrelevant CDR padding; the checker compares all fields and array bytes
semantically, without claiming a network packet capture.

## Native noise and limits

`engine-contract.json` freezes exact upstream source hashes/URLs and the complete
noise/conversion interpretation. The accepted RGB sigma=0.01 is the configured
Gaussian input. Ogre2's shader applies `sign(Z)*abs(Z)^2.1`, adds a shared value
to the linear RGB channels, clamps, and passes through sRGB encoding and 8-bit
quantization. Saturation, correlation and quantization remain visible. Final
RGB8 is not claimed additive Gaussian sigma=0.01 or channel-independent.
Depth uses sigma=0.002 m on native rendering XYZ, followed by near/far handling;
forward depth is float32 X, not radial range. The far clipping test uses radial
length; the near test uses forward depth. The raw classes and source shader
behavior are retained, including classes absent from a case.

`analyze.py` uses independent analytic FOV/pose rays and intersections with the
full known scene. It records every frame's depth-class confusion, depth errors,
projected color patches, occluder boundaries and complete cloud correspondence.
The two-pixel interior mask is an explicit color/geometry sampling rule to avoid
mixing raster/AA boundaries; all boundary pixels remain in raw arrays and full
class/occlusion counts. Floating-point representation checks on metadata and
conversion are separate from physical numerical margins. Depth/raster/noise
residuals are descriptive; no calibrated error threshold is manufactured.
`compare.py` checks that only native noise configuration changed between paired
conditions and reports full-array output differences. It does not treat pixels
or frames as independent trials, nor fit the oracle to observed output.

## Public boundary checks

The agreed seam is real reference frames/metadata plus the independent checker.
The generator also tests the literal accepted configuration contract.

```sh
PERCEPTION_CAPTURE=/tmp/perception-new-P1-deterministic \
PERCEPTION_NOISE=/tmp/perception-new-P1-noise \
  python3 scripts/perception-reference/test_cli.py
```

Without capture paths only the generator runs; real-capture tests explicitly
skip and do not count as passed native evidence. Failed development captures and
red/green logs belong in the evidence archive. Final clean-source captures and
an authenticated lossless archive index are documented under
`docs/validation/perception-reference-2026-10-16/`.
