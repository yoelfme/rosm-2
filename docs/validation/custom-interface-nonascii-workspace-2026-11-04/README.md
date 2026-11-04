# Custom interface build from a non-ASCII workspace path

Issue [#295](https://github.com/yoelfme/rosm-2/issues/295), part of
[#20](https://github.com/yoelfme/rosm-2/issues/20). Found by #292. This is
unsigned development evidence. It does not pass G1 or any other release gate.
It adds to the [#292 evidence](../custom-interface-relocation-2026-11-03/README.md)
and does not change it.

Base revision: `155799a` (origin/main). Host: Apple M4 Max, macOS 27.0.1
(26A434), arm64, CLT 27.0.0.0.1788430756, SDK 27.0, Apple clang 21.0.0,
Rust 1.93.0, payload CMake 3.31.8. The full host record is `host.txt` in the
archive.

## Cause

`share/rosidl_adapter/cmake/rosidl_adapt_interfaces.cmake` line 61 reads the
list of generated `.idl` files:

```cmake
file(STRINGS "${idl_output}" idl_tuples)
```

Each line is `<absolute build path>:<relative path>`. Without `ENCODING`,
`file(STRINGS)` parses "a list of ASCII strings" (CMake `file` help). A
non-ASCII byte ends a string, and the next ASCII byte starts a new one. A UTF-8
build path such as `.../usuario-josé/...` therefore becomes two list items.
`rosidl_generate_interfaces.cmake:234` then splits the first item on `:` and
fails with `list index: 1 out of range`. The `.idls` file itself is correct
UTF-8; the Python writer is not the cause.

The payload CMake shows this in isolation (`repro/` in the archive):

```text
without ENCODING: 2 item(s): [/x/usuario-jos;/y:rel/Probe.idl]
with ENCODING UTF-8: 1 item(s): [/x/usuario-josé/y:rel/Probe.idl]
```

No other `file(STRINGS)` call in the ROS CMake modules of the payload reads a
path list. The others read version headers.

## Repair

`scripts/packaging/assemble-ros.py` adds `ENCODING UTF-8` to that one line in
the assembled copy. The source prefix is not changed. The step stops if the
upstream line does not occur exactly once. It records the repair in
`rosm-provenance/repairs.json` with its reason and hashes:

| Field | Value |
| --- | --- |
| kind | `utf8-rosidl-adapter-idl-list` |
| before SHA-256 | `dc2d5149eeae76122de1e027335748691169cdbfcfabb9b1be2b3a48265b9e52` |
| after SHA-256 | `5e21489ae93f1d6013e36baa1a14dbcf41155801117d7fabd2cb47295358c5a9` |

The repair is applied before the artifact index is written, so the launcher
digest check covers the repaired file. Nothing is repaired at launch.

## Check change

`scripts/packaging/check-custom-interface.py` now builds the non-ASCII case
from `Users/usuario-josé/trabajo-ROS/espacio-ñ`. The earlier ASCII workspace
and the recorded, not asserted, observation are removed. The case asserts the
build, the Mach-O audit, the toolchain, and the exchange, as the other cases
do.

## Results

New assembly from the same lock. run-1 used the #292 sandbox (original prefix,
`/opt/homebrew`, `/usr/local` and `Python.framework` denied; the denial
control failed with `Operation not permitted`). run-2 is the ignored Cargo
test, not sandboxed, with the same script hashes.

| Case | Workspace | run-1 | run-2 |
| --- | --- | --- | --- |
| different-user-path | `Users/rosm-other/ros-work/custom-ws` | pass | pass |
| path-with-spaces | `Users/rosm other/ROS work/custom ws` | pass | pass |
| non-ascii-path | `Users/usuario-josé/trabajo-ROS/espacio-ñ` | pass | pass |
| negative-controls | `negative-controls/broken ws` | pass | pass |

In the non-ASCII case the build directory and the `.idls` file contain the
UTF-8 path. The listener received
`{text: "relocated custom interface", sequence: 292, values: [1.5, -2.25]}`.
Both processes loaded the generated type support from the case's own install
tree. No loaded image and no absolute Mach-O load path was outside the
payload, the overlay or the system. CMake used the payload's `cmake`, Python,
`ament_cmake` and `rosidl_default_generators` and the CLT compilers.

The negative controls fail as before: `strng text` fails in `rosidl_adapter`,
and a load without the overlay environment fails with
`Library not loaded: @rpath/librosm_relocated_interfaces__rosidl_generator_py.dylib`.
The failure without the repair is kept in the #292 archive (run-3, run-5).

| Artifact | SHA-256 |
| --- | --- |
| App content index | `abc463acc0b344e5e26a30d7b29125cc2aa67f385c7795ea14a9bbc1e5fd8ddb` |
| ROS payload content index | `e83f0405fbc41cb747a217fc7c3bfe3ea584b15c07c88a47ef11ecf44934c0bc` |
| Runtime lock | `0cf97732be71b0c4801bf9317b783073d28ebd4de5b6823ea6248801a026f16b` |
| `check-custom-interface.py` | `1c79713abde6dcb50fa366be1cc1cc385e36d0ef64227077fff73ff00f4ad346` |
| `custom-interface-host.py` | `174f7588c669f8b35a30bdfb786ef4a3d62b5e87325d7712e93e98db9fee52b4` |
| Input tree (all cases) | `682d0371d6eef5cef8e697e9f056145bd82f1b44384f2189fe94b6894a9ea750` |

The payload index differs from #292 because the assembly now has one more
repair and new development ad-hoc signatures.

## Archive

`attempts.tar.gz` holds 247 files: `host.txt`, the assembly record with
`repairs.json`, the CMake repro, run-1 and run-2 with console output. Build and
install trees are not in the archive; their file hashes are in each case's
`hashes.json`. `archive-index.json` records the byte count and SHA-256 of each
member. The archive was read back and checked against that index. There were
no failed attempts.

## Reproduction

Use the [#292 reproduction](../custom-interface-relocation-2026-11-03/README.md#reproduction)
unchanged. A new assembly is needed, because the repair is made by
`assemble-ros.py`. Use an ASCII output directory without spaces, so that the
different-user-path case isolates its property. The non-ASCII case no longer
uses an ASCII workspace.

## Limits

The same limits as #292. Only the `rosidl_adapter` path list was repaired.
Only a message was built; services, actions and other packages with non-ASCII
build paths were not tested.
