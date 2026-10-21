# Interoperability fixtures: local self-verification

Issue #36 is verified for its local fixture scope. **Independent Mac ↔ Ubuntu LAN interoperability is not qualified.** The two tested topologies are native Mac Python ↔ Python and upstream Ubuntu Python ↔ C++ within a network-disabled container. Each topology retains separate role, direction, interface, endpoint, operation and process identities. I03–I05, best-effort/sensor delivery, remaining I06 remote-network/application-ownership checks and G3 remain unexecuted; see the [versioned inventory](../../../fixtures/interop/inventory.json).

The final assessment checks every original payload field and operation across three fresh-process repetitions per topology:

| Observation | Verified local workload |
| --- | --- |
| Reliable topic channels | 24 channels × 10,000 messages = 240,000 delivered messages |
| Requested publication schedule | 100 Hz; observed full-channel rates 99.991–100.014 Hz |
| Services | 2,400 calls, original client/server request and response attribution |
| Actions | 480 goals: 120 successes, 120 cancellations, 120 rejections, 120 aborts |
| Same-domain controls | Six full positive pairs, both directions and standard/custom interfaces |
| Different-domain controls | Six pairs with live endpoints, disjoint domains and no matching traffic |
| Deliberate faults | 18 captures: payload corruption, missing sequence and wrong operation ID, each repeated three times per topology |
| Discovery | 0.001–0.203 seconds in the six full local cases; the fixture enforces a 10-second deadline |

These are functional fixture observations. The raw streams retain actual producer/callback timing and jitter. Python capture footers separately report serialization and write/lock-wait time; those cumulative wall-time counters are not CPU utilization or an uninstrumented baseline. No real-time, performance, generic provider, viewport or release qualification follows from this result.

Native Mac and Ubuntu independently generated all custom support from identical versioned definitions. The audit retains distinct Mach-O/ELF library identities, build commands, compiler logs, CMake caches, generated artifact hashes and equal observed schema hashes. The native prefix matches all 301 URL/SHA pairs in the accepted ROS lock; the cached Ubuntu image remains `sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3`. Complete upstream `example_interfaces` 0.12.1 sources, license and source archive hash are versioned unchanged. Native environments, global tools and the reference image were not modified.

## Source and assessment identities

- `98f96b3`: first complete fixture implementation, used by `full-1`. Under sustained load its shared Python callback group and per-line flushed output produced capture loss. All failed repetitions remain present. Earlier development smoke failures exposed the reserved `Node.clients` property and NumPy integer logging; those outputs are also retained.
- `8c899a1`: executed worker/interface revision for `full-2`, after separate ordered subscription groups and buffered lossless logging. All six full reliable cases and all six live domain controls passed. Every peer exited zero with a final record-count marker; the parent closed and hashed its output streams. All 18 intentional faults were observed.
- `491be1d`: final checker/recheck revision. The original `full-2` driver result is **failed**, retained unchanged: one deliberately broken 50-message control also hit a harness-added short-window cadence assertion after its first custom publication was delayed by about 35 ms. The actual cadence remains recorded. The corrected checker applies the full-workload cadence construction check only to the accepted 10,000-message cases; short intentional failures never qualify reliable throughput. It also retains every error instead of truncating the list used for fault classification.

`recheck-final/` assesses all 30 original closed case directories with the corrected checker and passes. It issues no new ROS operations, rewrites no original observations and records both source identities plus hashes of every original case member. `source-audit.json` proves that the final worker and interface bytes are identical to the executed revision. The separately retained `red-diagnostic-cadence.log` and `green-diagnostic-cadence.log` show the checker regression; `red-recheck.log` and `green-recheck.log` cover the public immutable-capture command. This is a corrected assessment of complete original native observations, not a claim that the earlier driver returned success.

The C++ client reports `uuid: null` for rejection because upstream Jazzy returns a null goal handle. It retains an explicit availability note and the original unique operation/order ID with native rejection. The checker pairs that request to exactly one server goal; server UUIDs are retained where the API supplies them. Accepted, canceled, aborted and successful goals retain UUID-correlated feedback and terminal results. No rejected result or UUID is fabricated. Integer extrema are exact JSON integers; nonfinite floats and signed zero have explicit lossless comparison tokens.

## Reproduction and retained originals

The public commands and independently built single-host roles are documented in [scripts/interop/README.md](../../../scripts/interop/README.md). The exact native prefix, immutable image, complete argv/environment and original exits are in the archive. Use new output directories:

```sh
export ROSM_INTEROP_NATIVE_PREFIX=/absolute/path/to/locked/native/ros/prefix
export ROSM_INTEROP_IMAGE=sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3
export ROSM_INTEROP_OUTPUT="$PWD/target/interop-evidence/full-NEW"
python3 tests/interop/test_full.py

# After obtaining and verifying the retained archive:
python3 scripts/interop/run.py verify-capture /path/to/extracted/full-2 --output /new/recheck
```

The [summary](summary.json) separates each topology/repetition/interface/direction and includes independently counted action outcomes and receiver timing. The [archive index](archive-index.json) and [audit](archive-audit.json) cover **981 original files, 400,432,988 raw bytes**, including all development failures, both full runs, source/lock/build audits and red/green logs. The compressed archive is **15,987,114 bytes**, SHA256 **`4f538e5d7888f8e239902eb37f4e4641a407d3107dfca1a09633ba860efecbeb`**. Reproducible build/install objects are excluded explicitly; original build logs, cache/compile commands and complete installed-artifact hashes remain. No observation or failed attempt is omitted.

The immutable archive is stored as `issue36-interop-4f538e5d7888f8e2.tar.gz`, asset **646606949**, in the repository's [private draft development-evidence release](https://github.com/yoelfme/rosm-2/releases/tag/untagged-4cc52d6d158a73b06270). The [distribution metadata](archive.json) records its asset API URL and provider digest. The parent integration workflow independently downloaded it and verified the archive plus all 981 original members against the unchanged index; see [download verification](download-verification.json). This is unpublished development evidence, and draft access requires authenticated repository **write** permission. A public or read-only download is not available. The index retains the original local archive basename; the content-addressed remote name has identical bytes. Verify before extraction:

```sh
python3 docs/validation/interop-fixtures-2026-10-16/verify-archive.py /path/to/issue36-interop-4f538e5d7888f8e2.tar.gz
```

Locked `cargo fmt`, workspace tests, `cargo clippy --all-targets -D warnings`, input-pin checks, Python/C++ formatting and the capture-integrity tests passed. Those Rust checks ran at `8c899a1`; later changes affect only the fixture checker/reporting and documentation. Native opt-in tests outside this task remain opt-in. `final-process-inventory.json` records no remaining task containers and zero exits for every canonical peer. Actual independent LAN execution remains with #24/#37/#38.
