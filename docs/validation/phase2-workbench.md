# Integrated native workbench validation

The [final local integration receipt](phase2-local-integration.md) records the
completed checks, repeated native workflows and actual desktop verification at
`6026429`. The baseline evidence below retains its original scope and revision.

This is local macOS Apple Silicon source-build evidence for the accepted Phase 2
workbench. It does not establish independent Ubuntu LAN behavior, scientific
fidelity, G1–G7 release qualification, signing or hosted CI. The companion
[scene](phase2-scene.md), [bridge](phase2-bridge.md),
[controller](phase2-workbench-bridge.md) and
[accessibility](phase2-accessibility.md) receipts describe their individual native
boundaries. The reference pilots have a separate scientific approval boundary.

## Retained baseline and original failures

The immutable archive
`.reference/phase2-workbench-pre-review-2026-10-18/evidence.tar.gz` has SHA-256
`961f7490f185f9f6b3be0f90b6391a87636153e00a50505eb801a81efc8fb127`.
All 10,573 evidence entries were read back against its manifest. It also includes
an exact source archive at snapshot revision
`fc75c9f`, SHA-256
`b146fd47abaefeddf91a726678b222b5ea55393d3c3f71f5e3d3acb5403f5ca5`.
The snapshot revision identifies archival source; each earlier test or capture
retains its own implementation revision and is not relabeled as a later pass.
Original failed attempts remain in the archive.

At `9d5799fd00891f43aa8f8a4e58e09e5d44d10aaa`, the following passed:

```sh
python3 scripts/check-inputs.py
cargo fmt --all --check
cargo build --locked --workspace
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

`target/phase2-final-checks-02/result.json` records commands, exits and durations;
original stdout/stderr and native process-matrix artifacts are included. Cargo
reported 23 passed and eight ignored tests; ignored cases are not counted as
passes. Explicit native receipts are reported separately. The original formatting
failure in `phase2-final-checks-01` is retained; a nested status-format expression
was simplified before the successful run.

## Real native UI observations

The retained `target/workbench-ui-02/capture-revisions.json` distinguishes the
capture revisions. At `2c93309`, screenshots show the live authoritative scene,
picked entity and compact inspector at 1380 × 932 and the resized window at
1020 × 750. The scene height adapts to the available space; exact entity values
remain available separately. An independent bounded visual finish review accepted
those two targeted corrections. This is not a release-wide design approval.

At `8f69084`, 37 process samples over 180.37 seconds while presenting the native
scene observed workbench RSS from 59,296 to 113,984 KiB, ending at 64,480 KiB.
This checks the observed process footprint after dropping replaced GPUI image
atlas entries. It is not a GPU-allocation measurement or a release performance
gate. Producer leases and transport bounds are verified separately in the native
scene receipt.

At `dbd15d762bb3be63389defe7e59a37ada13e5caf`, the external macOS accessibility
client reported the actual focused Scene button, then Runs after Tab; Return
activated Runs. The binary SHA-256 is
`45f215dd95e5486cac7b52b3679bf07d7c957587901cf4945a18c79527b1f73e`.
AX observations and screenshot are retained under `target/workbench-ui-03/`.
The separate 20-case native AppKit harness also passed against the integrated
source in `target/workbench-accessibility-focus-final/`. Full VoiceOver reading
order and assistive-technology qualification were not performed.

The same UI03 attempt exposed a cold-start observer handshake timeout in a
freshly provisioned, pinned recorder environment. Its original screenshot, AX
state, worker output and supervision evidence are retained. This attempt did not
establish a successful integrated sensor preview. Final review corrections and
their replacement evidence must be assessed separately from these baseline runs.

Two additional walkthroughs used the unchanged `dbd15d7` binary:
`target/workbench-ui-04/` records explicit empty Runs/Recordings states and opening
the selected original Python file in TextEdit. Its native window URL matches the
original selected path and the source hash is unchanged. `workbench-ui-05/`
repeats the editor action with spaces and literal shell syntax in the filename,
`publisher literal $(touch EDITOR_INJECTION_MARKER).py`. TextEdit opened that
literal path, no marker was created, and the original source remained unchanged.
These editor checks neither build nor run the selected program. Their final
archive is recorded with the completed integration walkthrough.
