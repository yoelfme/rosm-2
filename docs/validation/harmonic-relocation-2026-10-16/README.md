# Native Harmonic development relocation evidence

Issue [#34](https://github.com/yoelfme/rosm-2/issues/34) is verified at its unsigned
Harmonic artifact and native discovery seam. This is not a G1, installer, signed
release, app/CLI ownership, P1/P2 fidelity, or performance qualification.

The final artifact was assembled from clean implementation revision
`9f96b55a2cef5e79b0dbe9f09c5ce26dbc73aad2`, following the original source commit
`6e97c092bbf6872b4201456caf41ba435b6b575b`. Both contain integration `0afa702`.
The assembly records the empty Git status, rebuilt native observer, exact
commands, source file index, package inventory, lock and toolchain output.
The final branch also merges integration `b29ee8e`; `integration-checks.json`
confirms the packaging sources, fixtures and Harmonic lock are identical to the
measured revision and the portable checks still pass. The unchanged accepted
specification, distribution/runtime contracts and ADR remain the authority.

The host was an Apple M4 Max on macOS 27.0.1 (26A434), using Apple clang 21.0.0
and CLT SDK 27.0. The independent 267-package Harmonic closure includes
Gazebo Sim 8.10.0, Physics 7.5.0, Rendering/Sensors 8.2.2, DART 6.19.5,
OgreNext 2.3.3, Python 3.12.15 and Ruby 3.4. These host versions do not define
the eventual release support floor.

## Artifact and observed behavior

| Identity | Value |
| --- | --- |
| Payload | `harmonic-8.10-dev1` |
| SHA-256 of immutable content index | `b1f6c479822cc94e6b4867265ab4adc20e3d01e1c8e9858b49db1b7a788a924c` |
| Harmonic lock SHA-256 | `d625d4a63d398a1f96b42758c06fbce03faa80845baa7aac0eb924568afde579` |
| Indexed files/symlinks | 54,622 |
| Native Mach-O images / arm64-capable | 2,130 / 2,130 |
| Non-system absolute load-command paths | 0 |

The same final artifact ran the project-authored world from:

- `/Users/yoel/Library/Application Support/ROSM-2/phase1-34/runtimes/harmonic-8.10-dev1`;
- `/private/tmp/rosm-phase1-34-final-2/matrix/Otro usuario José/Library/Application Support/ROSM/runtimes/harmonic-8.10-dev1`.

The entrypoint verifies the complete selected file set, hashes, modes and
contained symlinks before and after execution. Both native cases require real
advancing clock, a DART-simulated falling body, 640×480 RGB and float-depth
messages, the declared mesh's red checker texture, and finite depth near the
2.75 m front face. The camera update rate is 15 Hz. This small world is explicitly
a relocation resource probe; it does not replace any reference profile.

`summary.json` records the final per-case observations. The first raw clock/image protobufs,
full message descriptions, RGB PPM images, complete sample CSVs, process output,
loader traces, selected environment, private renderer logs and shader compilation
messages are retained in the archive. Native plugin image names carry their
actual versions; no ROS libraries were observed in the simulator process.

Both cases use `sandbox-exec` to deny reads beneath the **entire main repository**
(including both original native prefixes and every sibling worktree), Homebrew,
`/usr/local`, and the global Python framework. A real read of the original
`SPEC.md` first fails with `Operation not permitted` under that same policy.
This is stronger than clearing environment variables or observing loaded images
alone: required native resources must work while the source checkout is
inaccessible. No original directory was renamed or altered.

The launcher clears ambient activation/resource/loader variables and gives each
run its own HOME, cache, temporary files and transport partition. The policy also
denies writes to the real user's shared `.gz`, `.ignition` and Gazebo cache
locations. The actual Ogre log is beneath the run's private HOME. Server exit
and normal observer SIGINT exit are both zero, observed child PIDs are absent,
and the final content index remains unchanged. The separate interruption control
on candidate 4 delivered SIGTERM to the development launcher and verified both
recorded children were absent; this is not owner-loss supervision qualification.

Missing declared mesh and corrupt texture controls reject before native state
creation. A separate native loader probe explicitly loads all five libraries
whose load commands were repaired, with original-prefix denial still active.
Its 620 captured images all resolve from the selected payload or macOS system
libraries. Static audit and explicit loads cover repairs outside the ordinary
Ogre2 sensor workload without claiming those libraries' full feature sets.

## Original failures and assembly repairs

The unmodified copied `gz` command first exited 255 because its hard-coded Ruby
command-discovery directories still named the original prefix. Assembly makes
`gz` discovery relative and selects the bundled command modules through RUBYLIB.
The original command output is retained in `red-raw-command/`.

The first assembled native case loaded DART and the sensor system but failed
Ogre initialization, then the upstream Sensors thread segfaulted. Ogre appends
`OGRE2_RESOURCE_PATH` after its compiled original-prefix default; its directory
check throws when that original directory is denied, before the selected path
is tried. Assembly validates and empties that one pinned binary default string,
then uses the explicitly selected plugin directory. No runtime repair or latent
fallback to the development prefix is used. The original crash and Ogre log
remain in `matrix-1`.

The next native run exercised physics, Metal and full sensor messages, but the
checker assertion failed: the initial project-authored OBJ had no vertex
normals, producing a white material. The native Ogre diagnostic and actual white
RGB observation are preserved in `matrix-2`. Adding the declared face normals
made the original texture observable; no placeholder geometry or relaxed
texture assertion was substituted. Both paths then passed in `matrix-3`.

The complete closure audit subsequently found 44 absolute RPATH entries in
MUMPS package-test executables, one original-prefix RPATH in Ogre1 OctreeZone,
and one build-directory SVG loader identity. The final assembly records and
excludes the 85 files in `etc/conda/test-files` (including 22 native test images),
repairs the Ogre search path and SVG identity, and retains all source identities.
The three Conda re-export shims also use adjacent loader-relative dependencies.
Only copied libraries receive development ad-hoc signatures after repair;
all changes precede the final index and future identity signing.

The first audit harness also encountered a Java class file sharing the Mach-O
fat magic bytes. Its original `otool` diagnostic is retained; the corrected
parser validates the fat architecture count. An independent `lipo -archs`
inspection confirms all 2,130 final native images support arm64.

The five candidate source indexes are identical, with SHA-256
`0efee536aba2c9e7448a591b3773a5c6a1f9738f6c59456b19c5787c3c11bc26`.
All repairs and removals occur in task-owned APFS clones. The original pinned
closure, historical environments and global settings remain untouched.

Original upstream warnings are preserved, including Metal standard-library
resource lookup exceptions followed by successful native shader compilation,
material-name warnings, and visibility-mask warnings. The required checker,
depth and shader outputs are observed under denial; these diagnostics are not
erased or reported as a warning-free renderer run.

## Reproduction and evidence

The [development probe instructions](../../../scripts/packaging/harmonic/README.md)
show the full commands. The actual final run used:

```sh
HARMONIC_PREFIX=/Users/yoel/Code/side-projects/rosm-2/.worktrees/native-feasibility/experiments/native-graphics/.pixi/envs/default
"$HARMONIC_PREFIX/bin/cmake" -S scripts/packaging/harmonic -B target/harmonic-relocation-native -G Ninja -DCMAKE_MAKE_PROGRAM="$HARMONIC_PREFIX/bin/ninja" -DCMAKE_PREFIX_PATH="$HARMONIC_PREFIX" -DPython3_EXECUTABLE="$HARMONIC_PREFIX/bin/python3.12"
"$HARMONIC_PREFIX/bin/cmake" --build target/harmonic-relocation-native --clean-first
python3 scripts/packaging/harmonic/assemble.py --prefix "$HARMONIC_PREFIX" --observer target/harmonic-relocation-native/relocation-observer --output /absolute/new/assembly
python3 scripts/packaging/harmonic/matrix.py --assembly /absolute/new/assembly --output /absolute/new/evidence --deny-source /Users/yoel/Code/side-projects/rosm-2 --denied-probe /Users/yoel/Code/side-projects/rosm-2/SPEC.md --user-payload-root "$HOME/Library/Application Support/ROSM-2/phase1-34/runtimes" --case native
python3 scripts/packaging/harmonic/audit.py --assembly /absolute/new/assembly --output /absolute/new/audit
python3 scripts/packaging/harmonic/negative.py --assembly /absolute/new/assembly --output /absolute/new/negative
```

Use new output directories. The final audit and negative controls read an APFS
clone with the identical artifact index while the path matrix moved the original;
they did not race against a moving path. Earlier candidate 4 also ran
`gz sim --versions` from both locations; final native logs and loaded filenames
retain the effective versions for the final bytes. The C++ observer was rebuilt
with `-Wall -Wextra -Werror`. Python syntax, fixture regeneration, input checker,
Cargo formatting and whitespace checks passed. No Rust implementation changed
in this ticket; the native relocation checks above are the relevant runtime gates.

`attempts.tar.gz` contains all original successful and failed observations,
assembly manifests/indexes/repairs, full load commands, package identities,
architecture/loader controls, exact argv and upstream source references.
`archive-index.json` records every member's size and SHA-256; `archive-audit.json`
records a complete read-back comparison. The final local artifact remains at
`/tmp/rosm-phase1-34-qualified-final` for follow-on signing work. Its digest
identifies content, not a compressed installer or authenticated release.

## Limits and remaining qualification

The audit inventories 1,278 files with remaining original-prefix strings outside
package metadata/provenance. They are not automatically classified as harmless.
The denied-origin cases prove the declared DART/Ogre2/sensor/world resources and
explicit repaired-library loads. Arbitrary compiler, package-manager, GUI,
codec, TLS and other unused resource workflows remain unqualified; required
workflows added to the product need their own bounded probes.

This development manifest launcher is not the shipped owned-run CLI. Shared
GPUI/CLI manifest resolution, supervisor and diagnostics integration remains
under the accepted product contract. The unsigned file hashes detect unexpected
content but do not authenticate a release or prevent concurrent malicious writes.
No Developer ID, notarization, Gatekeeper, clean-machine, actual second account,
two-stable-OS, full license/SBOM review, ROS bridge, reference fidelity or
performance pass is claimed.

The compiled-default behavior is grounded in the pinned
[Ogre2 renderer source](https://github.com/gazebosim/gz-rendering/blob/gz-rendering8_8.2.2/ogre2/src/Ogre2RenderEngine.cc)
and its [filesystem helper](https://github.com/gazebosim/gz-common/blob/gz-common5_5.7.1/src/Filesystem.cc),
then tested against the actual native payload with the original directories
denied. The host's `sandbox-exec` is used only for this bounded development
experiment, not as the product's security mechanism.
