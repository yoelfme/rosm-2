# Unsigned custom-interface loading after relocation

Issue [#292](https://github.com/yoelfme/rosm-2/issues/292), part of
[#20](https://github.com/yoelfme/rosm-2/issues/20). This is unsigned
development evidence. It does not pass G1 or any other release gate.
The signed proof stays with [#35](https://github.com/yoelfme/rosm-2/issues/35).

Base revision: `f66b37d` (origin/main). Host: Apple M4 Max, macOS 27.0.1
(26A434), arm64, CLT 27.0.0.0.1788430756, SDK 27.0 at
`/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk`, Apple clang 21.0.0,
Rust 1.93.0. The full host record is `host.txt` in the archive.

## What the check does

`scripts/packaging/check-custom-interface.py` uses an assembly from
`assemble-ros.py` (the #33 layout). For each case it:

1. Moves `ROSM.app` and `payloads/` to a new location.
2. Confirms that the payload has no package and no ament index entry named
   `rosm_relocated_interfaces`. ROSM-2 does not bundle this interface.
3. Writes a fresh package with `msg/Probe.msg`
   (`string text`, `int32 sequence`, `float64[] values`).
4. Builds it through the relocated launcher:
   `rosm exec python -I -B custom-interface-host.py build ...`. The host runs
   the payload's `colcon`, `cmake` and Python with the same arguments as
   `rosm-workspace` `build_preview`. The compiler and SDK come from the CLT.
5. Keeps the SHA-256 of every input file and every installed output file
   (`hashes.json`), and audits all installed Mach-O load paths
   (`macho-audit.json`).
6. Starts a listener and a talker as two separate `rosm exec python`
   processes. The talker publishes `Probe`. The listener must receive the
   same field values. Both processes record the loaded type-support images.

The `rosm` launcher verifies the app and payload digests before each start.
It clears the environment and selects no overlay. The host script therefore
restarts the same payload Python once with `AMENT_PREFIX_PATH` and
`DYLD_LIBRARY_PATH` for the overlay, the same variables that
`context::resolve` sets for a workspace overlay. dyld reads
`DYLD_LIBRARY_PATH` only at process start, so a change inside the running
process is not sufficient (see run-2 below).

The recorded run used `sandbox-exec` to deny reads under the original
native-feasibility prefix, `/opt/homebrew`, `/usr/local` and
`/Library/Frameworks/Python.framework`. A real read of an original ROS
resource failed first with `Operation not permitted`. This is the same
bounded experiment as #33, not a product sandbox.

## Results (run-5)

| Case | App and payload location | Workspace | Build | Load and exchange |
| --- | --- | --- | --- | --- |
| different-user-path | `Users/rosm-other/Applications/ROSM.app`, `Users/rosm-other/Library/ApplicationSupport/ROSM/payloads` | `Users/rosm-other/ros-work/custom-ws` | pass | pass |
| path-with-spaces | `Users/rosm other/Applications/ROSM 2.app`, `Users/rosm other/Library/Application Support/ROSM 2/payloads` | `Users/rosm other/ROS work/custom ws` | pass | pass |
| non-ascii-path | `Users/usuario-josé/Applications/ROSM-aplicación.app`, `Users/usuario-josé/Library/Soporte-de-aplicaciones/ROSM-ñandú/payloads` | `ascii-workspace/custom-ws` | pass | pass |
| non-ascii-workspace-build (recorded, not asserted) | same as non-ascii-path | `Users/usuario-josé/trabajo-ROS/espacio-ñ` | **fail** | not run |

All paths are below the run directory, under the same OS user. No second
OS account was used (`real_other_os_user: false`).

In each passing case the listener received
`{text: "relocated custom interface", sequence: 292, values: [1.5, -2.25]}`.
Both processes loaded the five generated libraries
(`rosidl_generator_c`, `rosidl_typesupport_c`, `rosidl_typesupport_fastrtps_c`,
`rosidl_typesupport_introspection_c`, `rosidl_generator_py`) and the Python
extension from the case's own install tree. No loaded image was outside the
selected payload, the overlay or the macOS system. No absolute install-name,
dependency or `LC_RPATH` path in an installed Mach-O pointed outside the
relocated payload, the overlay or the system. The audit does not resolve
`@rpath` entries; the live load proves them.
CMake recorded the payload's `cmake`, Python, `ament_cmake` and
`rosidl_default_generators` at the relocated location.

Output hashes differ per case because the build embeds the case path. The
input tree hash is the same in all cases:
`682d0371d6eef5cef8e697e9f056145bd82f1b44384f2189fe94b6894a9ea750`.

Negative controls, both with output kept:

- A `.msg` with the field type `strng` fails the build in
  `rosidl_adapter` (`Error processing 'strng text'`). No generated type
  support is installed.
- A load with the overlay on `sys.path` but without the overlay environment
  fails: `Library not loaded: @rpath/librosm_relocated_interfaces__rosidl_generator_py.dylib`,
  then `UnsupportedTypeSupport`. The control does not reach the exchange.

| Artifact | SHA-256 |
| --- | --- |
| App content index | `402d95eb24b05ad422c005f8cb5eafd6bee07c00dd61ac2c891b4a4bcc2328d1` |
| ROS payload content index | `dde1fa56164b420d5b3349fb1e42952c4ff434d5a8da257c8d94ada557f3f8ce` |
| Runtime lock | `0cf97732be71b0c4801bf9317b783073d28ebd4de5b6823ea6248801a026f16b` |
| `check-custom-interface.py` | `a84af0bf5384fc6cbfece46f40a2c726b74b1c5ad0f4c54799c638560167d4a4` |
| `custom-interface-host.py` | `174f7588c669f8b35a30bdfb786ef4a3d62b5e87325d7712e93e98db9fee52b4` |

The payload index differs from the #33 index `7132fced…` because this is a
new assembly from the same lock. The development ad-hoc signatures on the
three repaired libraries are not byte-reproducible.

## Known limit: non-ASCII workspace path

A workspace whose build directory contains non-ASCII text does not build.
`share/rosidl_adapter/cmake/rosidl_adapt_interfaces.cmake` line 61 reads the
`.idls` list with `file(STRINGS ...)` and no `ENCODING UTF-8`. CMake stops the
string at the first non-ASCII byte (`.../Users/usuario-jos`), then
`rosidl_generate_interfaces.cmake:234` fails with `list index: 1 out of range`.
The `.idls` file itself is correct UTF-8. This is an upstream ROS limit, not a
relocation defect: the host at the non-ASCII location builds and loads an
interface from an ASCII workspace. A bounded assembly-time repair of that file
is possible but is not part of this change.

## Failed attempts (kept in the archive)

- run-1: the harness compared `/tmp` and `/private/tmp` spellings of the same
  path. The build had passed.
- run-2: the first load set `DYLD_LIBRARY_PATH` inside the running process.
  dyld did not use it; the generated extension could not load. The host now
  restarts the payload Python with the overlay environment.
- run-3: the non-ASCII workspace build failed as described above.
- run-4: the harness compared an unnormalized `../` workspace path. The
  exchange had passed.
- run-5: final sandboxed run, all assertions passed.
- run-6-cargo-ignored-test: the ignored Cargo test, not sandboxed, all
  assertions passed with the same script hashes.

`attempts.tar.gz` holds 390 files: the five runs, the Cargo test run, the
assembly record and `host.txt`. Build trees and install trees are not in the
archive; their file hashes are in each case's `hashes.json`. `archive-index.json`
records the byte count and SHA-256 of each member. The archive was read back
and checked against that index.

## Reproduction

From the repository root, with the locked native prefix available:

```sh
cargo build --locked --release -p rosm-runtime --bins
python3 scripts/packaging/assemble-ros.py \
  --prefix /Users/yoel/Code/side-projects/rosm-2/.worktrees/native-feasibility/experiments/native-feasibility/.pixi/envs/default \
  --binary-dir "$CARGO_TARGET_DIR/release" --output /absolute/new/assembly
NF=/Users/yoel/Code/side-projects/rosm-2/.worktrees/native-feasibility
python3 scripts/packaging/check-custom-interface.py \
  --assembly /absolute/new/assembly --output /absolute/new/evidence \
  --deny-prefix "$NF" --deny-prefix /opt/homebrew --deny-prefix /usr/local \
  --deny-prefix /Library/Frameworks/Python.framework \
  --denied-probe "$NF/experiments/native-feasibility/.pixi/envs/default/share/demo_nodes_py/package.xml"
ROSM_ROS_ASSEMBLY=/absolute/new/assembly cargo test --locked -p rosm-runtime \
  --test packaging_contract -- --ignored --nocapture
```

Use an ASCII output directory without spaces. Otherwise the
different-user-path case does not isolate its property, and the ASCII
workspace of the non-ASCII case is not ASCII.

The ignored test runs the check without the sandbox and keeps its evidence
under `target/custom-interface-evidence/`. A missing assembly fails the test.

## Limits

No Developer ID, notarization, entitlements, second OS account, clean machine
or second macOS version. The `rosm` launcher has no overlay selection; the
host script supplies it. The product workspace path (`rosm-workspace`) was not
run from the relocated app. Only a message was tested; services and actions
were not. Domain 83 and localhost discovery are the #33 launcher defaults.
