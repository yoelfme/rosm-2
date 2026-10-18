# View-switch input feedback measurement

The workbench records `input_feedback` alongside its existing `presentation` and
`control` arrays in the simulation run's `presentation.json`. Each sample names
the monotonic `request_id`, `target_view`, and `handler_to_paint_submit_ms`.

The interval starts in the application handler for a different peer-view
selection. It ends in a non-drawing GPUI canvas callback after the requested
view's main content submits its paint commands, provided its bounds intersect
the window content mask. The callback requires both the current request identity
and target view. Old-view paints, superseded selections and repeated paints
cannot complete a request. Selecting the current view cancels an outstanding
request without creating a sample. Only the newest 120 samples are retained.

This measures application action-handler to target-view paint submission. It
excludes OS input dispatch before the handler, automation round trips, GPU
completion, scanout and native world completion. It is separate from scene frame
receipt-to-paint timing and native control completion. It does not assert a
release latency threshold or prove every class of input interaction.

The UI callback only updates bounded memory. The existing backend timing writer
clones the measurements under the state lock, then serializes/writes after
releasing it. Persistence requires the simulation evidence directory; during an
active simulation it runs approximately every five seconds and also when the
simulation record is saved. For native evidence, switch to different peer views
while the simulation is active, retain that run's `presentation.json`, and name
the exact application revision and binary hash. An AX or screenshot observation
alone is not a substitute for these samples.

## Scoped implementation checks

The public `PresentationProbe` / controller snapshot tests in
`crates/rosm-workbench/tests/input_feedback.rs` reject wrong-target, superseded
and duplicate completions; test same-view cancellation; and verify the
120-sample bound without changing scene-frame measurements.

The tests were first compiled against the preceding implementation and failed
because the new API and sample field were absent. The implemented library and
actual GPUI binary then compiled, both tests passed, and library Clippy passed
with warnings denied. These scoped checks used direct `rustc` / `clippy-driver`
invocations against the existing root dependency artifacts, writing only to the
scene worktree's `target/input-feedback/`. Original commands/stdout/stderr,
including the red result, are retained there. The initial test-driver invocation
emitted a `cfg(test)` check-configuration warning; it was corrected in the driver
and rerun. These are not a claim that workspace-wide Cargo checks ran here.

The ordinary repository test command is:

```sh
cargo test --locked -p rosm-workbench --test input_feedback
```

Real GUI transitions and their measured values remain part of the final
integrated native walkthrough. The seam tests and compilation do not constitute
that walkthrough or a measured GUI latency result.

The implementation is `5f7de74`; source receipt revision `d73d888` also merges the
latest root documentation. The scene worktree retains
`.reference/phase2-input-feedback-2026-10-18/evidence.tar.gz`, SHA-256
`661e476cba787807e677d8e7139084f5529120b53c4fde22d6ca0ec785bda743`.
All 39 manifest entries were read back and verified. It includes exact source,
original red and green commands/output, compiler driver, and source/dependency/
binary hashes; it excludes build caches. Preserve this archive in the root
reference store before removing the worktree.
