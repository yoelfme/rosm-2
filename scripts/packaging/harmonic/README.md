# Development Harmonic relocation probe

Issue #34 packages the pinned native Harmonic closure separately from ROS. This
is a bounded **development manifest entrypoint**, not the shipped owned-run CLI
or supervisor. It does not qualify signing, installation, another macOS/user,
P1/P2 fidelity, performance, bridge integration, or owner-loss cleanup.

`assemble.py` clones the input using APFS copy-on-write and repairs only the
copy. It records every upstream file identity, package/lock identity, repair and
host toolchain. The immutable payload has an independent version and digest.
Package build-test files are excluded after recording their source identities;
the full audit also repairs an Ogre1 plugin search path and an SVG loader's
build-directory identity even though the bounded Ogre2 workload does not use them.
`launch.py` verifies that selection before and after a bounded run. It supplies
only selected plugin/resource paths and private HOME/cache/temp directories.
The actual native Ruby/Gazebo/DART/Ogre implementations run unchanged except for
the recorded assembly repairs; the observer reads their transport messages.

The project-authored world contains DART dynamics, an OBJ/MTL/PNG checker target,
and RGB/depth cameras at 640×480 and 15 Hz. This is a relocation resource probe,
not an alternate reference profile. The check requires the checker in RGB,
finite target depth, a falling body, advancing clock, loaded native plugins,
selected shader/model resources, and clean process exits. Original warnings are
retained; a successful command alone cannot pass the probe.

Use the read-only prefix installed from `runtime-inputs/harmonic/pixi.lock`.
`HARMONIC_PREFIX`, `ASSEMBLY`, and `EVIDENCE` below are task-local variables.
Both output paths must be new and outside the checkout, because the matrix
**denies the entire source checkout**, Homebrew, `/usr/local`, and global Python
to the child. The explicit read-denial control must fail before the run proceeds.

```sh
HARMONIC_PREFIX=/absolute/path/to/pinned/harmonic/prefix
ASSEMBLY=/tmp/rosm-harmonic-assembly
EVIDENCE=/tmp/rosm-harmonic-evidence
"$HARMONIC_PREFIX/bin/cmake" -S scripts/packaging/harmonic -B target/harmonic-relocation-native -G Ninja -DCMAKE_MAKE_PROGRAM="$HARMONIC_PREFIX/bin/ninja" -DCMAKE_PREFIX_PATH="$HARMONIC_PREFIX" -DPython3_EXECUTABLE="$HARMONIC_PREFIX/bin/python3.12"
"$HARMONIC_PREFIX/bin/cmake" --build target/harmonic-relocation-native
python3 scripts/packaging/harmonic/assemble.py --prefix "$HARMONIC_PREFIX" --observer target/harmonic-relocation-native/relocation-observer --output "$ASSEMBLY"
python3 scripts/packaging/harmonic/matrix.py --assembly "$ASSEMBLY" --output "$EVIDENCE" --deny-source "$(git rev-parse --show-toplevel)" --denied-probe "$(git rev-parse --show-toplevel)/SPEC.md" --user-payload-root "$HOME/Library/Application Support/ROSM/runtimes"
python3 scripts/packaging/harmonic/audit.py --assembly "$ASSEMBLY" --output "$EVIDENCE/macho-audit"
python3 scripts/packaging/harmonic/negative.py --assembly "$ASSEMBLY" --output "$EVIDENCE/negative"
```

If using a worktree, `--deny-source` must name the **main repository root** so
historical development prefixes and sibling worktrees are denied too. The
matrix moves the same artifact between Application Support and a second root
containing spaces and `José`, then returns it to the assembly directory even on
failure. This is a path variation under one account, not a second-user result.
The negative controls clone into their own new directory and reject a deleted
mesh or corrupt texture before native launch; the selected input stays intact.

Gazebo's Ogre constructor appends `OGRE2_RESOURCE_PATH` after its compiled
original-prefix default. A denied original directory throws before the selected
path is tried. The assembler validates and empties exactly that pinned default
string in the copied renderer, then applies an unsigned development ad-hoc
signature. This is an explicit packaging repair, not a runtime fallback. All
repairs precede the final index and future Developer ID signing.

Full product integration must use the accepted common manifest/resolution,
supervisor, and diagnostics contracts. No independent product runtime or public
CLI compatibility is promised by these experimental scripts.
