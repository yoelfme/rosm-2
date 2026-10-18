# Local foundation checks — 2026-10-18

The [owner amendment](https://github.com/yoelfme/rosm-2/issues/18#issuecomment-6246717320)
accepts source builds and local checks for current development. Developer ID and
hosted CI are deferred, not passed. See the [reproduction commands](../../development/local-validation.md).

All five commands passed on this Mac: input provenance, formatting, locked build,
locked workspace tests, and Clippy with warnings denied. Cargo reports
**6 passed, 0 failed, 4 ignored** across its test targets.
The four ignored tests require explicit native ROS/Harmonic environments; they
were not rerun in this check. Existing dated native evidence remains separate.
The process suite also retains its deliberate unsupported all-cleanup-authorities-loss
boundary; passing the test means it classified that boundary correctly.

Runtime/source inputs are unchanged from `1c186a8de8a3e838ae8b289dc3eea51c0e723d66`.
The containing commit adds development-policy documentation, the manual-only
workflow trigger, and these evidence records. [Source hashes](tested-source.json)
identify the tested implementation independently of these documentation changes.
[Tool versions](tools.json) and [command outcomes/log hashes](checks.json) preserve
the host and command identity. Original stdout/stderr logs are retained alongside
this report. No fresh-checkout, Ubuntu, complete native integration, signed
installation, LAN, calibration, or G1–G7 pass is claimed.

The two new process evidence directories contain 1938 files. They remain
under `target/` on the execution host and were archived locally at
`/tmp/rosm-local-validation-2026-10-18/process-evidence.tar.gz`; every archived file was verified against
[the retained file index](process-files.json). The archive digest is in `checks.json`.
The process archive is local evidence, not a published or remotely retrievable asset.
