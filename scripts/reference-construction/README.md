# Complete reference construction

Issue #45 freezes all W1/W2/J1/J2/P1/P2 inputs and the resource subset for **READY FOR CALIBRATION**. This does not qualify fidelity, performance, backend support, scientific registrations or G1–G7 release gates. All approved limits, margins, numerical methods, pilot power, held-out trials and human approvals remain absent.

The immutable native package has three source versions. W/J/P selected captures executed `6176f25`; final resource captures executed `9a051e9`. The public aggregate analyzer independently pins both complete source manifests, verifies exact family/shared bytes against final source, and preserves original revision labels. An earlier `3d22c24` P attempt, the failed and completed first resource attempts, and all six intermediate resource attempts remain indexed. The original four family archives remain separate content-addressed dependencies; they are verified in full and never duplicated or silently substituted.

Use the final separately frozen analysis source for aggregate verification. The native package's original scripts remain exactly as executed and may predate final aggregate validation. From an extracted native archive and the analysis source:

```sh
python3 ANALYSIS/scripts/reference-construction/check.py package NATIVE/package-v3 \
  --captures NATIVE/captures --archives original-archive-paths.json
python3 ANALYSIS/scripts/reference-construction/reconstruct.py NATIVE/package-v3/source \
  --output NEW-EMPTY-RECONSTRUCTION
python3 ANALYSIS/scripts/reference-construction/archive.py verify NATIVE.tar NATIVE.index.json
```

The final `verify_drafts.py` command independently joins the proposal source fields to the native archive, complete package asset map, checked construction report, failure ledger, loaded libraries and analyzer bytes, then reruns generic draft validation. See the final guide for its exact paths.

`original-archive-paths.json` maps `wheeled`, `mechanism`, `perception`, and `resource` to downloaded archive paths. The verifier has independent pins for original archive hashes, executable source versions, all 51 required asset bytes, default evidence, and all 23 new attempt indexes. It derives required profiles, cameras, collector streams and windows from accepted construction profiles and retained native data; caller-supplied lists cannot shrink the contract.

The 14 selected executions are W1/W2 motion (60 s), J1/J2 motion (20 s), P1/P2 noise and deterministic (6 s), and all six resource cases (4 s where a world runs). They use the full accepted dimensions and unchanged seeds. They are construction observations, not the future calibration pilots (at least 10 independent seeds plus 3 same-seed repeats and the accepted measurement window after settling).

Fresh reproduction uses the frozen family `run.py` commands and generators in `package-v3/source`, one world at a time. Runner help lists the exact arguments. The launcher requires the already cached image and disables networking. Source files outside an enclosing Git checkout are verified using `construction-source.json`. Verify new runs with the matching frozen family checker and final `observations` command; timestamps and native outputs produce new immutable attempt identities and must not replace this version's accepted attempts.

CPU records use process CPU across threads, observer callback thread CPU, and collector callback thread CPU. Their actual windows differ; collector callbacks can include paused startup and late drain. Cloud conversion is nested in a native-clock callback. These categories are not additive, overhead estimates, or acceptance limits. No CPU-to-wall upper bound is imposed.

Rendering separates SDF configured anti-aliasing, public camera request, backend choices, resident scene targets, resolved output, and packed-depth inventory. RGB scene targets report four samples, resolved RGB one. Depth requests two while its camera-bound D32 target reports one; its packed output is a separate texture inventory. Unavailable readback is identified explicitly. Native serialization omits some material defaults and the nested static resource inertial; source defaults are distinguished from direct native observations.

The first resource package attempt failed on a transient missing file at snapshot read time after creation/removal work. Its partial gzip bytes remain untouched; the underlying filesystem cause is unproven. Later source waits for a complete decoded predicate-satisfying snapshot and saves that same record. Final source always closes image streams and records counts on exceptions while retaining failure status, and prevents queued callbacks from writing after close.

Any input/default/source change creates a new version and requires reconstruction, applicable native execution, source-compatibility review, complete failed-attempt retention, and new archive identities. Never edit a sealed source, capture, historical index, or draft to reuse an old identity.
