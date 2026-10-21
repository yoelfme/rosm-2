# Resource reference construction evidence — issue #43

The pinned upstream Linux reference loads the accepted generic description and
resource subset, resolves both relocated URI forms, renders the actual diffuse
texture, and exposes native entity creation/removal. All eleven development and
final attempts are preserved. This establishes reference construction only;
native Mac importing, GPUI, LAN, performance, calibration and fidelity remain
unqualified. No engineering margin or human approval is inferred.

## Identities and source history

The six final captures ran clean source
`06a274d163d68e1163118ad724a68e0a281384e4`. Later checker implementation
`aab77e8` adds the explicit missing-mesh startup classification and STL image
silhouette check. The final analysis ran clean merged revision
`4ef8d052cccf52878035f49e610dedd64da7e388`, containing integration `251cd6b`.
[Source comparison](source-audit.json) preserves these distinct identities:
generator, runner, container code, CMake and C++ are byte-identical to captured
inputs; the asset/URDF preflight functions are AST-identical. Original source-state
files and compiled binaries remain in every capture. Five development attempts
retain their original `f7e4360` plus untracked-source status, never a clean label.

The immutable reference image is
`sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3`:
Ubuntu 24.04 ARM64, Gazebo Sim 8.15.0, Common 5.9.0, Rendering 8.2.3,
SDFormat 14.9.0, DART 6.13.2, Xacro 2.1.1, URDF 2.10.1 and urdfdom 4.0.2.
The macOS host only orchestrates Docker; execution is Linux/OpenGL/Ogre2/llvmpipe.
[Dependency summary](dependency-identity-summary.json) identifies native binaries;
each archive capture also retains full package locks, installed parser/loader
header hashes, source snapshots, loaded maps, library hashes and renderer logs.
The pinned image is an existing prerequisite and is not distributed in this archive.

## Exact construction and observations

The [source project](../../../fixtures/reference/resources/project) has thirteen
deterministically reconstructed files, each bound by complete content hashes.
Both meshes have exactly 100,000 real triangles across a 2×2 m plane. STL is binary,
without material attributes. OBJ has explicit normals/UVs and an MTL diffuse link
to the complete 2048×2048 RGB8 PNG. The independent parser measures areas
`3.9999999999923346` m² (OBJ) and `4.000000000000328` m² (STL), and checks all
texture pixels. Native Common MeshManager independently reports 100,000 triangles,
300,000 indices and bounds `(0,-1,-1)` to `(0,1,1)` for both. These workload points
are not universal import limits. All assets are project-authored with included
CC0 provenance, not external artwork.

Upstream Xacro processes the declared include, macros and parameters into both
complete URDF variants. Native URDF parsing/conversion and simulator insertion
preserve fixed, revolute, continuous and prismatic source joints, primitive/mesh
geometry and the independently composed serial link transforms. Continuous joints
use native revolute representation with explicitly classified unbounded limits.
The expanded URDF files live beside `meshes/` inside each archived relocated
package; both native converted SDF variants and effective world SDF are retained.
The input SDF is version 1.9; native canonical output is version 1.11.
Unmodified [expanded review copies](expanded/index.json) are also checked in.
Their relative/package URIs require the complete archived package layout; copying
one XML file by itself does not relocate its resource dependencies.

Each project moves from `/evidence/original-project` to
`/evidence/relocated/install/share/resource_fixture`. The original path is absent
and the original host fixture root is not mounted. The only read-only source mount
contains scripts, not another asset copy. Hash inventories before/after relocation,
mount information, native resolved paths, actual geometry and rendered output
establish relative and `package://resource_fixture/` lookup after relocation.

Both nested models are explicitly static. Independent quarter-turn composition
predicts world link `(3,9,1.2)` and visual `(2.75,9,1.45)` meters, with yaw π.
Observed X differs by about `8.9e-16` m. The `1e-12` m guard bounds arithmetic
roundoff for this small transform composition; it is not physical fidelity
tolerance. The native runtime box is observed as a newly created entity, then
absent with its descendants. The inserted URDF's links and four joint IDs/types
are observed before its removal, and unrelated entity IDs are preserved.
Queued service Booleans are recorded but never substitute for ECS observations.

The world has the common 20 m ground and twenty boxes, two full mesh panels,
directional light, explicit ambient/shadows, DART/Bullet/Dantzig, a 1 ms step and
max contacts 20. Direct DART readback records contact defaults `0`, `.01`, `.001`,
`1e-5` in the units named by the profile. Secondary PGS defaults come from the
pinned implementation contract; this probe does not exercise solver fallback.
Static omitted inertials and effective parser fields remain visible. They are not
dynamic mass claims. Sensor-target multisample capability, finite ground edges
and dynamic mesh-contact fidelity remain unqualified.

Two 640×480 RGB cameras request 15 Hz with noise disabled for this four-second
resource probe. Each rendering case retains 61 complete native protobuf frames
per camera, all RGB bytes, headers, receipt times and metadata. The observed
header ranges and intervals are reported per capture in [summary.json](summary.json);
they are not replaced by configured rates. In `final-relative`, stamps span
2,000,000–3,961,000,000 ns and intervals include 64, 66 and 67 ms. ECS simulation
time reaches 4,000,000,000 ns. These are distinct clocks/windows, not a 60-second
calibration trial.

Forty-eight analytically projected visible OBJ checker centers alternate between
24 blue and 24 neutral cells, including native `(u,1-v)` conversion. The STL's
projected silhouette is also observed. Full channel values remain descriptive;
no calibrated photometric margin is invented. The following are exact 640×480
last native frames encoded as PNG, not substituted test images:

![Actual OBJ diffuse texture](previews/relative-obj.png)
![Actual untextured STL](previews/relative-stl.png)

## Preserved failures and controls

| Capture | Original execution | Independent interpretation |
| --- | --- | --- |
| `attempt-001` | Failed executable permission after copying `mesh-inspect` | Original failure retained; repaired by preserving executable mode |
| `attempt-002` | Engine completed | Nested child fell because static flag was absent; original transform comparison failed |
| `attempt-003` | Package engine completed | Corrected explicit static probe; historical analysis retained |
| `attempt-004` | Broken-material control completed | Missing MTL diagnosed; actual default rendering retained |
| `attempt-005` | Unsupported-joint control completed | Planar source joint rejected by the accepted subset checker |
| `final-relative` | Completed, runner 0 | Valid relative construction/render/lifecycle |
| `final-package` | Completed, runner 0 | Valid package construction/render/lifecycle |
| `final-missing-mesh` | **Failed startup, runner 1, native process 0** | Expected negative control from unresolved-URI/world-load errors, rejected native mesh and absent initial ECS/images |
| `final-broken-material` | Negative control completed | Actionable `mtllib` error; full white fallback frames retained |
| `final-missing-texture` | Negative control completed | Actionable `map_Kd` error; full neutral fallback frames retained |
| `final-unsupported-joint` | Negative control completed | Planar joint named and rejected; upstream parser/conversion output retained |

The original missing-mesh checker also exited 1; the original matrix and stdout
remain unchanged. Later analysis recognizes the intended negative control only
from retained diagnostics and absence of normal observations. It does not relabel
the capture successful. Material/texture fallbacks are failures of positive
construction, not undisclosed substitutes. A planar joint may be accepted by
upstream parsers while still being rejected by this declared supported subset.

The [ledger](capture-ledger.json) includes every original result and source state.
[Final tests](final-tests.log) pass two generation/resource tests and seven
resealed counterexamples using actual native captures: incorrect nested pose,
missing created entity, Boolean entity ID, empty state stream, omitted image,
erased missing-resource diagnostic and a failed control relabeled as positive.
Original red/green logs and historical failed comparisons remain in the archive.

## Retrieve, verify and reproduce

The lossless `issue43-resource-reference-5e47509f94185bf2.tar.gz` archive is
22,164,727 bytes, SHA-256
`5e47509f94185bf201bb0a1f8b09be835f15e73533b94899c0b77c5bfc61aae6`.
It preserves all 1,018 original members (170,163,359 bytes), including all original
gzip member bytes and 31 separately indexed decoded streams. Outer compression
only reduces repetition in meshes and source copies; no workload or observations
are removed. [Member index](archive-index.json), [archive metadata](archive.json),
[local audit](archive-audit.json), [source audit](source-audit.json) and
[analysis identity](analysis-provenance.json) bind the evidence. Hash integrity
does not authenticate authors or convey scientific approval.

The evidence store is private unpublished draft release `414625283`, logical tag
`phase1-development-evidence-20261016`. Draft access requires authenticated
repository write permission. Remote upload/download verification is recorded
separately after sealing the archive; it does not alter the original archive bytes.
The [independent authenticated download](download-verification.json) verified
provider digest, archive hash, every original member and all decoded streams for
asset **646725387** in the
[private draft](https://github.com/yoelfme/rosm-2/releases/tag/untagged-4cc52d6d158a73b06270).
Retrieve the exact verified asset with authenticated repository write access:

```sh
gh api -H 'Accept: application/octet-stream' \
  repos/yoelfme/rosm-2/releases/assets/646725387 \
  > /tmp/issue43-resource-reference-5e47509f94185bf2.tar.gz
```

Verify a retrieved archive without extracting paths:

```sh
python3 docs/validation/resource-reference-2026-10-16/verify-archive.py \
  /tmp/issue43-resource-reference-5e47509f94185bf2.tar.gz
```

After successful verification, extract into a new directory and recheck originals:

```sh
mkdir /tmp/rosm-resource-evidence
tar -xzf /tmp/issue43-resource-reference-5e47509f94185bf2.tar.gz \
  -C /tmp/rosm-resource-evidence
python3 scripts/resource-reference/check.py capture /tmp/rosm-resource-evidence/final-relative
python3 scripts/resource-reference/check.py capture /tmp/rosm-resource-evidence/final-package
python3 scripts/resource-reference/check.py capture /tmp/rosm-resource-evidence/final-missing-mesh
python3 scripts/resource-reference/test_capture.py /tmp/rosm-resource-evidence/final-relative \
  --missing-mesh /tmp/rosm-resource-evidence/final-missing-mesh
```

Fresh reproduction uses the pinned existing image, isolated task-owned containers
with networking disabled, and new output paths. Commands are independent; the
missing-mesh runner intentionally returns 1, then its checker diagnoses the control.

```sh
python3 scripts/resource-reference/generate.py --output /tmp/new-resource-project
python3 scripts/resource-reference/check.py assets /tmp/new-resource-project
python3 scripts/resource-reference/test_cli.py
python3 scripts/resource-reference/run.py --case relative --output .reference/new-resource-relative
python3 scripts/resource-reference/check.py capture .reference/new-resource-relative
python3 scripts/resource-reference/run.py --case package --output .reference/new-resource-package
python3 scripts/resource-reference/check.py capture .reference/new-resource-package
python3 scripts/resource-reference/run.py --case missing-mesh --output .reference/new-resource-missing-mesh
python3 scripts/resource-reference/check.py capture .reference/new-resource-missing-mesh
python3 scripts/resource-reference/run.py --case broken-material --output .reference/new-resource-broken-material
python3 scripts/resource-reference/check.py capture .reference/new-resource-broken-material
python3 scripts/resource-reference/run.py --case missing-texture --output .reference/new-resource-missing-texture
python3 scripts/resource-reference/check.py capture .reference/new-resource-missing-texture
python3 scripts/resource-reference/run.py --case unsupported-joint --output .reference/new-resource-unsupported-joint
python3 scripts/resource-reference/check.py capture .reference/new-resource-unsupported-joint
```

The [capture guide](../../../scripts/resource-reference/README.md) links pinned
primary parser/loader/service source references consulted after the required
Context7 lookup. The immutable archive retains those source copies and hashes.
