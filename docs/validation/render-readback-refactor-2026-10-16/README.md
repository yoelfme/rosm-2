# Render readback extraction supplement

This is instrumentation supplement **render-readback-v2**. It addresses the final P3 review finding at `a189ae7` by extracting repeated texture-property observation. The helper keeps callback, last-viewport and texture-inventory ownership, stages, fields and output names separate. Inventory-only resource aliases, requested coverage, maximum samples, MSAA pattern and GL id remain at the inventory call site. Actual samples remain guarded by native residency. The eight-pass bound and snapshots at callbacks 2, 4 and 8 are unchanged.

Source `10e8615e717e45847cf53608b2adfe7fa8f8ddb0` contains the extraction and the public JSON characterization checker. This supplement is not a replacement construction/calibration package. The [canonical #45 freeze](../construction-freeze-2026-10-16/README.md), its source versions `6176f25` / `9a051e9`, analyzer `574b9e7`, accepted catalogs, drafts, native archive `c5abc3e8…`, final analysis archive `c859b83c…` and superseded failed analysis remain byte-identical. Historical observations are never attributed to this new source.

The characterization boundary is the observer's public JSON output. Expectations are grounded in exact readback members from the verified historical native archive. The original outputs pass before refactoring. Eight deliberately corrupted output copies fail: missing actual samples, renamed request field, wrong camera owner, merged scene/resolved stage, omitted inventory extras, actual values on an unresident inventory item, invented inventory camera ownership and incorrect last-viewport naming. These are characterization sensitivity checks, not an invented functional failure in the original code.

The two affected consumers are perception and resources; wheeled and mechanism observers do not include this rendering helper. New verification runs full P1 deterministic (6,000 steps, 6 simulated seconds, seed 4211) and resource-relative (4,000 steps, 4 simulated seconds, seed 43), sequentially through their public runners in the unchanged pinned network-isolated upstream image. Full native values, runtime ids, images, counts, source snapshots, compiler output and original commands remain evidence; runtime ids and timing are not normalized into alleged byte equality.

Historical callback observations distinguish RGB scene four samples, resolved RGB one sample, depth scene D32 one sample and separately inventoried packed-depth output. Historical last-viewport targets are unavailable and every inventoried texture is resident. Conditional schema checks, source review and compilation protect the other mappings/guards; synthetic negatives do not establish native execution of unavailable branches. New native availability is reported separately.

This is refactor verification only. No new fidelity, performance, calibration, Mac rendering or release-gate qualification follows from it. Both fresh cases passed the family checker, unchanged construction-observation checker and output characterization. P1 retained 24 callback records / 45 inventory records; resources retained 32 / 36. Both again observed zero last-viewport targets and zero nonresident textures. Native compilation, input pins, Rust formatting, locked all-target clippy and shared integrity/lifecycle checks passed. No native attempt failed; deliberate malformed-output failures remain preserved.

The [summary](summary.json), [native source audit](native-source-audit.json), [analysis/source compatibility audit](source-audit.json), [execution ledger](execution-ledger.json) and [container audit](container-audit.json) identify the exact observations. Both source-state records are clean `10e8615`; all 39 copied native source files match that Git revision, and neither owned container remains.

The separate archive `render-readback-v2-38a2e1d7e6bd2334.tar` contains 381 original members and 23 complete gzip streams, 109,547,520 bytes, SHA256 `38a2e1d7e6bd2334bfe1af9548b225b0beaca7af7df7480ce088bab2ac02d3c7`. The [index](archive-index.json) additionally records decoded stream identities. Its SHA256 is `ec71b9824162ff769ccc479cb3e7ada4ad9879723e0fe010c91006aca438e3e5`. Raw captures, both complete source snapshots, exact historical readback subsets, all malformed-output copies/results, analyzer bytes and the independent source review are included.

Verify before extracting into a new directory:

```sh
python3 scripts/reference-construction/archive.py verify \
  /path/to/render-readback-v2-38a2e1d7e6bd2334.tar \
  docs/validation/render-readback-refactor-2026-10-16/archive-index.json
```

Within the extracted `render-readback-v2` directory, reproduce the characterization and existing analysis without changing original files:

```sh
python3 analysis-source/scripts/reference-tests/check_render_readback.py captures/P1-deterministic --family perception
python3 analysis-source/scripts/reference-tests/check_render_readback.py captures/resource-relative --family resource
python3 analysis-source/scripts/reference-construction/check.py observations captures/P1-deterministic --family perception
python3 analysis-source/scripts/reference-construction/check.py observations captures/resource-relative --family resource
python3 captures/P1-deterministic/source/check.py captures/P1-deterministic
python3 captures/resource-relative/source/check.py capture captures/resource-relative
```

The parent agent uploaded and independently downloaded asset **646996545**. The [remote verification record](download-verification.json) confirms the provider digest, archive SHA256, all 381 original members and all 23 decoded gzip streams. The immutable index remained unchanged. [Archive metadata](archive.json) records retrieval identities.

The asset is in the [private unpublished draft](https://github.com/yoelfme/rosm-2/releases/tag/untagged-4cc52d6d158a73b06270), release `414625283`, logical tag `phase1-development-evidence-20261016`. Draft access requires authenticated repository **write** permission. Retrieve it and then run the verification command above:

```sh
gh api -H 'Accept: application/octet-stream' \
  repos/yoelfme/rosm-2/releases/assets/646996545 \
  > /tmp/render-readback-v2-38a2e1d7e6bd2334.tar
```
