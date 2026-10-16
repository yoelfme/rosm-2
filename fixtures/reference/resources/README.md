# Project-owned resource subset

`project/` contains the deterministic source fixture, exact 100,000-triangle STL
and OBJ, MTL, complete 2048×2048 PNG, Xacro include/macros/parameters, and SDF1.9
relative/package worlds. `project/assets.json` binds every source asset; the CC0
license and generation provenance are included. Regenerate into a new empty
directory with `python3 scripts/resource-reference/generate.py --output NEW`.

The [reference workflow](../../../scripts/resource-reference/README.md) performs
actual upstream Xacro/URDF expansion after relocation, preserving both expanded
URDF variants, converted/effective SDF, parser/loader identity and every resource
byte in the immutable capture. Expanded relative descriptions live beside their
`meshes/` directory in that relocated package; package descriptions resolve from
the captured package parent. They require the full source resource set.

Construction is separate from calibration or native product qualification.
