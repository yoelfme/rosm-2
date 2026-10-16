# Native dependency inputs

The ROS and Harmonic directories preserve the exact Pixi manifests and locks from
the accepted native experiment at `08d7999828e10db46d5f4c305de04a9326ad68ee`.
[provenance.json](provenance.json) records their source paths and SHA-256 digests.
The experiment names and activation settings are deliberately unchanged to retain
byte-level provenance. They are engineering inputs, not installation defaults or
qualified distributable payloads.

Keep these closures in separate processes and environments. Never merge them
into the GUI or substitute a system Python interpreter for a selected ROS runtime.
The production packaging track must review these inputs, assemble the final layout,
apply loader/resource fixes before signing, and qualify generated type support.
Updating either input requires explicit provenance and affected behavior checks.

Run `python3 scripts/check-inputs.py` to verify the compiler selection and native
input hashes. This check does not install anything or change global settings.
