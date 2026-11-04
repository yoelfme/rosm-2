# Unsigned ROS development assembly

Issue #33 adds a native `rosm` **development manifest launcher**, the existing
`rosm-supervisor` binary, and a separately versioned Jazzy/Python 3.12 payload.
This is the early G1 relocation seam. It is not the finished owned-run CLI,
installer, GPUI application or a signed release. `rosm exec` replaces itself
with the selected command; owner-loss cleanup and protocol supervision remain
in `rosm-supervisor`. Wiring general project/run commands through that supervisor
and the future GPUI selection flow remains later implementation.

The assembler reuses an already installed closure matching
`runtime-inputs/ros/pixi.lock`. It does not resolve packages or change the source
prefix, global Python, Homebrew, shell files or developer-tool selection. The
output separates `ROSM.app` and `payloads/ros-jazzy-py312-dev1`; no Harmonic
payload is selected, copied or needed. The .app directory is a packaging shell
for the native CLI, not a Finder-launchable GUI.

```sh
cargo build --locked --release --bins
python3 scripts/packaging/assemble-ros.py \
  --prefix /absolute/existing/locked/ROS/prefix \
  --binary-dir target/release --output /absolute/new/assembly
python3 scripts/packaging/check-ros-matrix.py \
  --assembly /absolute/new/assembly --output /absolute/new/evidence \
  --user-app "$HOME/Applications/ROSM-2-Phase1-33.app" \
  --user-payload-root "$HOME/Library/Application Support/ROSM-2/phase1-33/runtimes"
python3 scripts/packaging/audit-ros-artifact.py \
  --assembly /absolute/new/assembly --output /absolute/new/macho-audit
```

For the stronger no-fallback check, add repeatable `--deny-prefix <path>` flags
and `--denied-probe <existing-file-under-a-denied-prefix>` to the matrix command.
The captured check denies the original native-feasibility worktree,
`/opt/homebrew`, `/usr/local` and `/Library/Frameworks/Python.framework`.
It first proves a real read of the old ROS resource is rejected, then launches
the probe and upstream program under that same process-local policy in both
relocated layouts. The parent and original installations are unchanged.
This uses the host's deprecated `sandbox-exec` tool as a development experiment;
it is not a product sandbox design or a replacement for clean-machine testing.

The matrix refuses existing destinations. It moves the same app and payload
through the actual user installation locations and a separate path containing
spaces and non-ASCII text, then returns both artifacts to the assembly directory.
It runs under the **same OS user** throughout. A different user's path shape is
covered; an actual second-user account and its permissions are not qualified.
Only new task-owned directories are created. Empty task directories may remain
after the artifacts return.

The release manifest selects distinct app/payload versions and SHA-256 content
indexes. Both indexes include every file, file mode and symlink target. The
native launcher rejects missing/extra/changed files and escaping symlinks before
creating state or starting Python. This is integrity checking of an explicitly
unsigned development selection, not signature authentication or a sandbox
against concurrent malicious writes. A damaged closure is restored from the
exact assembly inputs, never silently replaced with another installation.

Assembly replaces absolute Python entrypoint shebangs and existing Conda
shell/Python trampolines with relative, space-safe trampolines invoking the
selected Python with `-I -B`. Three audited native re-export paths are changed to adjacent `@loader_path`
dependencies, then only those copied libraries receive development ad-hoc
signatures before hashing. This is not Developer ID signing.
One upstream CMake line is changed: `rosidl_adapt_interfaces.cmake` reads its
`.idls` path list with `ENCODING UTF-8`, so a non-ASCII build path stays one
list item (#295).
Original Python bodies remain byte-identical;
`rosm-provenance/repairs.json` records before/after/body hashes. The package
metadata, exact lock and input file index retain binary and package provenance.
The application manifest and artifact indexes are finalized after these changes.
Nothing is repaired at launch, and the matrix verifies the unchanged content
identities after all launches and after restoring deliberate negative controls.

The native launcher clears the inherited environment, binds ROS/ament discovery
to the payload, uses localhost Fast DDS domain 83, and creates a fresh state
HOME/log directory. This fixed domain is a development harness choice, not the
future product's domain selection API. Python diagnostic invocations explicitly
use `-I -B`. The upstream `ros2 run demo_nodes_py talker` source and Python bodies
are unchanged; the test sends SIGINT only to its own process group and checks
both launcher and program exit. This does not substitute for the supervisor's
owner-loss tests. Ambient Python/Conda/ROS/loader paths are deliberately poisoned
in the matrix and excluded from the selected launch environment.

`selected-launch.json` captures the manifest digest, exact executable, argv,
cwd and non-secret environment. The probe records real imported modules, loaded
Mach-O images, Python ABI, rclpy/RMW versions, ament package/resource resolution
and resource hash. Original dyld diagnostics, upstream stdout/stderr, process
commands and final process absence are retained. No physics or ROS behavior is
implemented in the probe. The static audit records all Mach-O load commands and
residual original-prefix strings, including build/setup tools and compiled resource defaults outside this
runtime smoke's qualification. Those strings are retained for bounded follow-up;
their presence is not automatically classified as harmless.

The native matrix is explicit rather than part of ordinary cross-platform
`cargo test`: it requires the pinned macOS closure and moves task-owned native
artifacts. Missing prerequisites are failures, never implicit passes. The small
portable Cargo test checks the public missing-manifest diagnostic.

Developer ID, notarization, Gatekeeper/quarantine, actual cross-user execution,
clean machines without the original environment, two stable macOS majors,
complete license/SBOM review, arbitrary commands in
the dependency closure, and full project resolution remain unqualified. The
macOS host's measured build is evidence, not a declared support floor.

## Custom interface after relocation

`scripts/packaging/check-custom-interface.py` moves an assembly to a different
user path, a path with spaces and a non-ASCII path. In each location it builds
a fresh message package with the payload's colcon and the CLT/SDK, then loads
and exchanges it between two relocated host processes. Run it through
`ROSM_ROS_ASSEMBLY=/absolute/assembly cargo test --locked -p rosm-runtime
--test packaging_contract -- --ignored`. The non-ASCII case builds from a
non-ASCII workspace. See the
[#292 evidence](../validation/custom-interface-relocation-2026-11-03/README.md)
and the [#295 evidence](../validation/custom-interface-nonascii-workspace-2026-11-04/README.md).
