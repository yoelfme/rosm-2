# Native ROS development relocation evidence

Issue [#33](https://github.com/yoelfme/rosm-2/issues/33) is verified at its unsigned
development assembly seam. This does not pass G1 or any other release gate.
The final native candidate uses implementation revision `4ea7338` and the
stronger isolation harness at `68521fd`, after integration revision `ff594ee`.
Exact source hashes are in `source-provenance.json` inside `attempts.tar.gz`.

A separate [current integration smoke](integration-smoke-2026-10-16/README.md)
records rebuilt app binaries after diagnostic recovery was integrated. Its new
app digest and bounded observations do not replace the historical matrix below.

The host was Apple Silicon/macOS 27.0.1 (26A434), Apple clang 21.0.0,
CLT SDK 27.0 and pinned Rust 1.93.0. The payload reuses the locked native
Python 3.12.15/Jazzy/rclpy 7.1.11/Fast DDS closure. The 301-package inventory,
URLs, package hashes, original file index, lock, assembly tool output and exact
launch environments are retained. No source environment or global toolchain
was changed. These host versions do not define a release support floor.

## Result and artifacts

The same final app and ROS payload ran from:

- `/Users/yoel/Applications/ROSM-2-Phase1-33.app` with the payload beneath
  `/Users/yoel/Library/Application Support/ROSM-2/phase1-33/runtimes`;
- a separate `Otro usuario José/Applications/ROSM aplicación.app` and
  `Otro usuario José/Library/Application Support/ROSM/payloads` hierarchy.

Both cases ran the real native import/resource probe and original
`ros2 run demo_nodes_py talker` Python bodies. The talker emitted real samples;
SIGINT produced exit status 0 and the observed launcher/child PIDs were absent
before the case passed. This is normal shutdown of the test-owned process
group, not a new owner-loss supervision claim.

The final probe observed 192 loaded images and 438 module origins, all from
the selected payload or macOS system libraries (plus the selected app's probe).
It resolved and read `demo_nodes_py/package.xml` through the real ament index,
recorded its content hash and selected executable paths, initialized native
Fast DDS, and published an actual `std_msgs/String`. It explicitly loaded the
three repaired native re-export shims, preventing those paths from remaining
untested behind the ordinary ROS imports.

The stronger `matrix-3-denied-prefixes` evidence ran both layouts with reads
denied to the child and descendants under the original native-feasibility
worktree (both development closures), `/opt/homebrew`, `/usr/local`, and the
global `/Library/Frameworks/Python.framework`. A real attempted read of the
original ROS package resource first failed with `Operation not permitted`,
proving the rule was active. Both native workloads then passed under the same
policy. The host's deprecated `sandbox-exec` is used only for this bounded
experiment, not as the product's security design. The source installations
were not renamed, deleted or rewritten.

The native launcher verified all 26,947 payload entries, modes and contained
symlinks before execution. Missing payload, corrupt native dependency, extra
file and missing command controls rejected the launch before state creation.
After restoring the deliberate faults, the unchanged content identity passed
again. The no-simulation assembly contains no selected Harmonic payload.

| Artifact | Version | SHA-256 of content index |
| --- | --- | --- |
| App | `0.1.0-relocation-dev1` | `2c85657e92f38a46058fede21303137e34eb713bf5a5516b26ac1aca343cb702` |
| ROS | `ros-jazzy-py312-dev1` | `7132fced73dc032969c90943dff2360994b5959a198223c51082adc32c5b8091` |

These are content-index identities, not hashes of a compressed installer.
The assembled local artifacts remain at `/tmp/rosm-phase1-33-qualified` for
follow-on signing work; the repository retains reproduction inputs, artifact
indexes and observations instead of a large third-party binary closure.
The original earlier candidate copies were removed only after their identities
and observations were captured. App and payload version strings are development
candidate labels; their exact digest pair selects these measured bytes.

## Failures preserved and repairs verified

The public missing-manifest test first failed, then passed with an actionable
selection/restore diagnostic. The initial native test had no assembled artifact
and failed explicitly. A debug-built launch hit a 30-second harness watchdog
while verifying the full closure; release-built checks used bounded 120-second
outer watchdogs. The watchdog is not a performance qualification limit. A probe
started before its assembly had finished also failed; the retry is retained
separately instead of replacing that observation.

The raw-copy upstream run produced output but failed the origin check: its
absolute shebang launched the original development Python. Assembly now repairs
72 direct Python shebangs or existing Conda trampolines into relative,
space-safe wrappers using selected Python with `-I -B`. The original Python
body hashes are preserved in each repair record.

The first whole-closure Mach-O audit then found three actual original-prefix
re-exports in `libncurses.6.dylib`, `libncursesw.6.dylib`, and
`libpython3.dylib`, despite the earlier ROS smoke passing. Assembly changes those
to adjacent `@loader_path` dependencies and applies development ad-hoc signatures
to those copied libraries before final hashing. Before/after hashes and exact
repair/signing commands are retained. No installed file is repaired at launch.
The final audit inspected 559 payload Mach-O images and found no non-system absolute
load-command paths; original-prefix/Homebrew/usr-local paths were absent.
A separate header/lipo audit confirmed native arm64 in all 559 payload images
and both app binaries. Its initial thin-only parser flagged the fat-container
`libgcc_s.1.1.dylib`; the retained lipo result confirms its arm64 slice.

The audit also inventories 391 remaining embedded prefix strings, including
build/setup metadata and compiled resource defaults. Those are not automatically
classified as harmless. The denied-prefix workload establishes independence for
this specific Python/ROS program, required imports and ament resource path;
arbitrary compiler, TLS, terminal, package-manager and other unused resource
workflows remain unqualified and need bounded package-specific follow-up in G1.

## Reproduction and retained evidence

From this worktree, with the existing pinned native prefix available:

```sh
cargo build --locked --release --bins
python3 scripts/packaging/assemble-ros.py \
  --prefix /Users/yoel/Code/side-projects/rosm-2/.worktrees/native-feasibility/experiments/native-feasibility/.pixi/envs/default \
  --binary-dir target/release --output /absolute/new/assembly
python3 scripts/packaging/check-ros-matrix.py \
  --assembly /absolute/new/assembly --output /absolute/new/evidence \
  --user-app "$HOME/Applications/ROSM-2-Phase1-33.app" \
  --user-payload-root "$HOME/Library/Application Support/ROSM-2/phase1-33/runtimes" \
  --deny-prefix /Users/yoel/Code/side-projects/rosm-2/.worktrees/native-feasibility \
  --deny-prefix /opt/homebrew --deny-prefix /usr/local \
  --deny-prefix /Library/Frameworks/Python.framework \
  --denied-probe /Users/yoel/Code/side-projects/rosm-2/.worktrees/native-feasibility/experiments/native-feasibility/.pixi/envs/default/share/demo_nodes_py/package.xml
python3 scripts/packaging/audit-ros-artifact.py \
  --assembly /absolute/new/assembly --output /absolute/new/macho-audit
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
python3 scripts/check-inputs.py
```

Use new output/state directories. All exact captured invocations are in the
archive. The portable gates above passed after merging `ff594ee`; the ordinary
Cargo suite's separate native ROS/Harmonic tests remained explicitly ignored,
while this ticket's native matrix was actually executed. `archive-index.json`
records every raw archive member's byte count and SHA-256. The archive was read
back and checked against that index. `summary.json` gives the final scoped result.

`assemblies/` retains each candidate's manifests, full artifact/source indexes,
package inventory and repair records; `matrix-*` retain loader output, actual
origins/resources, upstream stdout/stderr, process commands, launch environments,
denial control and immutable-restoration checks. `macho-audit-*` retain original
load commands and both failing/passing audits. Every failed observation above
remains in the archive.

## Limits

This app directory is a native CLI packaging shell, not a Finder GUI. The
`rosm exec` development seam replaces itself with a selected command and ships
the existing supervisor beside it; the final shared GPUI/CLI owned-run integration
is not implemented by this ticket. Manifest hashes detect unexpected files and
content but do not authenticate this unsigned selection or prevent concurrent
malicious writes. No Developer ID, notarization, Gatekeeper, actual second OS
user, two-stable-OS or clean-machine qualification is claimed. No claim is made
for all tools/resources in the 301-package build-capable input closure, a full
SBOM/license review, custom-interface builds, or any simulation behavior.

The current Python isolation behavior was checked against the
[CPython command-line documentation](https://github.com/python/cpython/blob/main/Doc/using/cmdline.rst).
The distinction between development ad-hoc signatures and distributed identity
signing follows Apple's
[Apple Silicon execution notes](https://developer.apple.com/de/documentation/macos-release-notes/macos-big-sur-11_0_1-universal-apps-release-notes).
The installed `sandbox-exec(1)` manual and actual denial control establish the
bounded host experiment; Context7 did not return a specific profile-language
reference for it.
