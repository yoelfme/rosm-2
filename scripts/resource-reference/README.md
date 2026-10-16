# Resource reference construction

This issue #43 fixture exercises the accepted URDF/Xacro/SDFormat 1.9 and
STL/OBJ/MTL/PNG subset against the pinned upstream Linux Harmonic/DART reference.
It does not implement or qualify a native Mac importer, arbitrary formats, advanced
materials, GPUI, performance, LAN interoperability, or numerical fidelity.

New attempts use the [shared capture and integrity policy](../reference_common/README.md),
including exact common-source snapshots. The 300-second launcher bound, resource
workload and independent resource oracles are unchanged. New host/attempt metadata
uses the common `environment.json` / `attempt.json` records; historical captures
retain their original `host.json` and original source identity.

```sh
python3 scripts/resource-reference/generate.py --output /tmp/new-resource-project
python3 scripts/resource-reference/check.py assets /tmp/new-resource-project
python3 scripts/resource-reference/test_cli.py
python3 scripts/resource-reference/run.py --case relative --output .reference/resources/new-relative
python3 scripts/resource-reference/check.py capture .reference/resources/new-relative
python3 scripts/resource-reference/test_capture.py .reference/resources/new-relative
```

Use a new output path for every command that creates a project/capture. `run.py`
uses the checked-in `fixtures/reference/resources/project` as its source and owns
only a labeled, network-disabled container from the pinned image. Repeat the native
commands with `package`, `missing-mesh`, `broken-material`, `missing-texture`, and
`unsupported-joint`. `check.py urdf EXPANDED.urdf` checks the accepted joint subset.
For the checker, exit 0 means the requested construction or expected negative
control was observed; exit 1 means invalid/incomplete evidence. The missing-mesh
runner retains exit 1 and original `failed` startup status even though the native
process exits zero. Its later negative-control classification requires the actual
unresolved-URI/world-load diagnostics and absence of an initial ECS observation.
Every scientific claim remains blocked.
A successful engine exit or service Boolean is never an entity/texture acceptance.

Both meshes contain exactly 100,000 actual triangles: a 250×200 grid across a
2×2 m plane, with explicit winding and normals. The binary STL contains no materials.
The OBJ contains UVs and normals, references its MTL, and uses the complete
2048×2048 RGB8 checker texture. These project-owned assets and their generation
inputs are redistributable under the included CC0 dedication. The fixture size is
a workload point, not a universal importer limit. STL float32 coordinates and OBJ
serialized doubles are independently parsed; bounds, triangle count, winding,
area and every texture pixel are checked separately from native loader output.

Xacro expansion uses the installed upstream executable, parameters, an include,
and macros. Both relative and `package://resource_fixture/` forms produce retained
expanded URDF and native converted SDF. All four accepted joint types are created
in the simulator and observed through authoritative ECS IDs/types. Continuous
joints become native revolute joints with unbounded limits; the source distinction
and effective representation are retained. The static robot's serial link poses
are independently composed from the declared joint origins.

The source world is SDF1.9 with required world/model/link/inertial/collision/visual,
frame/sensor/system elements. Native conversion may print its newer canonical SDF
version; this does not change the input version. The world includes the common
20 m plane and 20 boxes, two full mesh panels and independent 640×480 RGB cameras.
Four simulation seconds are a bounded resource probe, not a calibration pilot.
Full native image protobuf messages and metadata are retained at the actual
producer cadence. The checker decodes their pinned wire layout independently and
checks complete bytes, dimensions, hashes and stamps. Observed RGB channel values
are descriptive. Forty-eight analytically projected visible checker-cell centers
must have the expected alternating neutral/blue classes, including the pinned
OBJLoader UV reversal. This rejects a uniformly white texture fallback without
inventing a calibrated color-error margin. Rendered sensor output is not proof of
a GPUI viewport or hardware-native rendering.
The STL's independently projected image silhouette is also observed; its native
untextured material appearance is descriptive, not a photometric acceptance target.

The entire input project is copied into the task output, then moved inside the
container. Its old location is absent; the original host fixture root is not mounted
or accessible. Only the relocated package parent appears in the declared resource
paths. Before/after complete content hashes, mount inventory, native loader paths,
expanded descriptions and actual rendering jointly establish relocation. The
capture's read-only `/source` mount contains scripts only, not a hidden asset copy.

The nested transform probe explicitly makes both outer and nested models static.
Its independent quarter-turn composition predicts link `(3,9,1.2)` and visual
`(2.75,9,1.45)` in world meters. A 1e-12 m arithmetic guard covers double-precision
composition (fewer than 100 operations on coordinates below 10 m); it is not a
physical fidelity tolerance. A development capture omitted the nested static flag,
observed falling motion, and failed this oracle; that complete attempt is retained.
Runtime creation/removal uses upstream UserCommands but acceptance requires actual
before/after native entity IDs, child absence and preservation of unrelated entities.

Negative cases deliberately delete the mesh, MTL or PNG, or propose a planar URDF
joint outside the accepted subset. The resource checker names the unresolved link
or unsupported joint. Native parser/loader/render logs and complete rendered frames
remain available even when upstream warns and substitutes a default material.
Such fallback is a failed positive construction case, never an undisclosed success.
`valid-negative-control` means the deliberate bad input was diagnosed, not accepted.

Each attempt retains source/dirty state, generator inputs, source snapshots, package
versions, parser/loader/header and loaded-library hashes, compiled instrumentation,
commands/exits, native effective SDF/default readback, renderer logs, full ECS/image
streams and an exact artifact index. Source input SDF, parser expansion and renderer
implementation defaults are distinguished. RGB target multisample capability and
finite ground-edge/mesh-contact fidelity remain unqualified; the renderer window's
FSAA log is not treated as sensor-target readback. Original failures are never
rewritten as clean final captures. See the
[validation guide](../../docs/validation/resource-reference-2026-10-16/README.md) for the final matrix,
archive retrieval and precise implementation/capture identities.

Primary API/source references, consulted after Context7's Gazebo docs lookup:

- [Pinned Common5.9 OBJLoader](https://github.com/gazebosim/gz-common/blob/gz-common5_5.9.0/graphics/src/OBJLoader.cc): explicit normals and `(u,1-v)` texture coordinates; MTL relative texture lookup.
- [Pinned Common5.9 MeshManager](https://github.com/gazebosim/gz-common/blob/gz-common5_5.9.0/graphics/src/MeshManager.cc): loader selection. `GZ_MESH_FORCE_ASSIMP` is explicitly unset and recorded.
- [Pinned Sim8.15 UserCommands](https://github.com/gazebosim/gz-sim/blob/gz-sim8_8.15.0/src/systems/user_commands/UserCommands.cc): asynchronous create/remove acknowledgment and supported request fields. Actual state observation is still required.

Installed pinned headers and actual binaries take precedence over generic documentation.
